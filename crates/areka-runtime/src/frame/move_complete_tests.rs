//! 移動の終わりの知らせの檻（席の窓の足場・差し込んだ時刻・試験の kanade の受け手）。

use std::sync::mpsc::{Receiver, channel};

use areka_kanade::talk::{FlowId, ReleaseLine};
use areka_kanade::{KanadeMsg, MoveCompleteNotice, MoveFinished, MoveResult};
use areka_placement::resolver::PointPx;
use areka_placement::seat::GhostSeatId;
use areka_sakura::{EasingChoice, TalkId};
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use wintf::ecs::{FrameTime, WindowPos};

use super::super::RuntimeWiring;
use super::super::run_move_drain_with;
use super::super::shared_test_support::{attach_kanade, steady_harness, test_kanade, wiring};
use super::super::test_support::{FrameHarness, all_shown, capture_logs, pos_of, zero_clock};
use super::super::timed_window::run_timed_window_phase;
use crate::move_cue::{
    CueStamp, MotionSpec, MoveMode, PositionCue, ReleaseToken, parse_move_directive,
};
use crate::session_hooks::{NO_BODY, SessionHooks};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

type Released = Receiver<(FlowId, TimePoint)>;

fn token() -> (ReleaseToken, Released) {
    let (tx, rx) = channel();
    let line = ReleaseLine::new(move |flow, at| tx.send((flow, at)).is_ok());
    (
        ReleaseToken::for_test(FlowId::Main(TalkId(7)), line, zero_clock()),
        rx,
    )
}

fn sync(event: Option<&str>) -> MoveMode {
    MoveMode::Sync {
        event: event.map(Into::into),
    }
}

fn move_cue(
    scope: u32,
    x: i32,
    duration: TimeSpan,
    fire: TimePoint,
    mode: MoveMode,
    release: Option<ReleaseToken>,
) -> PositionCue {
    let tokens = [format!("--X={x}"), "--base=global".to_string()];
    PositionCue::Move {
        directive: parse_move_directive(scope, &tokens).directive,
        motion: MotionSpec {
            duration,
            easing: EasingChoice::Linear,
        },
        mode,
        stamp: CueStamp {
            fire_time: fire,
            flow: Some(FlowId::Main(TalkId(7))),
        },
        release,
    }
}

fn at(harness: &FrameHarness, scope: usize) -> PointPx {
    let p = pos_of(&harness.world, harness.char_window(scope)).expect("位置がある");
    PointPx { x: p.x, y: p.y }
}

/// 相 15 と相 15b を `now_ms` のフレームで 1 回ずつ回す。
fn frame(wiring: &mut RuntimeWiring, harness: &mut FrameHarness, now_ms: i64) {
    harness.world.insert_resource(FrameTime(at_ms(now_ms)));
    run_move_drain_with(wiring, &all_shown, SEAT, &mut harness.world);
    run_timed_window_phase(wiring, SEAT, &mut harness.world);
}

fn finished(rx: &Receiver<KanadeMsg>) -> Vec<MoveFinished> {
    rx.try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::MoveFinished(f) => Some(f),
            _ => None,
        })
        .collect()
}

fn notices(rx: &Receiver<KanadeMsg>) -> Vec<MoveCompleteNotice> {
    finished(rx).into_iter().map(|f| f.notice).collect()
}

fn warned<'a>(logs: &'a [String], name: &str) -> Vec<&'a String> {
    let needle = format!("event=\"{name}\"");
    logs.iter()
        .filter(|l| l.contains(&needle) && l.contains("level=WARN"))
        .collect()
}

/// 着いた同期の移動は、着いた位置・残り 0・経過の知らせと取っ手を渡し、札で区切りを解かない。
#[test]
fn an_arrived_sync_move_hands_its_notice_and_handle_to_kanade() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    let y = at(&harness, 1).y;
    let (tx, mut wiring) = wiring();
    let (release, released) = token();
    tx.send(move_cue(
        1,
        10,
        ms(500),
        at_ms(0),
        sync(Some("OnDone")),
        Some(release),
    ))
    .expect("送れる");
    frame(&mut wiring, &mut harness, 250);
    assert!(finished(&rx).is_empty(), "動いている間は送らない");

    let logs = capture_logs(|| frame(&mut wiring, &mut harness, 500));

    let mut sent = finished(&rx);
    assert_eq!(sent.len(), 1);
    let f = sent.remove(0);
    assert_eq!(f.flow, Some(FlowId::Main(TalkId(7))));
    assert_eq!(
        f.notice,
        MoveCompleteNotice {
            id: "OnDone".into(),
            scope: 1,
            result: MoveResult::Complete,
            position: Some((10, y)),
            remaining: Some((0, 0)),
            elapsed_ms: 500,
        }
    );
    assert!(released.try_recv().is_err(), "札では解かない");
    assert!(warned(&logs, "move_release_dropped").is_empty(), "{logs:?}");
    let handle = f.release.expect("取っ手を渡す");
    assert_eq!(handle.flow(), FlowId::Main(TalkId(7)));
    handle.release(at_ms(600)).expect("解ける");
    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), at_ms(600)))
    );
}

/// 止めた移動は、止めた位置と残りと経過の `canceled` を送る。
#[test]
fn a_canceled_move_reports_where_it_stopped() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    let start = at(&harness, 1);
    let (tx, mut wiring) = wiring();
    let async_id = MoveMode::Async {
        event: Some("OnDone".into()),
    };
    tx.send(move_cue(
        1,
        start.x + 1000,
        ms(1000),
        at_ms(0),
        async_id,
        None,
    ))
    .expect("送れる");
    tx.send(PositionCue::MoveCancel {
        scope: 1,
        stamp: CueStamp {
            fire_time: at_ms(250),
            flow: Some(FlowId::Main(TalkId(7))),
        },
    })
    .expect("送れる");

    frame(&mut wiring, &mut harness, 400);

    let sent = finished(&rx);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].release.is_none(), "非同期の移動は取っ手を持たない");
    assert_eq!(
        sent[0].notice,
        MoveCompleteNotice {
            id: "OnDone".into(),
            scope: 1,
            result: MoveResult::Canceled,
            position: Some((start.x + 250, start.y)),
            remaining: Some((750, 0)),
            elapsed_ms: 250,
        }
    );
}

/// 次の移動に置き換えられた移動は `canceled` を送り、同期なら取っ手も渡す。
#[test]
fn a_replaced_move_reports_canceled_with_its_handle() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    let start = at(&harness, 1);
    let (tx, mut wiring) = wiring();
    let (release, released) = token();
    tx.send(move_cue(
        1,
        start.x + 1000,
        ms(1000),
        at_ms(0),
        sync(Some("OnFirst")),
        Some(release),
    ))
    .expect("送れる");
    frame(&mut wiring, &mut harness, 100);
    tx.send(move_cue(1, start.x, ms(1000), at_ms(100), sync(None), None))
        .expect("送れる");

    frame(&mut wiring, &mut harness, 100);

    let mut sent = finished(&rx);
    assert_eq!(sent.len(), 1, "ID の無い次の移動は送らない");
    let f = sent.remove(0);
    let notice = f.notice;
    assert_eq!(notice.id, "OnFirst");
    assert_eq!(notice.result, MoveResult::Canceled);
    assert_eq!(notice.position, Some((start.x + 100, start.y)));
    assert_eq!(notice.remaining, Some((900, 0)));
    assert_eq!(notice.elapsed_ms, 100);
    assert!(f.release.is_some());
    assert!(released.try_recv().is_err());
}

/// 窓が無い移動は位置と残りを空にした `canceled` を送る。
#[test]
fn a_move_without_its_window_reports_canceled_without_position() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    let (tx, mut wiring) = wiring();
    let (release, released) = token();
    tx.send(move_cue(
        5,
        10,
        ms(500),
        at_ms(0),
        sync(Some("OnDone")),
        Some(release),
    ))
    .expect("送れる");

    frame(&mut wiring, &mut harness, 100);

    let mut sent = finished(&rx);
    assert_eq!(sent.len(), 1);
    let f = sent.remove(0);
    assert_eq!(
        f.notice,
        MoveCompleteNotice {
            id: "OnDone".into(),
            scope: 5,
            result: MoveResult::Canceled,
            position: None,
            remaining: None,
            elapsed_ms: 0,
        }
    );
    assert!(f.release.is_some());
    assert!(released.try_recv().is_err());
}

/// 行き先を決められない移動は、時間つきでも瞬時でも、窓が無いときと同じ `canceled` と取っ手を送る。
#[test]
fn a_move_whose_destination_cannot_be_resolved_reports_canceled_with_its_handle() {
    for duration in [ms(500), TimeSpan::ZERO] {
        let mut harness = steady_harness();
        let rx = attach_kanade(&mut harness.world);
        let window = harness.char_window(1);
        harness
            .world
            .get_mut::<WindowPos>(window)
            .expect("前提: WindowPos がある")
            .position = None;
        let (tx, mut wiring) = wiring();
        let (release, released) = token();
        tx.send(move_cue(
            1,
            10,
            duration,
            at_ms(100),
            sync(Some("OnDone")),
            Some(release),
        ))
        .expect("送れる");

        let logs = capture_logs(|| frame(&mut wiring, &mut harness, 100));

        let mut sent = finished(&rx);
        assert_eq!(sent.len(), 1, "{duration:?}");
        let f = sent.remove(0);
        assert_eq!(
            f.notice,
            MoveCompleteNotice {
                id: "OnDone".into(),
                scope: 1,
                result: MoveResult::Canceled,
                position: None,
                remaining: None,
                elapsed_ms: 0,
            },
            "{duration:?}"
        );
        assert!(f.release.is_some(), "{duration:?}: 取っ手を渡す");
        assert!(released.try_recv().is_err(), "{duration:?}: 札では解かない");
        assert!(
            warned(&logs, "move_release_dropped").is_empty(),
            "{duration:?}: {logs:?}"
        );
    }
}

/// ID つきの瞬時の移動は、置いた位置・残り 0・経過 0 の `complete` を送る。
#[test]
fn an_instant_move_reports_complete_at_once() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    let (tx, mut wiring) = wiring();
    let (release, released) = token();
    tx.send(move_cue(
        1,
        10,
        TimeSpan::ZERO,
        at_ms(200),
        sync(Some("OnPut")),
        Some(release),
    ))
    .expect("送れる");

    let logs = capture_logs(|| frame(&mut wiring, &mut harness, 200));

    let placed = at(&harness, 1);
    let mut sent = finished(&rx);
    assert_eq!(sent.len(), 1);
    let f = sent.remove(0);
    assert_eq!(
        f.notice,
        MoveCompleteNotice {
            id: "OnPut".into(),
            scope: 1,
            result: MoveResult::Complete,
            position: Some((placed.x, placed.y)),
            remaining: Some((0, 0)),
            elapsed_ms: 0,
        }
    );
    assert!(f.release.is_some(), "同期の瞬時の移動も取っ手を渡す");
    assert!(released.try_recv().is_err());
    assert!(warned(&logs, "move_release_dropped").is_empty(), "{logs:?}");
}

/// ID の無い同期の移動は何も送らない。
#[test]
fn a_sync_move_without_an_id_sends_nothing() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    let (tx, mut wiring) = wiring();
    tx.send(move_cue(1, 10, ms(500), at_ms(0), sync(None), None))
        .expect("送れる");

    frame(&mut wiring, &mut harness, 500);

    assert_eq!(at(&harness, 1).x, 10, "前提: 着いた");
    assert!(notices(&rx).is_empty());
}

/// kanade へ送れなければ、送り手が取っ手を取り戻してフレームの時刻で区切りを 1 回だけ解く。
#[test]
fn a_failed_send_releases_the_barrier_once() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    drop(rx);
    let (tx, mut wiring) = wiring();
    let (release, released) = token();
    tx.send(move_cue(
        1,
        10,
        ms(500),
        at_ms(0),
        sync(Some("OnDone")),
        Some(release),
    ))
    .expect("送れる");
    frame(&mut wiring, &mut harness, 250);

    let logs = capture_logs(|| frame(&mut wiring, &mut harness, 500));

    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), at_ms(500)))
    );
    assert!(released.try_recv().is_err(), "解くのは 1 回");
    let failed = warned(&logs, "move_complete_send_failed");
    assert_eq!(failed.len(), 1, "{logs:?}");
    assert!(warned(&logs, "move_release_dropped").is_empty(), "{logs:?}");
}

/// 席へのイベントを止めている間は知らせを送らず、記録を 1 行残してフレームの時刻で区切りを解く。
#[test]
fn a_withheld_seat_gets_no_notice_but_the_barrier_is_released() {
    let mut harness = steady_harness();
    let rx = attach_kanade(&mut harness.world);
    harness.world.insert_resource(SessionHooks {
        kanade: test_kanade,
        events_withheld: |_, _| true,
        ..NO_BODY
    });
    let (tx, mut wiring) = wiring();
    let (release, released) = token();
    tx.send(move_cue(
        1,
        10,
        ms(500),
        at_ms(0),
        sync(Some("walk")),
        Some(release),
    ))
    .expect("送れる");
    frame(&mut wiring, &mut harness, 250);

    let logs = capture_logs(|| frame(&mut wiring, &mut harness, 500));

    assert!(finished(&rx).is_empty(), "知らせは送らない");
    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), at_ms(500)))
    );
    let withheld: Vec<_> = logs
        .iter()
        .filter(|l| l.contains("event=\"ghost_swap_event_withheld\"") && l.contains("level=INFO"))
        .collect();
    assert_eq!(withheld.len(), 1, "{logs:?}");
    assert!(withheld[0].contains("OnMoveComplete"), "{logs:?}");
    assert!(warned(&logs, "move_release_dropped").is_empty(), "{logs:?}");
}
