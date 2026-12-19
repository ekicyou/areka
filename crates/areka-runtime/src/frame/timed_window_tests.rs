//! 時間つきの窓の相の檻（席の窓の足場・差し込んだ時刻）。

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use areka_emo_compose::ScaleRatio;
use areka_kanade::talk::ReleaseLine;
use areka_placement::seat::GhostSeatId;
use areka_sakura::{EasingChoice, TalkId};
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use wintf::ecs::FrameTime;
use wintf::ecs::world::tick_waker::testing;

use super::super::run_move_drain_with;
use super::super::shared_test_support::{steady_harness, wiring};
use super::super::test_support::{
    FrameHarness, all_shown, capture_logs, pos_of, tick_wake_lock, zero_clock,
};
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
        talk: Some(TalkId(7)),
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

type Released = Receiver<(TalkId, TimePoint)>;

fn token() -> (ReleaseToken, Released) {
    let (tx, rx) = channel();
    let line = ReleaseLine::new(move |talk, at| tx.send((talk, at)).is_ok());
    (ReleaseToken::for_test(TalkId(7), line, zero_clock()), rx)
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

    let logs = capture_logs(|| {
        assert!(!timed.advance(&mut harness.world, SEAT, at_ms(100)).running);
    });

    assert_eq!(timed.look(5), LookState::default());
    assert!(!timed.moving(5));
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
    assert_eq!(released.try_recv(), Ok((TalkId(7), TimePoint::ZERO)));
    assert_eq!(reasons(&logs), vec!["target_missing"]);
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

/// 時間つきの移動は変化になり、終わりの時刻に行き先へ着いて区切りを 1 回だけ解く。
#[test]
fn a_timed_move_lands_on_its_destination_at_the_end_and_releases_once() {
    let mut harness = steady_harness();
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    timed.accept(move_x(1, 10, ms(500), at_ms(0), Some(release)));

    assert!(timed.advance(&mut harness.world, SEAT, at_ms(250)).running);
    assert!(timed.moving(1));
    assert_eq!(released.try_recv(), Err(TryRecvError::Empty));

    let logs = capture_logs(|| {
        assert!(!timed.advance(&mut harness.world, SEAT, at_ms(500)).running);
    });

    assert_eq!(x_of(&harness, 1), 10);
    assert!(!timed.moving(1));
    assert_eq!(released.try_recv(), Ok((TalkId(7), TimePoint::ZERO)));
    assert!(released.try_recv().is_err(), "解くのは 1 回");
    assert_eq!(reasons(&logs), vec!["arrived"]);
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

    assert_eq!(released.try_recv(), Ok((TalkId(7), TimePoint::ZERO)));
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
