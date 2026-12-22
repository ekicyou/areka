//! 相手の窓の変化にお座りの窓が付いて行くことを、偽の窓の口と本番の `frame_system` で固定する檻。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::MutexGuard;

use areka_emo_compose::ScaleRatio;
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::follow::{
    ClipState, OsuwariSeat, SeatedOn, ShownShellScale, begin_osuwari, resit_osuwari,
};
use areka_placement::osuwari_args::OsuwariSpec;
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, forget_seat, in_seat_map_mut, put_in_seat_map,
};
use areka_placement::test_support::other_windows::{FakePort, Os, app};
use areka_sakura::EasingChoice;
use bevy_ecs::prelude::Entity;
use dola::time::testing::{at_ms, ms};
use wintf::ecs::window::{OtherWindows, WatchPlan, WindowId};
use wintf::ecs::{FrameTime, Point, WindowHidden};

use super::super::shared_test_support::{
    HIGH_DPI, LOW_DPI, place_char_window_x, steady_harness, wiring,
};
use super::super::test_support::{FrameHarness, pos_of, tick_wake_lock};
use super::super::timed_window::TimedRequest;
use super::super::{PlacementRoute, RuntimeWiring, frame_system};
use crate::move_cue::{CueStamp, MotionSpec, MoveMode, parse_move_directive};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const SCOPE: usize = 1;
const EDITOR: WindowId = WindowId(500);
const LEFT: i32 = 400;
/// 相手の窓が動いた先の左端。
const MOVED: i32 = 1100;

/// 左端が `left` の相手の中央に、278×357 の窓の足元の中央を重ねた位置。
fn on_editor(left: i32) -> Point {
    Point::new(left + 300 - 139, 600 - 357)
}

/// EDITOR に座った窓を持つ席と、窓の無い席の 2 つが結線された World。
struct Rig {
    harness: FrameHarness,
    os: Rc<RefCell<Os>>,
    window: Entity,
    _wakes: MutexGuard<'static, ()>,
}

impl Rig {
    fn new(spec: OsuwariSpec) -> Self {
        let wakes = tick_wake_lock();
        let mut harness = steady_harness();
        harness.set_monitor_sources_for_dpi(LOW_DPI);
        harness.set_monitor_table_for_dpi(LOW_DPI);
        let os = Rc::new(RefCell::new(Os {
            windows: vec![app(EDITOR, LEFT, "Editor")],
            foreground: Some(EDITOR),
            ..Os::default()
        }));
        let window = harness.char_window(SCOPE);
        let world = &mut harness.world;
        world.insert_non_send(OtherWindows::new(FakePort(os.clone())));
        let names = GhostSeatNames {
            name: String::new(),
            sakura_name: String::new(),
        };
        let other = GhostSeatIndex::allocate(world, names).0;
        for seat in [SEAT, other] {
            put_in_seat_map(world, seat, wiring().1);
        }
        world
            .entity_mut(window)
            .insert(ShownShellScale(ScaleRatio::ONE));
        let scope = SCOPE as u32;
        assert!(begin_osuwari(world, SEAT, scope, window, spec, true, &[]));
        let mut rig = Self {
            harness,
            os,
            window,
            _wakes: wakes,
        };
        rig.frame(0);
        assert_eq!(rig.at(), on_editor(LEFT), "前提: 相手に座っている");
        rig.harness.drain_writes();
        rig
    }

    fn frame(&mut self, now_ms: i64) {
        self.os.borrow_mut().calls.clear();
        self.harness.advance_frame();
        let world = &mut self.harness.world;
        world.insert_resource(FrameTime(at_ms(now_ms)));
        frame_system(world);
    }

    /// 相手の窓を動かし、読み直しの知らせを立てる。
    fn move_editor(&mut self, left: i32) {
        let mut os = self.os.borrow_mut();
        os.move_to(EDITOR, left);
        os.raised.facts = true;
    }

    /// 横の行き先が `x` の、1 秒の移動を時刻 0 に始める。
    fn start_move(&mut self, x: i32) {
        let tokens = [format!("--X={x}"), "--base=global".to_owned()];
        let request = TimedRequest::Move {
            directive: parse_move_directive(SCOPE as u32, &tokens).directive,
            motion: MotionSpec {
                duration: ms(1000),
                easing: EasingChoice::Linear,
            },
            mode: MoveMode::Async { event: None },
            stamp: CueStamp {
                fire_time: at_ms(0),
                talk: None,
            },
            release: None,
            k: ScaleRatio::ONE,
        };
        self.accept(request);
    }

    fn accept(&mut self, request: TimedRequest) {
        let wiring = in_seat_map_mut::<RuntimeWiring>(&mut self.harness.world, SEAT);
        wiring.unwrap().timed.get_mut().accept(request);
    }

    fn at(&self) -> Point {
        pos_of(&self.harness.world, self.window).unwrap()
    }

    fn seat(&self) -> &OsuwariSeat {
        self.harness.world.get(self.window).unwrap()
    }

    fn waits_for_dpi(&self) -> bool {
        self.harness.world.get::<DpiSyncHold>(self.window).is_some()
    }
}

#[test]
fn the_window_is_reseated_in_the_frame_the_target_moved() {
    let mut rig = Rig::new(OsuwariSpec::default());
    rig.move_editor(MOVED);

    rig.frame(16);

    assert_eq!(rig.at(), on_editor(MOVED));
    let notices = rig
        .os
        .borrow()
        .calls
        .iter()
        .filter(|c| **c == "notice")
        .count();
    assert_eq!(notices, 1, "席が 2 つでも、知らせを取り出すのは 1 回");
}

#[test]
fn an_unchanged_target_does_not_move_the_window() {
    let mut rig = Rig::new(OsuwariSpec::default());
    // 位置を求め直せば相手の上へ戻るので、ずらしておくと求め直しが見える。
    place_char_window_x(&mut rig.harness, SCOPE, 50);
    let nudged = rig.at();

    rig.move_editor(LEFT);
    rig.frame(16);
    assert!(rig.os.borrow().calls.contains(&"look"), "前提: 読み直した");
    rig.frame(32);

    assert_eq!(rig.at(), nudged);
    assert!(rig.harness.drain_writes().is_empty());
}

#[test]
fn a_moving_window_reaches_its_destination_before_sitting_on_the_new_target() {
    let mut rig = Rig::new(OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    });
    let start = rig.at();
    rig.start_move(start.x - 100);
    rig.frame(250);
    assert_eq!(rig.at(), Point::new(start.x - 25, start.y));

    rig.move_editor(MOVED);
    rig.frame(500);
    assert_eq!(rig.at(), Point::new(start.x - 50, start.y));

    rig.frame(1000);
    // 相手の中の比率は、動かされた先のものを保つ。
    assert_eq!(rig.at(), Point::new(start.x - 100 + MOVED - LEFT, start.y));
}

#[test]
fn a_move_started_while_kept_off_the_target_ends_on_the_new_target() {
    let mut rig = Rig::new(OsuwariSpec::default());
    let window = rig.window;
    let world = &mut rig.harness.world;
    world.get_mut::<OsuwariSeat>(window).unwrap().clip = ClipState::Held;
    assert!(resit_osuwari(world, window, false, PlacementRoute::Resnap));
    let base = rig.at();
    assert_eq!(rig.seat().seated, SeatedOn::Base, "前提: 相手に座らない");
    rig.start_move(base.x);
    rig.frame(250);

    rig.move_editor(MOVED);
    rig.frame(500);
    assert_eq!(rig.at(), base);

    rig.frame(1000);
    assert_eq!(rig.at(), on_editor(MOVED));
    assert_eq!(rig.seat().seated, SeatedOn::Target);
}

/// 横に動かせない窓の移動は行き先が始めと同じなので、止めた位置も始めに求めた位置と同じになる。
#[test]
fn a_canceled_move_does_not_leave_the_window_on_the_old_target() {
    let mut rig = Rig::new(OsuwariSpec::default());
    rig.start_move(rig.at().x - 100);
    rig.frame(250);
    rig.move_editor(MOVED);
    rig.frame(500);
    assert_eq!(rig.at(), on_editor(LEFT), "前提: 移動の間は動かない");

    rig.accept(TimedRequest::MoveCancel {
        scope: SCOPE as u32,
        stamp: CueStamp {
            fire_time: at_ms(600),
            talk: None,
        },
    });
    rig.frame(600);

    assert_eq!(rig.at(), on_editor(MOVED));
}

#[test]
fn a_window_waiting_for_its_dpi_sits_on_the_new_target_when_the_wait_ends() {
    let mut rig = Rig::new(OsuwariSpec::default());
    rig.harness.set_scope_dpi(SCOPE, HIGH_DPI);
    rig.frame(16);
    assert!(rig.waits_for_dpi(), "前提: 整合を待っている");

    rig.move_editor(MOVED);
    rig.frame(32);
    assert!(rig.waits_for_dpi());
    assert_eq!(rig.at(), on_editor(LEFT));

    rig.harness.set_monitor_table_for_dpi(HIGH_DPI);
    rig.frame(48);
    assert!(!rig.waits_for_dpi());
    assert_eq!(rig.at(), on_editor(MOVED));
}

#[test]
fn the_watch_ends_in_the_frame_the_last_ghost_ended() {
    let mut rig = Rig::new(OsuwariSpec::default());
    assert_eq!(rig.os.borrow().plan.windows, [EDITOR]);

    let index = rig.harness.world.resource::<GhostSeatIndex>();
    let seats: Vec<_> = index.in_boot_order().collect();
    for seat in seats {
        forget_seat(&mut rig.harness.world, seat);
    }
    rig.frame(16);

    assert_eq!(rig.os.borrow().plan, WatchPlan::default());
}

#[test]
fn a_hidden_window_keeps_following_and_does_not_move_when_shown() {
    let mut rig = Rig::new(OsuwariSpec::default());
    let window = rig.window;
    rig.harness.world.entity_mut(window).insert(WindowHidden);
    rig.move_editor(MOVED);

    rig.frame(16);
    assert_eq!(rig.at(), on_editor(MOVED));
    rig.harness.drain_writes();

    rig.harness
        .world
        .entity_mut(window)
        .remove::<WindowHidden>();
    rig.frame(32);
    assert_eq!(rig.at(), on_editor(MOVED));
    assert!(rig.harness.drain_writes().is_empty());
}
