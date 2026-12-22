//! 相手の窓と面のお座り位置の変化にお座りの窓が付いて行くことを、偽の窓の口と本番の `frame_system` で固定する檻。

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::MutexGuard;

use areka_emo_atlas::{
    AlphaParams, MemoryDecoder, PackConfig, SetId, SurfaceSet, UseSelfAlpha, bake,
};
use areka_emo_compose::{BindSet, EmoWorld, PatternState, ScaleRatio};
use areka_emo_present::PresentCommand;
use areka_emo_present::presenter::ShownOsuwariPoint;
use areka_parsers::shell::parse;
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::follow::{
    Anchored, ClipState, OsuwariSeat, SeatedOn, ShownShellScale, begin_osuwari, resit_osuwari,
};
use areka_placement::osuwari_args::OsuwariSpec;
use areka_placement::resolver::Anchor;
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, forget_seat, in_seat_map_mut, put_in_seat_map,
};
use areka_placement::test_support::other_windows::{FakePort, Os, app};
use areka_sakura::EasingChoice;
use bevy_ecs::prelude::{DetectChanges, Entity};
use dola::time::testing::{at_ms, ms};
use log_capture_kit::capture;
use wintf::ecs::window::{OtherWindows, WatchPlan, WindowId};
use wintf::ecs::{FrameTime, Point, WindowHidden};

use super::super::move_hold::ShownRatioSource;
use super::super::shared_test_support::{
    HIGH_DPI, LOW_DPI, place_char_window_x, steady_harness, wiring,
};
use super::super::shell_target;
use super::super::test_support::{
    FrameHarness, gpu_on, pos_of, size_of, tick_wake_lock, window_move_routes_of,
};
use super::super::timed_window::TimedRequest;
use super::super::{PlacementRoute, RuntimeWiring, frame_system};
use super::push_osuwari_points;
use crate::look_cue_args::{LookValue, ScalingDirective};
use crate::move_cue::{CueStamp, MotionSpec, MoveMode, parse_move_directive};
use crate::spine::GpuPermit;

#[path = "osuwari_follow_beside_tests.rs"]
mod beside;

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

    fn point(&self) -> Option<ShownOsuwariPoint> {
        self.harness.world.get(self.window).copied()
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

/// お座り位置の書き方と大きさだけが違う面: 1 と 2 は同じ大きさ、3 は大きい、4 と 5 は点が無い。
const SURFACES: &str = "\
surface1\n{\nelement0,overlay,small.png,0,0\npoint.osuwaripos.x,10\npoint.osuwaripos.y,20\n}\n\
surface2\n{\nelement0,overlay,small.png,0,0\npoint.osuwaripos.x,30\npoint.osuwaripos.y,50\n}\n\
surface3\n{\nelement0,overlay,large.png,0,0\npoint.osuwaripos.x,60\npoint.osuwaripos.y,30\n}\n\
surface4\n{\nelement0,overlay,small.png,0,0\n}\n\
surface5\n{\nelement0,overlay,large.png,0,0\n}\n";
const SMALL: (u32, u32) = (40, 60);
const LARGE: (u32, u32) = (80, 100);

/// 窓の点 (`x`, `y`) を相手の上端の中央へ重ねた位置。
fn with_point_on_editor(x: i32, y: i32) -> Point {
    Point::new(LEFT + 300 - x, 600 - y)
}

/// 本物の表示層に [`SURFACES`] のシェルを装着した [`Rig`]。
struct ShellRig {
    rig: Rig,
    _gpu: GpuPermit,
}

impl ShellRig {
    fn new() -> Self {
        let mut rig = Rig::new(OsuwariSpec::default());
        let gpu = gpu_on(&mut rig.harness.world);
        let shell = parse(SURFACES);
        let base = Path::new("shell/master");
        let mut decoder = MemoryDecoder::new();
        for (name, (w, h)) in [("small.png", SMALL), ("large.png", LARGE)] {
            let opaque = vec![255; (w * h * 4) as usize];
            decoder.insert(base.join(name), w, h, w * 4, opaque, true);
        }
        let set = SurfaceSet {
            appends: 0..0,
            surfaces: &shell.surfaces,
            base_dir: base,
            alpha_params: AlphaParams {
                use_self_alpha: UseSelfAlpha::On,
            },
        };
        let baked = bake(&[set], &decoder, PackConfig::default());
        assert!(baked.errors.is_empty(), "{:?}", baked.errors);
        let mut emo_world = EmoWorld::build(&shell);
        emo_world.bind_atlas(&baked.table, SetId(0));

        let window = rig.window;
        let wiring = in_seat_map_mut::<RuntimeWiring>(&mut rig.harness.world, SEAT).unwrap();
        let target = shell_target(SCOPE as u32);
        wiring
            .presenter
            .attach_target(target, window, emo_world, baked.table, LOW_DPI);
        wiring.attached = true;
        Self { rig, _gpu: gpu }
    }

    /// `command` を当て、そのフレームの相を時刻 `now_ms` で回す。
    fn present(&mut self, command: PresentCommand, now_ms: i64) {
        let (tx, rx) = areka_actor::retained_channel();
        assert!(tx.send(command).is_ok());
        let world = &mut self.rig.harness.world;
        in_seat_map_mut::<RuntimeWiring>(world, SEAT).unwrap().rx = rx;
        self.rig.frame(now_ms);
    }

    fn show(&mut self, surface_id: u32, now_ms: i64) {
        let command = PresentCommand::ShowSurface {
            target: shell_target(SCOPE as u32),
            surface_id,
            binds: BindSet::default(),
            pattern: PatternState::default(),
            reply: None,
        };
        self.present(command, now_ms);
    }

    fn hide(&mut self, now_ms: i64) {
        let target = shell_target(SCOPE as u32);
        self.present(
            PresentCommand::Hide {
                target,
                reply: None,
            },
            now_ms,
        );
    }

    fn size(&self) -> (i32, i32) {
        let size = size_of(&self.rig.harness.world, self.rig.window).unwrap();
        (size.width, size.height)
    }

    fn point(&self) -> Option<ShownOsuwariPoint> {
        self.rig.point()
    }

    /// 横の倍率を `x`% へ、時刻 `now_ms` に切り替える。返す物は [`Self::show_routes`] と同じ。
    fn scale_x_routes(&mut self, x: f64, now_ms: i64) -> Vec<String> {
        self.rig.accept(TimedRequest::SetScaling {
            directive: ScalingDirective {
                scope: SCOPE as u32,
                x: LookValue::Percent(x),
                y: LookValue::Percent(100.0),
            },
            motion: MotionSpec {
                duration: ms(0),
                easing: EasingChoice::Linear,
            },
            stamp: CueStamp {
                fire_time: at_ms(now_ms),
                talk: None,
            },
        });
        self.frame_routes(now_ms)
    }

    fn frame_routes(&mut self, now_ms: i64) -> Vec<String> {
        let ((), events) = capture(|| self.rig.frame(now_ms));
        window_move_routes_of(&events, self.rig.window)
    }

    /// 面を替え、そのフレームでキャラ窓の位置を求めて書いた経路を順に返す。
    fn show_routes(&mut self, surface_id: u32, now_ms: i64) -> Vec<String> {
        let ((), events) = capture(|| self.show(surface_id, now_ms));
        window_move_routes_of(&events, self.rig.window)
    }
}

#[test]
fn a_surface_with_another_point_reseats_the_window_in_the_same_frame() {
    let mut shell = ShellRig::new();
    shell.show(1, 16);
    assert_eq!(shell.rig.at(), with_point_on_editor(10, 20));
    let size = shell.size();

    let routes = shell.show_routes(2, 32);

    assert_eq!(shell.size(), size, "前提: 大きさは同じ");
    assert_eq!(shell.rig.at(), with_point_on_editor(30, 50));
    assert_eq!(routes, ["Resnap"]);
}

#[test]
fn a_size_and_a_point_changed_together_place_the_window_once() {
    let mut shell = ShellRig::new();
    shell.show(1, 16);

    let routes = shell.show_routes(3, 32);

    assert_eq!(shell.size(), (80, 100), "前提: 大きさが変わった");
    assert_eq!(shell.rig.at(), with_point_on_editor(60, 30));
    assert_eq!(routes, ["ReportedSizeReconcile"]);
}

#[test]
fn a_shell_without_points_attaches_nothing_and_keeps_the_bottom_center() {
    let mut shell = ShellRig::new();
    for (surface, now, (w, h)) in [(4, 16, SMALL), (5, 32, LARGE)] {
        shell.show(surface, now);

        assert_eq!(shell.point(), None);
        let bottom_center = with_point_on_editor(w as i32 / 2, h as i32);
        assert_eq!(shell.rig.at(), bottom_center);
    }
}

#[test]
fn a_surface_without_a_point_does_not_inherit_the_previous_point() {
    let mut shell = ShellRig::new();
    shell.show(1, 16);

    shell.show(4, 32);

    assert_eq!(shell.rig.at(), with_point_on_editor(20, 60));
}

#[test]
fn a_hidden_surface_keeps_the_previous_point() {
    let mut shell = ShellRig::new();
    shell.show(1, 16);
    let point = shell.point();
    assert!(point.is_some());

    shell.hide(32);

    assert_eq!(shell.point(), point);
    assert_eq!(shell.rig.at(), with_point_on_editor(10, 20));
}

#[test]
fn a_moving_window_takes_the_new_point_when_it_arrives() {
    let mut shell = ShellRig::new();
    shell.show(1, 16);
    let start = shell.rig.at();
    shell.rig.start_move(start.x);
    shell.rig.frame(250);

    shell.show(2, 500);
    assert_eq!(shell.rig.at(), start);

    shell.rig.frame(1000);
    assert_eq!(shell.rig.at(), with_point_on_editor(30, 50));
}

#[test]
fn a_flipped_picture_sits_on_its_mirrored_point_in_the_same_frame() {
    let mut shell = ShellRig::new();
    shell.show(2, 16);
    let size = shell.size();

    let routes = shell.scale_x_routes(-100.0, 32);

    assert_eq!(shell.size(), size, "前提: 大きさは同じ");
    assert_eq!(shell.rig.at(), with_point_on_editor(40 - 30, 50));
    assert_eq!(routes, ["DisplayScaleChange"]);
    assert!(shell.frame_routes(48).is_empty());
    assert_eq!(shell.rig.at(), with_point_on_editor(40 - 30, 50));
}

#[test]
fn a_flip_with_a_new_size_places_the_window_once() {
    let mut shell = ShellRig::new();
    shell.show(2, 16);

    let routes = shell.scale_x_routes(-200.0, 32);

    assert_eq!(shell.size(), (80, 60), "前提: 大きさが変わった");
    assert_eq!(shell.rig.at(), with_point_on_editor(80 - 60, 50));
    assert_eq!(routes, ["DisplayScaleChange"]);
    assert!(shell.frame_routes(48).is_empty());
}

#[test]
fn a_flip_without_a_point_does_not_move_the_window() {
    let mut shell = ShellRig::new();
    shell.show(4, 16);
    let before = shell.rig.at();

    shell.scale_x_routes(-100.0, 32);

    assert_eq!(shell.rig.at(), before);
    assert_eq!(shell.point(), None);
}

#[test]
fn a_surface_that_lost_its_point_is_not_written_by_a_flip() {
    let mut shell = ShellRig::new();
    shell.show(1, 16);
    shell.show(4, 32);
    let point = shell.point();
    assert!(point.is_some(), "前提: 空の点が残っている");

    shell.scale_x_routes(-100.0, 48);

    assert_eq!(shell.point(), point);
    assert!(shell.frame_routes(64).is_empty());
}

#[test]
fn a_window_flipped_while_moving_ends_on_its_mirrored_point() {
    let mut shell = ShellRig::new();
    shell.show(2, 16);
    let start = shell.rig.at();
    shell.rig.start_move(start.x);
    shell.rig.frame(250);

    shell.scale_x_routes(-100.0, 500);
    assert_eq!(shell.rig.at(), start);

    shell.rig.frame(1000);
    assert_eq!(shell.rig.at(), with_point_on_editor(40 - 30, 50));
}

/// 1 つの窓だけが面を表示している偽の表示層。
struct OneSurface {
    size: (u32, u32),
    point: ShownOsuwariPoint,
}

impl ShownRatioSource for OneSurface {
    fn shown_ratio(&self, _scope: u32) -> Option<ScaleRatio> {
        None
    }

    fn physical_size(&self, scope: u32) -> Option<(u32, u32)> {
        (scope == SCOPE as u32).then_some(self.size)
    }

    fn osuwari_point(&self, scope: u32) -> Option<ShownOsuwariPoint> {
        (scope == SCOPE as u32).then_some(self.point)
    }
}

/// 278×357 の窓と同じ大きさの面。
fn one_surface(x: i32, y: i32) -> OneSurface {
    OneSurface {
        size: (278, 357),
        point: ShownOsuwariPoint {
            native: (278, 357),
            x: Some(x),
            y: Some(y),
            mirrored: (false, false),
        },
    }
}

#[test]
fn a_window_waiting_for_its_dpi_only_receives_the_point() {
    let mut rig = Rig::new(OsuwariSpec::default());
    rig.harness.set_scope_dpi(SCOPE, HIGH_DPI);
    rig.frame(16);
    assert!(rig.waits_for_dpi(), "前提: 整合を待っている");
    let source = one_surface(10, 20);

    push_osuwari_points(&source, SEAT, &mut rig.harness.world, &mut |_| false);

    assert_eq!(rig.point(), Some(source.point));
    assert_eq!(rig.at(), on_editor(LEFT));
}

#[test]
fn a_window_that_is_not_sitting_only_receives_the_point() {
    let mut rig = Rig::new(OsuwariSpec::default());
    let window = rig.window;
    let world = &mut rig.harness.world;
    world.entity_mut(window).insert(Anchored(Anchor::Bottom));
    place_char_window_x(&mut rig.harness, SCOPE, 50);
    let nudged = rig.at();
    let source = one_surface(10, 20);
    let asked = Cell::new(0);

    push_osuwari_points(&source, SEAT, &mut rig.harness.world, &mut |_| {
        asked.set(asked.get() + 1);
        false
    });

    assert_eq!(rig.point(), Some(source.point));
    assert_eq!(rig.at(), nudged);
    assert_eq!(asked.get(), 0, "座っていない窓の移動に印を付けない");
}

#[test]
fn an_unchanged_point_is_not_written_again() {
    let mut rig = Rig::new(OsuwariSpec::default());
    let source = one_surface(10, 20);
    push_osuwari_points(&source, SEAT, &mut rig.harness.world, &mut |_| false);
    assert_eq!(rig.at(), with_point_on_editor(10, 20));
    let window = rig.window;
    rig.harness.world.clear_trackers();
    rig.harness.drain_writes();

    push_osuwari_points(&source, SEAT, &mut rig.harness.world, &mut |_| false);

    let entity = rig.harness.world.entity(window);
    assert!(!entity.get_ref::<ShownOsuwariPoint>().unwrap().is_changed());
    assert!(rig.harness.drain_writes().is_empty());
}
