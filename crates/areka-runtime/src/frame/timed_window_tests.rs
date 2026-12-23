//! 時間つきの窓の相の檻（席の窓の足場・差し込んだ時刻）。

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use areka_emo_compose::ScaleRatio;
use areka_kanade::talk::{FlowId, ParallelId, ReleaseLine};
use areka_placement::seat::GhostSeatId;
use areka_sakura::{EasingChoice, TalkId};
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use wintf::ecs::world::tick_waker::testing;
use wintf::ecs::{FrameTime, WindowHidden};

use super::super::run_move_drain_with;
use super::super::shared_test_support::{steady_harness, wiring};
use super::super::test_support::{
    FrameHarness, all_shown, capture_logs, pos_of, tick_wake_lock, zero_clock,
};
use super::super::timed_move::MoveEndKind;
use super::{LookState, TimedRequest, TimedWindows, run_timed_window_phase};
use crate::look_cue_args::{AlphaDirective, LookValue, ScalingDirective};
use crate::move_cue::{
    CueStamp, MotionSpec, MoveMode, PositionCue, ReleaseToken, parse_move_directive,
};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn motion(duration: TimeSpan) -> MotionSpec {
    MotionSpec {
        duration,
        easing: EasingChoice::Linear,
    }
}

fn stamp(fire_time: TimePoint) -> CueStamp {
    CueStamp {
        fire_time,
        flow: Some(FlowId::Main(TalkId(7))),
    }
}

fn scaling(scope: u32, to: f64, duration: TimeSpan, stamp: CueStamp) -> TimedRequest {
    TimedRequest::SetScaling {
        directive: ScalingDirective {
            scope,
            x: LookValue::Percent(to),
            y: LookValue::Percent(to),
        },
        motion: motion(duration),
        stamp,
    }
}

fn alpha(scope: u32, to: f64, duration: TimeSpan, fire: TimePoint) -> TimedRequest {
    TimedRequest::SetAlpha {
        directive: AlphaDirective {
            scope,
            value: LookValue::Percent(to),
        },
        motion: motion(duration),
        stamp: stamp(fire),
    }
}

type Released = Receiver<(FlowId, TimePoint)>;

fn token() -> (ReleaseToken, Released) {
    let (tx, rx) = channel();
    let line = ReleaseLine::new(move |flow, at| tx.send((flow, at)).is_ok());
    (
        ReleaseToken::for_test(FlowId::Main(TalkId(7)), line, zero_clock()),
        rx,
    )
}

/// `scope` の窓を原点基準の横 `x` へ `duration` で動かす同期の移動。
fn move_x(
    scope: u32,
    x: i32,
    duration: TimeSpan,
    fire: TimePoint,
    release: Option<ReleaseToken>,
) -> TimedRequest {
    let tokens = [format!("--X={x}"), "--base=global".to_string()];
    TimedRequest::Move {
        directive: parse_move_directive(scope, &tokens).directive,
        motion: motion(duration),
        mode: MoveMode::Sync {
            event: Some("OnDone".into()),
        },
        stamp: stamp(fire),
        release,
        k: ScaleRatio::ONE,
    }
}

fn x_of(harness: &FrameHarness, scope: usize) -> i32 {
    pos_of(&harness.world, harness.char_window(scope))
        .expect("位置がある")
        .x
}

fn reasons(logs: &[String]) -> Vec<&str> {
    logs.iter()
        .filter(|l| l.contains("move_release_dropped"))
        .filter_map(|l| l.split("reason=\"").nth(1)?.split('"').next())
        .collect()
}

#[test]
fn a_timed_alpha_becomes_a_change_and_settles_on_its_end_value() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    timed.accept(alpha(0, 0.0, ms(1000), at_ms(100)));

    assert!(
        timed.advance(&mut harness.world, SEAT, at_ms(600)).running,
        "走っている"
    );
    assert_eq!(timed.look(0).alpha, 50.0);

    assert!(
        !timed.advance(&mut harness.world, SEAT, at_ms(1100)).running,
        "終わった"
    );
    assert_eq!(timed.look(0).alpha, 0.0);
}

/// 届いた順でなく発火時刻の順に変化へ直す（後の瞬時の指令が先の時間つきの変化を止める）。
#[test]
fn requests_turn_into_changes_in_fire_time_order() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    timed.accept(alpha(0, 30.0, TimeSpan::ZERO, at_ms(200)));
    timed.accept(alpha(0, 0.0, ms(1000), at_ms(0)));

    let running = timed.advance(&mut harness.world, SEAT, at_ms(500)).running;

    assert_eq!(timed.look(0).alpha, 30.0);
    assert!(!running, "瞬時の指令が時間つきの変化を止めた");
}

#[test]
fn scaling_changes_each_axis_and_keep_leaves_the_axis() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    timed.accept(TimedRequest::SetScaling {
        directive: ScalingDirective {
            scope: 1,
            x: LookValue::Percent(200.0),
            y: LookValue::Keep,
        },
        motion: motion(ms(1000)),
        stamp: stamp(at_ms(0)),
    });

    timed.advance(&mut harness.world, SEAT, at_ms(500));

    assert_eq!(
        timed.look(1),
        LookState {
            tag: (150.0, 100.0),
            alpha: 100.0
        }
    );
}

#[test]
fn a_request_without_its_window_changes_nothing_and_warns_once() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    timed.accept(alpha(5, 0.0, ms(1000), at_ms(0)));
    timed.accept(move_x(5, 10, ms(500), at_ms(0), Some(release)));

    let mut ended = Vec::new();
    let logs = capture_logs(|| {
        let advanced = timed.advance(&mut harness.world, SEAT, at_ms(100));
        assert!(!advanced.running);
        ended = advanced.ended;
    });

    assert_eq!(timed.look(5), LookState::default());
    assert!(!timed.moving(5));
    assert_eq!(
        ended
            .iter()
            .map(|e| (e.scope, e.kind, e.elapsed))
            .collect::<Vec<_>>(),
        vec![(5, MoveEndKind::Missing, TimeSpan::ZERO)],
        "移動は窓が無い種で終わる"
    );
    let missing: Vec<_> = logs
        .iter()
        .filter(|l| l.contains("timed_target_missing"))
        .collect();
    assert_eq!(missing.len(), 2, "{logs:?}");
    assert!(
        missing
            .iter()
            .all(|l| l.contains("level=WARN") && l.contains("scope=5"))
    );
    assert!(missing[0].contains("command=\"set,alpha\""), "{logs:?}");
    assert!(missing[1].contains("command=\"move\""), "{logs:?}");
    assert!(ended[0].release.is_some(), "窓が無い種が札を運ぶ");
    assert_eq!(released.try_recv(), Err(TryRecvError::Empty));
    assert!(reasons(&logs).is_empty(), "{logs:?}");
}

#[test]
fn cancel_without_a_running_move_does_nothing() {
    let mut harness = steady_harness();
    let before = x_of(&harness, 0);
    let mut timed = TimedWindows::default();
    timed.accept(TimedRequest::MoveCancel {
        scope: 0,
        stamp: stamp(at_ms(0)),
    });

    let logs = capture_logs(|| {
        assert!(!timed.advance(&mut harness.world, SEAT, at_ms(100)).running);
    });

    assert_eq!(x_of(&harness, 0), before);
    assert!(
        logs.iter()
            .all(|l| !l.contains("level=WARN") && !l.contains("move_applied")),
        "{logs:?}"
    );
}

/// 時間つきの移動は変化になり、終わりの時刻に行き先へ着き、札を着いた種へ移す。
#[test]
fn a_timed_move_lands_on_its_destination_at_the_end_and_hands_its_token_to_the_seed() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    timed.accept(move_x(1, 10, ms(500), at_ms(0), Some(release)));

    assert!(timed.advance(&mut harness.world, SEAT, at_ms(250)).running);
    assert!(timed.moving(1));
    assert_eq!(released.try_recv(), Err(TryRecvError::Empty));

    let mut ended = Vec::new();
    let logs = capture_logs(|| {
        let advanced = timed.advance(&mut harness.world, SEAT, at_ms(500));
        assert!(!advanced.running);
        ended = advanced.ended;
    });

    assert_eq!(x_of(&harness, 1), 10);
    assert!(!timed.moving(1));
    assert_eq!(ended.len(), 1);
    assert!(ended[0].release.is_some(), "着いた種が札を運ぶ");
    assert_eq!(released.try_recv(), Err(TryRecvError::Empty));
    assert!(reasons(&logs).is_empty(), "{logs:?}");
}

#[test]
fn cancel_stops_a_running_move_at_its_fire_time() {
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let mut timed = TimedWindows::default();
    timed.accept(move_x(1, start + 1000, ms(1000), at_ms(0), None));
    timed.accept(TimedRequest::MoveCancel {
        scope: 1,
        stamp: stamp(at_ms(250)),
    });

    assert!(!timed.advance(&mut harness.world, SEAT, at_ms(400)).running);

    assert_eq!(x_of(&harness, 1), start + 250);
    assert!(!timed.moving(1));
}

/// ゴーストが降りて状態ごと落ちると、動いている途中の移動の札も区切りを解く。
#[test]
fn dropping_the_state_releases_a_flight_token() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    timed.accept(move_x(1, 10, ms(500), at_ms(0), Some(release)));
    timed.advance(&mut harness.world, SEAT, at_ms(100));

    let logs = capture_logs(|| drop(timed));

    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), TimePoint::ZERO))
    );
    assert_eq!(reasons(&logs), vec!["dropped"]);
}

/// 相は受け付けた指令をフレームの時刻で進め、変化が残っていれば次のフレームを起こす。
#[test]
fn the_phase_advances_to_the_frame_time_and_wakes_while_running() {
    let _wake = tick_wake_lock();
    let mut harness = steady_harness();
    let (_tx, mut wiring) = wiring();
    wiring
        .timed
        .borrow_mut()
        .accept(alpha(0, 0.0, ms(1000), at_ms(0)));
    harness.world.insert_resource(FrameTime(at_ms(250)));
    testing::clear();

    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);

    assert_eq!(wiring.timed.borrow().look(0).alpha, 75.0);
    assert!(testing::woken(), "走っている間は次のフレームを起こす");

    harness.world.insert_resource(FrameTime(at_ms(1000)));
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);
    assert_eq!(wiring.timed.borrow().look(0).alpha, 0.0);
}

/// 相 15 は時間つきの移動と倍率・透明度を窓へ当てずに受け付けの列へ入れ、相 15b がそれを進める。
#[test]
fn the_move_drain_hands_timed_cues_to_the_timed_phase() {
    let mut harness = steady_harness();
    let before = x_of(&harness, 1);
    let (tx, mut wiring) = wiring();
    let tokens = ["--X=10", "--base=global", "--time=500"].map(String::from);
    let parsed = parse_move_directive(1, &tokens);
    tx.send(PositionCue::Move {
        directive: parsed.directive,
        motion: motion(ms(500)),
        mode: MoveMode::Async { event: None },
        stamp: stamp(at_ms(0)),
        release: None,
    })
    .expect("送れる");
    tx.send(PositionCue::SetAlpha {
        directive: AlphaDirective {
            scope: 0,
            value: LookValue::Percent(0.0),
        },
        motion: motion(ms(500)),
        stamp: stamp(at_ms(0)),
    })
    .expect("送れる");

    run_move_drain_with(&wiring, &all_shown, SEAT, &mut harness.world);
    assert_eq!(
        x_of(&harness, 1),
        before,
        "相 15 は時間つきの移動を当てない"
    );

    harness.world.insert_resource(FrameTime(at_ms(500)));
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);

    assert_eq!(x_of(&harness, 1), 10);
    assert_eq!(wiring.timed.borrow().look(0).alpha, 0.0);
}

/// シェルの切り替えで、移動は窓へ書かずに止まり、知らせの種を作らずに区切りを解く。倍率と透明度は
/// 終わりの値へ飛んで保たれる。
#[test]
fn a_shell_switch_stops_moves_quietly_and_keeps_looks_at_their_end_values() {
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    timed.accept(move_x(1, start + 1000, ms(1000), at_ms(0), Some(release)));
    timed.accept(scaling(0, 200.0, ms(1000), stamp(at_ms(0))));
    timed.accept(alpha(0, 0.0, ms(1000), at_ms(0)));
    timed.advance(&mut harness.world, SEAT, at_ms(250));
    assert_eq!(x_of(&harness, 1), start + 250, "前提");

    let logs = capture_logs(|| timed.on_shell_switched(&mut harness.world, SEAT, at_ms(400)));

    let kept = LookState {
        tag: (200.0, 200.0),
        alpha: 0.0,
    };
    assert!(!timed.moving(1));
    assert_eq!(timed.look(0), kept);
    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), TimePoint::ZERO))
    );
    assert_eq!(reasons(&logs), vec!["shell_switched"]);

    let after = timed.advance(&mut harness.world, SEAT, at_ms(600));
    assert!(!after.running);
    assert!(after.ended.is_empty(), "知らせの種を作らない");
    assert_eq!(x_of(&harness, 1), start + 250, "止めた窓へ書かない");
    assert_eq!(timed.look(0), kept, "保つ");
}

/// スコープが消えると、その変化は捨てられ、移動は窓が無い種で終わる。ほかのスコープは続く。
#[test]
fn removing_a_scope_drops_its_changes_and_ends_its_move_as_missing() {
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    timed.accept(move_x(1, start + 1000, ms(1000), at_ms(0), Some(release)));
    timed.accept(alpha(1, 0.0, ms(1000), at_ms(0)));
    timed.accept(alpha(0, 0.0, ms(1000), at_ms(0)));
    timed.advance(&mut harness.world, SEAT, at_ms(250));

    let logs = capture_logs(|| timed.remove_scope(1, at_ms(400)));

    assert!(!timed.moving(1));
    assert_eq!(timed.look(1), LookState::default());
    assert_eq!(released.try_recv(), Err(TryRecvError::Empty));
    assert!(reasons(&logs).is_empty(), "{logs:?}");

    let after = timed.advance(&mut harness.world, SEAT, at_ms(600));
    assert!(after.ended[0].release.is_some(), "窓が無い種が札を運ぶ");
    assert_eq!(
        after
            .ended
            .iter()
            .map(|e| (e.scope, e.kind, e.elapsed))
            .collect::<Vec<_>>(),
        vec![(1, MoveEndKind::Missing, ms(400))]
    );
    assert_eq!(timed.look(1), LookState::default(), "捨てた変化は戻らない");
    assert_eq!(timed.look(0).alpha, 40.0, "ほかのスコープの変化は続く");
    assert_eq!(x_of(&harness, 1), start + 250, "捨てた移動は書かない");
}

/// 中断で、そのとき出ていたトークの変化は終わりの値へ飛び、自然に終わったときと同じ道で確定する。
/// ほかのトークの変化は続く。
#[test]
fn a_user_break_concludes_the_visible_talks_changes_like_a_natural_end() {
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    timed.accept(move_x(1, start + 1000, ms(1000), at_ms(0), Some(release)));
    timed.accept(alpha(0, 0.0, ms(1000), at_ms(0)));
    let other = CueStamp {
        fire_time: at_ms(0),
        flow: Some(FlowId::Main(TalkId(8))),
    };
    timed.accept(scaling(0, 200.0, ms(1000), other));
    timed.advance(&mut harness.world, SEAT, at_ms(250));

    timed.note_user_break(Some(TalkId(7)));
    let mut advanced = None;
    let logs = capture_logs(|| {
        advanced = Some(timed.advance(&mut harness.world, SEAT, at_ms(400)));
    });
    let advanced = advanced.expect("進めた");

    assert_eq!(x_of(&harness, 1), start + 1000, "行き先へ着く");
    assert!(!timed.moving(1));
    assert_eq!(
        advanced
            .ended
            .iter()
            .map(|e| (e.scope, e.kind, e.remaining.map(|r| r.x), e.elapsed))
            .collect::<Vec<_>>(),
        vec![(1, MoveEndKind::Arrived, Some(0), ms(400))]
    );
    assert!(advanced.ended[0].release.is_some(), "着いた種が札を運ぶ");
    assert_eq!(released.try_recv(), Err(TryRecvError::Empty));
    assert!(reasons(&logs).is_empty(), "{logs:?}");
    assert!(
        logs.iter().any(|l| l.contains("move_applied")),
        "着地の道: {logs:?}"
    );
    assert_eq!(timed.look(0).alpha, 0.0);
    assert_eq!(timed.look(0).tag, (140.0, 140.0), "ほかのトークは続く");
    assert!(advanced.running);
}

/// パラレルの流れの変化は、番号が中断したトークと同じでも飛ばない。
#[test]
fn a_user_break_leaves_changes_of_parallel_flows_running() {
    for id in [
        ParallelId::Script(TalkId(7)),
        ParallelId::Section {
            talk: TalkId(7),
            index: 1,
        },
    ] {
        let mut harness = steady_harness();
        let start = x_of(&harness, 1);
        let mut timed = TimedWindows::default();
        let flow_stamp = CueStamp {
            fire_time: at_ms(0),
            flow: Some(FlowId::Parallel(id)),
        };
        timed.accept(scaling(0, 200.0, ms(1000), flow_stamp));
        let mut request = move_x(1, start + 1000, ms(1000), at_ms(0), None);
        let TimedRequest::Move { stamp, .. } = &mut request else {
            panic!("移動の指令");
        };
        *stamp = flow_stamp;
        timed.accept(request);
        timed.advance(&mut harness.world, SEAT, at_ms(250));

        timed.note_user_break(Some(TalkId(7)));
        timed.advance(&mut harness.world, SEAT, at_ms(400));

        assert_eq!(timed.look(0).tag, (140.0, 140.0), "{id:?}");
        assert!(timed.moving(1), "{id:?}");
        assert_eq!(x_of(&harness, 1), start + 400, "{id:?}");
    }
}

/// 番号の無いトークの中断は何も飛ばさない。
#[test]
fn a_user_break_without_a_talk_number_concludes_nothing() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    timed.accept(alpha(0, 0.0, ms(1000), at_ms(0)));

    timed.note_user_break(None);
    timed.advance(&mut harness.world, SEAT, at_ms(400));

    assert_eq!(timed.look(0).alpha, 60.0);
}

/// 先へ進める働きの口も、そのトークの変化を終わりの値へ飛ばす。
#[test]
fn concluding_a_talk_lands_its_changes_on_their_end_values() {
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let mut timed = TimedWindows::default();
    timed.accept(move_x(1, start + 1000, ms(1000), at_ms(0), None));
    timed.accept(scaling(0, 50.0, ms(1000), stamp(at_ms(0))));
    timed.advance(&mut harness.world, SEAT, at_ms(250));

    timed.conclude_talk(TalkId(7));
    let advanced = timed.advance(&mut harness.world, SEAT, at_ms(300));

    assert_eq!(x_of(&harness, 1), start + 1000);
    assert_eq!(timed.look(0).tag, (50.0, 50.0));
    assert!(!advanced.running);
    assert_eq!(advanced.ended.len(), 1);
}

/// 交代モードで窓が隠れている間も時計は進み、出たときはその時刻の値で書く。
#[test]
fn changes_keep_advancing_while_the_windows_are_hidden() {
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let windows = [harness.char_window(0), harness.char_window(1)];
    for window in windows {
        harness.world.entity_mut(window).insert(WindowHidden);
    }
    let mut timed = TimedWindows::default();
    timed.accept(move_x(1, start + 1000, ms(1000), at_ms(0), None));
    timed.accept(alpha(0, 0.0, ms(1000), at_ms(0)));

    timed.advance(&mut harness.world, SEAT, at_ms(500));
    assert_eq!(x_of(&harness, 1), start + 500);
    assert_eq!(timed.look(0).alpha, 50.0);

    for window in windows {
        harness.world.entity_mut(window).remove::<WindowHidden>();
    }
    timed.advance(&mut harness.world, SEAT, at_ms(750));
    assert_eq!(x_of(&harness, 1), start + 750);
    assert_eq!(timed.look(0).alpha, 25.0);
}

/// ゴーストが降りると見え方も落ち、次のゴーストの席は倍率 100%・不透明から始まる。
#[test]
fn the_next_ghost_starts_at_full_scale_and_opaque() {
    let mut harness = steady_harness();
    let (_tx, mut first) = wiring();
    first
        .timed
        .borrow_mut()
        .accept(scaling(0, 200.0, TimeSpan::ZERO, stamp(at_ms(0))));
    first
        .timed
        .borrow_mut()
        .accept(alpha(0, 0.0, TimeSpan::ZERO, at_ms(0)));
    harness.world.insert_resource(FrameTime(at_ms(0)));
    run_timed_window_phase(&mut first, SEAT, &mut harness.world);
    assert_ne!(first.timed.borrow().look(0), LookState::default(), "前提");
    drop(first);

    let (_tx, next) = wiring();

    assert_eq!(next.timed.borrow().look(0), LookState::default());
}

/// 切り替えの時刻までに着いていた移動は、着いたとして確定する。
#[test]
fn a_move_that_arrived_before_the_shell_switch_lands_as_arrived() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    timed.accept(move_x(1, 10, ms(500), at_ms(0), None));
    timed.advance(&mut harness.world, SEAT, at_ms(250));

    timed.on_shell_switched(&mut harness.world, SEAT, at_ms(600));

    assert_eq!(x_of(&harness, 1), 10);
    let after = timed.advance(&mut harness.world, SEAT, at_ms(600));
    assert_eq!(
        after
            .ended
            .iter()
            .map(|e| (e.scope, e.kind, e.elapsed))
            .collect::<Vec<_>>(),
        vec![(1, MoveEndKind::Arrived, ms(500))]
    );
}

fn frame_time_missing(logs: &[String]) -> usize {
    logs.iter()
        .filter(|l| l.contains("event=\"timed_frame_time_missing\"") && l.contains("level=ERROR"))
        .count()
}

/// フレームの時刻が無いままスコープを外すと、移動は最後に進めたフレームの時刻で止まり、`error!` を 1 回残す。
#[test]
fn removing_a_scope_without_a_frame_time_stops_its_move_at_the_last_advanced_frame() {
    let _wake = tick_wake_lock();
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let (_tx, mut wiring) = wiring();
    wiring
        .timed
        .borrow_mut()
        .accept(move_x(1, start + 1000, ms(1000), at_ms(0), None));
    harness.world.insert_resource(FrameTime(at_ms(250)));
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);
    harness.world.remove_resource::<FrameTime>();

    let logs = capture_logs(|| wiring.remove_scope(SEAT, &mut harness.world, 1, "test"));

    assert_eq!(frame_time_missing(&logs), 1, "{logs:?}");
    let after = wiring
        .timed
        .get_mut()
        .advance(&mut harness.world, SEAT, at_ms(600));
    assert_eq!(
        after
            .ended
            .iter()
            .map(|e| (e.scope, e.kind, e.elapsed))
            .collect::<Vec<_>>(),
        vec![(1, MoveEndKind::Missing, ms(250))]
    );
}

/// フレームの時刻が無いままシェルを切り替えると、最後に進めたフレームの時刻で判断し、後の時刻で着いたことにしない。
#[test]
fn a_shell_switch_without_a_frame_time_uses_the_last_advanced_frame() {
    let mut harness = steady_harness();
    let start = x_of(&harness, 1);
    let mut timed = TimedWindows::default();
    timed.accept(move_x(1, start + 1000, ms(500), at_ms(0), None));
    timed.advance(&mut harness.world, SEAT, at_ms(250));
    let mut at = TimePoint::ZERO;

    let logs = capture_logs(|| {
        at = timed.frame_now(&harness.world, SEAT, "shell_switch");
        timed.on_shell_switched(&mut harness.world, SEAT, at);
    });

    assert_eq!(at, at_ms(250));
    assert_eq!(frame_time_missing(&logs), 1, "{logs:?}");
    let after = timed.advance(&mut harness.world, SEAT, at_ms(600));
    assert!(
        after.ended.is_empty(),
        "着いたことにしない: {:?}",
        after.ended
    );
    assert_eq!(x_of(&harness, 1), start + 500, "止めた窓へ書かない");
}

/// 走っている変化が無ければ、フレームの時刻が無くても `error!` を残さない。
#[test]
fn a_missing_frame_time_with_nothing_running_logs_no_error() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    timed.accept(alpha(0, 0.0, ms(100), at_ms(0)));
    assert!(
        !timed.advance(&mut harness.world, SEAT, at_ms(250)).running,
        "前提"
    );
    let mut at = TimePoint::ZERO;

    let logs = capture_logs(|| at = timed.frame_now(&harness.world, SEAT, "shell_switch"));

    assert_eq!(at, at_ms(250));
    assert!(!logs.iter().any(|l| l.contains("level=ERROR")), "{logs:?}");
}
