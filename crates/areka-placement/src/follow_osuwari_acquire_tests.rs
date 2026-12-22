//! お座りを始めた呼び出しの中での相手の読みと、始め直し・止め・シェルの切り替えでの引き継ぎを固定する檻。

use std::sync::MutexGuard;

use wintf::ecs::Point;
use wintf::ecs::world::tick_waker::testing;

use super::super::test_support::{position_of, rect};
use super::super::{MonitorDpiEntry, MonitorDpiTable, MonitorSnapshot, begin_osuwari, end_osuwari};
use super::*;
use crate::reseed::test_support::new_shell;
use crate::reseed::{BalloonPlacementInputs, apply_shell_descript};
use crate::resolver::Anchor;

/// EDITOR の最初の枠の中央に、200×300 の窓の足元の中央を重ねた位置。
const ON_EDITOR: Point = Point { x: 600, y: 300 };
/// 作業領域の中央に重ねた位置。
const ON_BASE: Point = Point { x: 860, y: 220 };

/// まだお座りを始めていないゴーストを足せる World。始めると刻みを起こすので、起こした跡を読むテストと同じ錠を持つ。
struct Stage {
    rig: Rig,
    _wakes: MutexGuard<'static, ()>,
}

impl Stage {
    fn new() -> Self {
        let wakes = testing::lock();
        let mut rig = Rig::new();
        rig.world.insert_resource(MonitorSnapshot {
            work_areas: vec![rect(0, 0, 1920, 1040)],
        });
        rig.world.insert_resource(MonitorDpiTable {
            entries: vec![MonitorDpiEntry {
                bounds: rect(0, 0, 1920, 1080),
                dpi: 96,
                handle: 1,
                is_primary: true,
            }],
        });
        testing::clear();
        Self { rig, _wakes: wakes }
    }

    /// お座りを始めていないゴースト。
    fn standing(&mut self, scopes: usize) -> (GhostSeatId, GhostWindows) {
        let (seat, windows) = self.rig.ghost(&vec![FIX; scopes]);
        for scope in 0..scopes {
            let window = windows.char_window(scope).unwrap();
            self.rig.world.entity_mut(window).remove::<OsuwariSeat>();
        }
        (seat, windows)
    }

    fn one(&mut self) -> (GhostSeatId, Entity) {
        let (seat, windows) = self.standing(1);
        (seat, windows.char_window(0).unwrap())
    }

    /// お座りを始める。返すのは、始めた呼び出しの中の記録。
    fn begin(
        &mut self,
        (seat, window): (GhostSeatId, Entity),
        tokens: &[&str],
    ) -> Vec<CapturedEvent> {
        self.begin_from((seat, 0, window), tokens, true)
    }

    fn begin_from(
        &mut self,
        (seat, scope, window): (GhostSeatId, u32, Entity),
        tokens: &[&str],
        by_script: bool,
    ) -> Vec<CapturedEvent> {
        self.rig.os.borrow_mut().calls.clear();
        let (spec, notes) = parse_osuwari_tokens(tokens);
        assert!(notes.is_empty(), "{notes:?}");
        let world = &mut self.rig.world;
        let (begun, events) =
            capture(|| begin_osuwari(world, seat, scope, window, spec, by_script, &[]));
        assert!(begun);
        events
    }

    fn at(&self, window: Entity) -> Point {
        position_of(&self.rig.world, window)
    }

    fn bring_forward(&mut self, id: WindowId) {
        self.rig.os.borrow_mut().foreground = Some(id);
    }
}

#[test]
fn beginning_sits_on_the_foreground_window_within_the_call() {
    let mut stage = Stage::new();
    let ghost = stage.one();

    let events = stage.begin(ghost, ACTIVE);

    assert_eq!(stage.at(ghost.1), ON_EDITOR);
    assert_eq!(stage.rig.target(ghost.1), on(EDITOR, 400));
    assert_eq!(stage.rig.seat(ghost.1).last_sat, Some(EDITOR));
    assert_eq!(stage.rig.calls(), ["look", "watch"], "知らせの印は倒さない");
    assert_eq!(stage.rig.watched(), plan(false, &[EDITOR]));
    assert!(testing::woken(), "全体の計画を作り直す刻みを起こしていない");
    let found = one_event_with(&events, "osuwari_target_changed");
    assert_eq!(found.field("reason"), Some("Foreground"));
    assert_eq!(found.field_str("hwnd"), Some("0x1F4"));

    let (next, events) = capture(|| stage.rig.frame());
    assert_eq!(stage.rig.calls(), ["notice", "look", "watch"]);
    assert!(next.noticed && next.windows.is_empty(), "{next:?}");
    assert!(changes(&events).is_empty(), "{events:?}");

    stage.rig.frame();
    assert_eq!(stage.rig.calls(), ["notice"]);
}

#[test]
fn titled_and_numbered_seats_begin_on_their_window() {
    for tokens in [TITLED, &["--target=#500"]] {
        let mut stage = Stage::new();
        stage.bring_forward(DESKTOP);
        let ghost = stage.one();

        stage.begin(ghost, tokens);

        assert_eq!(stage.at(ghost.1), ON_EDITOR, "{tokens:?}");
        assert_eq!(
            stage.rig.watched(),
            plan(true, &[EDITOR]),
            "{tokens:?}: 窓の一覧の知らせも要る"
        );
    }
}

#[test]
fn an_unseatable_foreground_at_the_start_leaves_the_base() {
    let mut stage = Stage::new();
    stage.bring_forward(DESKTOP);
    let ghost = stage.one();

    let events = stage.begin(ghost, ACTIVE);

    assert_eq!(
        stage.at(ghost.1),
        ON_BASE,
        "ほかの窓を重なりの順から探さない"
    );
    assert_eq!(stage.rig.target(ghost.1), None);
    assert!(changes(&events).is_empty(), "{events:?}");
    assert_eq!(stage.rig.watched(), plan(false, &[]));
}

#[test]
fn a_window_naming_the_one_that_sits_on_it_begins_on_the_base() {
    let mut stage = Stage::new();
    let (seat, windows) = stage.standing(2);
    let [sakura, kero] = [0, 1].map(|scope| windows.char_window(scope).unwrap());
    stage.begin_from((seat, 0, sakura), &["--target=#4368"], true);
    assert_eq!(stage.rig.target(sakura), on(char_id(seat, 1), 0));

    stage.begin_from((seat, 1, kero), &["--target=#4352"], true);

    assert_eq!(stage.rig.target(kero), None);
    assert_eq!(stage.at(kero), ON_BASE);
    assert_eq!(stage.rig.target(sakura), on(char_id(seat, 1), 0));
}

#[test]
fn specifying_again_inherits_only_the_last_window() {
    let mut stage = Stage::new();
    let ghost = stage.one();
    stage.begin(ghost, ACTIVE);
    stage.rig.frame();
    stage.bring_forward(DESKTOP);
    stage.rig.set(ghost.1, |seat| seat.clip = ClipState::Held);

    let events = stage.begin(ghost, &["--target=active", "--x=10"]);

    assert_eq!(stage.rig.target(ghost.1), on(EDITOR, 400));
    assert_eq!(stage.rig.seat(ghost.1).clip, ClipState::Clear);
    assert_eq!(
        stage.at(ghost.1),
        Point {
            x: ON_EDITOR.x + 10,
            y: ON_EDITOR.y
        }
    );
    assert!(
        changes(&events).is_empty(),
        "同じ相手のままなら変化ではない: {events:?}"
    );

    stage.rig.os.borrow_mut().move_to(EDITOR, 700);
    stage.rig.frame();
    assert_eq!(
        stage.rig.target(ghost.1),
        on(EDITOR, 700),
        "探す窓の列が同じでも次の刻みで読み直す"
    );
}

#[test]
fn specifying_again_without_a_target_records_the_loss_once() {
    for (tokens, reason) in [(FIX, "Fix"), (&["--target=@none"], "NotFound(Missing)")] {
        let mut stage = Stage::new();
        let ghost = stage.one();
        stage.begin(ghost, ACTIVE);

        let mut events = stage.begin(ghost, tokens);
        events.extend(capture(|| stage.rig.frame()).1);

        assert_eq!(stage.at(ghost.1), ON_BASE, "{tokens:?}");
        let lost = one_event_with(&events, "osuwari_target_changed");
        assert_eq!(lost.field_str("hwnd"), Some("-"), "{tokens:?}");
        assert_eq!(lost.field("reason"), Some(reason), "{tokens:?}");
    }
}

#[test]
fn a_fixed_seat_and_a_group_child_begin_without_reading() {
    let mut stage = Stage::new();
    let (seat, windows) = stage.standing(2);
    let [parent, child] = [0, 1].map(|scope| windows.char_window(scope).unwrap());
    seed_sticky_descript(&mut stage.rig.world, seat, None);
    assert!(apply_set_sticky(
        &mut stage.rig.world,
        seat,
        &["0".into(), "1".into()]
    ));

    stage.begin((seat, parent), FIX);
    let (spec, _) = parse_osuwari_tokens(ACTIVE);
    let world = &mut stage.rig.world;
    assert!(!begin_osuwari(world, seat, 1, child, spec, true, &[]));

    assert_eq!(stage.at(parent), ON_BASE);
    assert!(stage.rig.calls().is_empty());
}

#[test]
fn stopping_forgets_the_last_window_and_ends_the_watch() {
    let mut stage = Stage::new();
    let ghost = stage.one();
    stage.begin(ghost, ACTIVE);
    stage.bring_forward(DESKTOP);

    end_osuwari(&mut stage.rig.world, ghost.1, Anchor::Top, true);
    stage.rig.frame();
    assert_eq!(stage.rig.watched(), WatchPlan::default());

    stage.begin(ghost, ACTIVE);
    assert_eq!(stage.rig.target(ghost.1), None);
    assert_eq!(stage.at(ghost.1), ON_BASE);
}

#[test]
fn a_shell_switch_stops_a_seat_from_either_source_before_it_begins_again() {
    for by_script in [true, false] {
        for (direction, watched) in [
            ("osuwari,--target=active", plan(false, &[])),
            ("free", WatchPlan::default()),
        ] {
            let case = format!("台本={by_script} {direction}");
            let mut stage = Stage::new();
            let (seat, windows) = stage.standing(1);
            let window = windows.char_window(0).unwrap();
            stage.begin_from((seat, 0, window), ACTIVE, by_script);
            stage.rig.frame();
            assert_eq!(stage.rig.watched(), plan(false, &[EDITOR]), "{case}");
            stage.bring_forward(DESKTOP);
            let shell = new_shell(&[("sakura.seriko.alignmenttodesktop", direction)]);
            let balloon = BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: Default::default(),
            };

            let world = &mut stage.rig.world;
            let (_, events) =
                capture(|| apply_shell_descript(world, &windows, &shell, &balloon, &[]));

            one_event_with(&events, "osuwari_stopped");
            let seated = stage.rig.world.get::<OsuwariSeat>(window);
            assert_eq!(seated.is_some(), direction != "free", "{case}");
            if let Some(seated) = seated {
                assert_eq!((seated.target, seated.last_sat), (None, None), "{case}");
                assert_eq!(stage.at(window), ON_BASE, "{case}");
            }
            stage.rig.frame();
            assert_eq!(stage.rig.watched(), watched, "{case}");
        }
    }
}

#[test]
fn beginning_leaves_the_other_windows_watch_and_their_notice() {
    let mut stage = Stage::new();
    let other = stage.rig.one(TITLED);
    stage.rig.frame();
    stage.bring_forward(BROWSER);
    {
        let mut os = stage.rig.os.borrow_mut();
        os.move_to(EDITOR, 700);
        os.raised.facts = true;
    }
    let ghost = stage.one();

    stage.begin(ghost, ACTIVE);

    assert_eq!(stage.rig.target(ghost.1), on(BROWSER, 1000));
    assert_eq!(stage.rig.target(other), on(EDITOR, 400));
    assert_eq!(stage.rig.watched(), plan(true, &[EDITOR, BROWSER]));
    assert!(stage.rig.os.borrow().raised.facts, "知らせの印を倒した");

    let next = stage.rig.frame();
    assert_eq!(next.windows, [other]);
    assert_eq!(stage.rig.target(other), on(EDITOR, 700));
}

#[test]
fn a_refused_registration_at_the_start_unseats_everyone_without_a_retry() {
    let mut stage = Stage::new();
    let other = stage.rig.one(TITLED);
    stage.rig.frame();
    stage.bring_forward(BROWSER);
    stage.rig.os.borrow_mut().refuse = REFUSED;
    let ghost = stage.one();
    testing::clear();

    let events = stage.begin(ghost, ACTIVE);

    one_event_with(&events, "osuwari_watch_failed");
    assert_eq!(stage.at(ghost.1), ON_BASE);
    for window in [ghost.1, other] {
        assert_eq!(stage.rig.target(window), None);
    }
    let lost = one_event_with(&events, "osuwari_target_changed");
    assert_eq!(lost.field("reason"), Some("WatchFailed"));
    assert_eq!(stage.rig.watched(), WatchPlan::default());
    assert!(testing::woken(), "座り直しを待つ窓があるのに起こしていない");

    let (next, events) = capture(|| stage.rig.frame());
    assert_eq!(stage.rig.calls(), ["notice"], "やり直しを重ねた");
    assert_eq!(next.windows, [other], "相手を失った窓を座り直させない");
    assert!(events_with(&events, "osuwari_watch_failed").is_empty());
    assert!(stage.rig.frame().windows.is_empty());

    stage.rig.os.borrow_mut().refuse = None;
    stage.begin(ghost, ACTIVE);
    assert_eq!(stage.rig.target(ghost.1), on(BROWSER, 1000));
    let next = stage.rig.frame();
    assert_eq!(next.windows, [other], "始め直しでほかの窓も戻る");
    assert_eq!(stage.rig.target(other), on(EDITOR, 400));
}

#[test]
fn a_refused_start_with_nobody_else_records_no_change_and_is_not_retried() {
    let mut stage = Stage::new();
    stage.rig.os.borrow_mut().refuse = REFUSED;
    let ghost = stage.one();

    let events = stage.begin(ghost, ACTIVE);

    assert!(changes(&events).is_empty(), "{events:?}");
    stage.rig.frame();
    assert_eq!(stage.rig.calls(), ["notice"]);
}

#[test]
fn a_refused_start_clears_the_target_of_a_window_that_joined_a_group() {
    let mut stage = Stage::new();
    let (seat, windows) = stage.rig.ghost(&[FIX, ACTIVE]);
    let child = windows.char_window(1).unwrap();
    stage.rig.frame();
    assert_eq!(stage.rig.target(child), on(EDITOR, 400));
    let ghost = stage.one();
    seed_sticky_descript(&mut stage.rig.world, seat, None);
    assert!(apply_set_sticky(
        &mut stage.rig.world,
        seat,
        &["0".into(), "1".into()]
    ));
    stage.bring_forward(BROWSER);
    stage.rig.os.borrow_mut().refuse = REFUSED;

    stage.begin(ghost, ACTIVE);
    stage.rig.frame();

    assert_eq!(stage.rig.target(child), None);
}

#[test]
fn a_window_unseated_twice_before_the_next_frame_is_returned_once() {
    let mut stage = Stage::new();
    let first = stage.one();
    let second = stage.one();
    stage.begin(first, ACTIVE);
    for _ in 0..2 {
        stage.rig.os.borrow_mut().refuse = REFUSED;
        stage.begin(second, TITLED);
        assert_eq!(stage.rig.target(first.1), None);
        stage.rig.os.borrow_mut().refuse = None;
        stage.begin(first, ACTIVE);
        assert_eq!(stage.rig.target(first.1), on(EDITOR, 400));
    }

    let next = stage.rig.frame();

    let times = next.windows.iter().filter(|&&w| w == first.1).count();
    assert_eq!(times, 1, "{next:?}");
}

#[test]
fn a_world_without_the_port_begins_on_the_base_and_says_so_once() {
    let mut stage = Stage::new();
    stage.rig.world.remove_non_send::<OtherWindows>();
    let ghost = stage.one();

    let mut events = stage.begin(ghost, ACTIVE);
    events.extend(stage.begin(ghost, TITLED));
    events.extend(capture(|| stage.rig.frame()).1);

    assert_eq!(stage.at(ghost.1), ON_BASE);
    one_event_with(&events, "osuwari_watch_unavailable");
    assert!(changes(&events).is_empty(), "{events:?}");
}
