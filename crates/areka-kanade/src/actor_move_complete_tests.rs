//! 移動の終わりの知らせの殻の檻: 送り終わってから区切りを解く・送らなかったとき・失敗したときも解く。
//!
//! 本物の殻を偽の shiori のスレッドにつなぐ。区切りを解く指示は受け手の受信端で受け、待ちはすべて受け取りで
//! 揃える（期限はハングを失敗に変える上限）。

use super::raise_reply_tests::{LIMIT, Rig, boot_to_steady, close, drain, spawn_with};
use super::*;
use crate::actor_move_complete::{finish, input_of};
use crate::actor_sstp::FirstReply;
use crate::msg::{MoveCompleteNotice, MoveFinished, MoveResult};
use crate::schedule::log_capture::{assert_not_logged, capture, logged_once};
use crate::talk::{FlowId, ParallelId, ReleaseHandle, ReleaseLine, TalkId};
use dola::TimePoint;
use std::sync::mpsc::{self, Receiver};
use tracing::Level;

type Released = Receiver<(FlowId, TimePoint)>;

fn handle(talk: u64) -> (ReleaseHandle, Released) {
    handle_of(FlowId::Main(TalkId(talk)))
}

fn handle_of(flow: FlowId) -> (ReleaseHandle, Released) {
    let (tx, rx) = mpsc::channel();
    let line = ReleaseLine::new(move |flow, at| tx.send((flow, at)).is_ok());
    (ReleaseHandle::new(flow, line), rx)
}

fn finished(id: &str, talk: Option<u64>, release: Option<ReleaseHandle>) -> MoveFinished {
    MoveFinished {
        flow: talk.map(|t| FlowId::Main(TalkId(t))),
        notice: MoveCompleteNotice {
            id: id.to_string(),
            scope: 0,
            result: MoveResult::Complete,
            position: Some((10, 20)),
            remaining: Some((0, 0)),
            elapsed_ms: 500,
        },
        release,
    }
}

fn rig() -> Rig {
    spawn_with(Box::new(|_| None))
}

/// 同期の移動の知らせは NOTIFY で送り、往復が済んでから取っ手で区切りを解く。
#[test]
fn a_sync_move_is_notified_and_then_released() {
    let rig = rig();
    boot_to_steady(&rig);
    let (release, released) = handle(7);
    let before = dola::now();

    rig.kanade
        .send(KanadeMsg::MoveFinished(finished(
            "OnDone",
            None,
            Some(release),
        )))
        .expect("kanade に届く");

    let (talk, at) = released.recv_timeout(LIMIT).expect("区切りを解く");
    assert_eq!(talk, FlowId::Main(TalkId(7)));
    assert!(at >= before, "解いた時刻は受けた後の今の時刻");
    assert_eq!(
        drain(&rig.calls),
        vec!["NOTIFY OnDone".to_string()],
        "解く前に往復が済んでいる"
    );
    close(rig);
}

/// 非同期の移動の知らせはふだんのイベントと同じ GET で、`On` で始まらない ID は `OnMoveComplete` で送る。
#[test]
fn an_async_move_is_a_get_without_a_release() {
    let rig = rig();
    boot_to_steady(&rig);

    rig.kanade
        .send(KanadeMsg::MoveFinished(finished("walk", None, None)))
        .expect("kanade に届く");

    assert_eq!(
        rig.calls.recv_timeout(LIMIT).expect("往復がある"),
        "GET OnMoveComplete"
    );
    close(rig);
}

/// 古いトークの同期の移動は送らないが、区切りを解く指示は出す（古い番号は再生の側が捨てる）。
#[test]
fn an_old_talk_is_not_notified_but_still_released() {
    let rig = rig();
    boot_to_steady(&rig);
    let (release, released) = handle(3);

    rig.kanade
        .send(KanadeMsg::MoveFinished(finished(
            "OnDone",
            Some(3),
            Some(release),
        )))
        .expect("kanade に届く");

    assert_eq!(
        released.recv_timeout(LIMIT).expect("区切りを解く").0,
        FlowId::Main(TalkId(3))
    );
    assert!(drain(&rig.calls).is_empty(), "知らせは送らない");
    close(rig);
}

/// SHIORI の失敗でも区切りを解く（失敗のふだんの扱い＝終了の系列はそのまま）。
#[test]
fn a_shiori_failure_still_releases() {
    let rig = spawn_with(Box::new(|id| {
        (id == "OnDone").then(|| ShioriOutcome::Failed(ShioriFailure::Ipc("helper gone".into())))
    }));
    boot_to_steady(&rig);
    let (release, released) = handle(7);

    rig.kanade
        .send(KanadeMsg::MoveFinished(finished(
            "OnDone",
            None,
            Some(release),
        )))
        .expect("kanade に届く");

    assert_eq!(
        released.recv_timeout(LIMIT).expect("区切りを解く").0,
        FlowId::Main(TalkId(7))
    );
    drop(rig.kanade);
    rig.handle.join().expect("kanade が止まる");
}

/// 失敗した往復は `move_complete_failed` を 1 行残して解く。
#[test]
fn finish_records_a_failure_and_releases() {
    let (release, released) = handle(7);
    let (_, done) = input_of(finished("OnDone", None, Some(release)));

    let events = capture(|| finish(done, Some(&FirstReply::Failed)));

    let warn = logged_once(&events, Level::WARN, "move_complete_failed");
    assert_eq!(warn.fields.get("name").map(String::as_str), Some("OnDone"));
    assert_eq!(
        released.try_recv().expect("解く").0,
        FlowId::Main(TalkId(7))
    );
}

/// 往復が無かった（送らなかった）ときも解き、失敗は記録しない。
#[test]
fn finish_without_a_round_trip_still_releases() {
    let talk = TalkId(7);
    for flow in [
        FlowId::Main(talk),
        FlowId::Parallel(ParallelId::Script(talk)),
        FlowId::Parallel(ParallelId::Section { talk, index: 1 }),
    ] {
        let (release, released) = handle_of(flow);
        let mut moved = finished("OnDone", None, Some(release));
        moved.flow = Some(flow);
        let (_, done) = input_of(moved);

        let events = capture(|| finish(done, None));

        assert_not_logged(&events, "move_complete_failed");
        assert_eq!(released.try_recv().expect("解く").0, flow);
    }
}

/// 受け箱が止まっていて解く指示を入れられなければ、記録を 1 行残す。
#[test]
fn finish_records_a_release_line_that_is_gone() {
    let (release, released) = handle(7);
    drop(released);
    let (_, done) = input_of(finished("OnDone", None, Some(release)));

    let events = capture(|| finish(done, None));

    logged_once(&events, Level::WARN, "move_release_send_failed");
}
