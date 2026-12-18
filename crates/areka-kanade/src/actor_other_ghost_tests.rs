//! 他のゴーストから届いたイベントの殻の結果（[`crate::actor_other_ghost`]）と、状態を読む NOTIFY への振り分けの檻。
//!
//! 本物の殻を本物の shiori アクターにつなぎ、その裏に偽の SHIORI（[`ShioriBackend`] の偽物）を置く。
//! 偽の SHIORI は状態を読む NOTIFY の口を上書きし、400・500 を返せる。

use super::raise_reply_tests::{LIMIT, Rig, boot_to_steady, close, drain};
use super::*;
use crate::actor_other_ghost::outcome_of;
use crate::actor_sstp::{FirstReply, Folded};
use crate::change::ShioriMethod;
use crate::other_ghost::{OtherGhostEvent, OtherGhostId, OtherGhostOutcome};
use crate::schedule::log_capture::{capture, logged_once};
use crate::schedule::translate_test_support::config;
use crate::shiori::real::{ShioriBackend, spawn_shiori_actor};
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use areka_shiori_client::{
    ExitKind, HelperStatus, RequestError, RequestHeaders, ShioriError, ShutdownError,
};
use areka_talk::SecurityLevel;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use tracing::Level;

/// 他のゴーストが送るイベントの名前（許可の表に無い）。
const EVENT: &str = "OnHelloFromNeighbor";
/// 送り手のゴーストの本体側名。
const FROM: &str = "隣のさくら";
/// 偽の SHIORI が返す台本。
const SCRIPT: &str = r"\h\s[0]こんにちは\e";

/// 偽の SHIORI が `EVENT` へ返す答え。
#[derive(Clone, Copy)]
enum Answer {
    Script,
    NoContent,
    Empty,
    Status(u16),
    /// 状態の番号の無いエラー応答。
    Unreadable,
    Timeout,
}

fn status_error(status: u16) -> RequestError {
    RequestError::Shiori(ShioriError::Status {
        status,
        error_level: None,
        error_description: None,
    })
}

/// 偽の SHIORI が受けた呼び出しの要約と、渡ったヘッダ（Sender・SenderType・SecurityLevel）。
type Seen = Arc<Mutex<Vec<(String, String, String)>>>;

/// `EVENT` へ `answer` を返し、ほかは良性の既定（GET→204・NOTIFY→完了）で答える偽の SHIORI。
///
/// 呼び出しの要約は `GET id`・`NOTIFY id`（今の口）・`NOTIFY-STATUS id`（状態を読む口）。
struct FakeShiori {
    answer: Answer,
    calls: Sender<String>,
    seen: Seen,
}

impl FakeShiori {
    fn record(&self, label: &str, id: &str, headers: &RequestHeaders<'_>) {
        let _ = self.calls.send(format!("{label} {id}"));
        if id == EVENT {
            self.seen.lock().unwrap().push((
                headers.sender.to_string(),
                headers.sender_type.to_string(),
                headers.security_level.to_string(),
            ));
        }
    }
}

impl ShioriBackend for FakeShiori {
    fn get(
        &mut self,
        _: &str,
        _: &[String],
        _: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        panic!("ヘッダの無い get は呼ばれない")
    }
    fn notify(&mut self, _: &str, _: &[String], _: Option<&str>) -> Result<(), RequestError> {
        panic!("ヘッダの無い notify は呼ばれない")
    }
    fn get_with_headers(
        &mut self,
        id: &str,
        _: &[String],
        _: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<Option<areka_shiori_client::ValueReply>, RequestError> {
        self.record("GET", id, headers);
        if id != EVENT {
            return Ok(None);
        }
        let value = match self.answer {
            Answer::Script => SCRIPT.to_string(),
            Answer::Empty => String::new(),
            Answer::NoContent => return Ok(None),
            Answer::Status(status) => return Err(status_error(status)),
            Answer::Unreadable => return Err(RequestError::Shiori(ShioriError::Parse)),
            Answer::Timeout => return Err(RequestError::Timeout),
        };
        Ok(Some(areka_shiori_client::ValueReply {
            value,
            security_level: None,
        }))
    }
    fn notify_with_headers(
        &mut self,
        id: &str,
        _: &[String],
        _: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        self.record("NOTIFY", id, headers);
        Ok(())
    }
    fn notify_reading_status_with_headers(
        &mut self,
        id: &str,
        _: &[String],
        _: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        self.record("NOTIFY-STATUS", id, headers);
        match self.answer {
            Answer::Status(status) => Err(status_error(status)),
            Answer::Unreadable => Err(RequestError::Shiori(ShioriError::Parse)),
            Answer::Timeout => Err(RequestError::Timeout),
            Answer::Script | Answer::NoContent | Answer::Empty => Ok(()),
        }
    }
    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }
    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

/// 偽の SHIORI を裏に置いた本物の shiori アクターを立て、その送信端・呼び出しの要約・ヘッダの記録を返す。
fn spawn_fake_shiori(answer: Answer) -> (Sender<ShioriMsg>, Receiver<String>, Seen) {
    let (calls_tx, calls) = mpsc::channel::<String>();
    let seen = Seen::default();
    let backend_seen = seen.clone();
    let (on_down, _) = mpsc::channel::<KanadeMsg>();
    let (shiori, _handle, _probe) = spawn_shiori_actor(
        move || {
            Ok(Box::new(FakeShiori {
                answer,
                calls: calls_tx,
                seen: backend_seen,
            }) as Box<dyn ShioriBackend>)
        },
        on_down,
    );
    (shiori, calls, seen)
}

/// 本物の殻を立てる。
fn spawn(answer: Answer) -> (Rig, Seen) {
    let (shiori, calls, seen) = spawn_fake_shiori(answer);
    let (talk_tx, talks) = mpsc::channel::<TalkCommand>();
    let (notice_tx, notices) = mpsc::channel::<KanadeNotice>();
    let (kanade, handle) = spawn_kanade_with_stop_sink(
        config(),
        shiori,
        talk_tx,
        Box::new(|_, _| {}),
        Some(notice_tx),
    );
    let rig = Rig {
        kanade,
        handle,
        calls,
        talks,
        notices,
    };
    (rig, seen)
}

/// 返信端つきでイベントを送り、結果を受け取る。
fn send(
    rig: &Rig,
    method: ShioriMethod,
    from: Option<&str>,
    level: SecurityLevel,
) -> OtherGhostOutcome {
    send_named(rig, EVENT, method, from, level)
}

fn send_named(
    rig: &Rig,
    name: &str,
    method: ShioriMethod,
    from: Option<&str>,
    level: SecurityLevel,
) -> OtherGhostOutcome {
    let (reply, rx) = areka_actor::reply_channel::<OtherGhostOutcome>();
    rig.kanade
        .send(KanadeMsg::OtherGhostEvent(OtherGhostEvent {
            id: name.to_string(),
            references: Arc::from(vec![Arc::<str>::from("r0")]),
            method,
            from: from.map(Arc::from),
            level,
            reply: Some(reply),
        }))
        .expect("kanade に届く");
    rx.recv_timeout(LIMIT).expect("結果がちょうど 1 回届く")
}

fn started_scripts(rig: &Rig) -> Vec<String> {
    rig.talks
        .try_iter()
        .filter_map(|command| match command {
            TalkCommand::Start(start) => Some(start.script),
            _ => None,
        })
        .collect()
}

/// 終わらせる。SHIORI の失敗で kanade が先に自分で止まっていてもよい。
fn finish(rig: Rig) {
    let _ = rig.kanade.send(KanadeMsg::Close);
    rig.handle.join().expect("kanade が止まる");
}

/// 定常で GET を送ったときの結果と、偽の SHIORI が受けた呼び出し。
fn get_outcome(answer: Answer) -> (OtherGhostOutcome, Vec<String>, Vec<String>) {
    let (rig, _) = spawn(answer);
    boot_to_steady(&rig);
    while rig.talks.try_recv().is_ok() {}
    let outcome = send(&rig, ShioriMethod::Get, Some(FROM), SecurityLevel::Local);
    let calls = drain(&rig.calls);
    let talks = started_scripts(&rig);
    finish(rig);
    (outcome, calls, talks)
}

fn notify_outcome(answer: Answer) -> (OtherGhostOutcome, Vec<String>) {
    let (rig, _) = spawn(answer);
    boot_to_steady(&rig);
    let outcome = send(&rig, ShioriMethod::Notify, Some(FROM), SecurityLevel::Local);
    let calls = drain(&rig.calls);
    finish(rig);
    (outcome, calls)
}

#[test]
fn get_with_a_script_is_delivered_and_the_talk_starts() {
    let (outcome, calls, talks) = get_outcome(Answer::Script);
    assert_eq!(outcome, OtherGhostOutcome::Delivered);
    assert_eq!(
        calls.first().map(String::as_str),
        Some("GET OnHelloFromNeighbor")
    );
    assert_eq!(talks.len(), 1, "返事の台本の再生が 1 つ始まる");
}

#[test]
fn get_without_a_script_is_declined_with_204() {
    for answer in [Answer::NoContent, Answer::Empty] {
        let (outcome, calls, talks) = get_outcome(answer);
        assert_eq!(outcome, OtherGhostOutcome::Declined { status: 204 });
        assert_eq!(calls, vec!["GET OnHelloFromNeighbor".to_string()]);
        assert!(talks.is_empty());
    }
}

#[test]
fn get_error_responses_are_declined_with_their_status() {
    for status in [400, 500] {
        let (outcome, _, talks) = get_outcome(Answer::Status(status));
        assert_eq!(outcome, OtherGhostOutcome::Declined { status });
        assert!(talks.is_empty());
    }
}

#[test]
fn error_responses_without_a_status_are_declined_with_204() {
    let (outcome, _, _) = get_outcome(Answer::Unreadable);
    assert_eq!(outcome, OtherGhostOutcome::Declined { status: 204 });
    let (outcome, _) = notify_outcome(Answer::Unreadable);
    assert_eq!(outcome, OtherGhostOutcome::Declined { status: 204 });
}

#[test]
fn a_fold_without_a_status_leaves_one_warning() {
    let first = FirstReply::NoReply {
        folded: Some(Folded { status: None }),
    };
    let mut outcome = None;
    let events = capture(|| outcome = Some(outcome_of(ShioriMethod::Get, Some(&first))));
    assert_eq!(outcome, Some(OtherGhostOutcome::Declined { status: 204 }));
    logged_once(&events, Level::WARN, "other_ghost_reply_unreadable");
}

#[test]
fn get_shiori_failure_is_failed() {
    let (outcome, _, _) = get_outcome(Answer::Timeout);
    assert_eq!(outcome, OtherGhostOutcome::Failed);
}

#[test]
fn notify_goes_to_the_status_reading_entrance_and_maps_its_status() {
    let (outcome, calls) = notify_outcome(Answer::NoContent);
    assert_eq!(outcome, OtherGhostOutcome::Delivered);
    assert_eq!(calls, vec!["NOTIFY-STATUS OnHelloFromNeighbor".to_string()]);
    for status in [400, 500] {
        let (outcome, _) = notify_outcome(Answer::Status(status));
        assert_eq!(outcome, OtherGhostOutcome::Declined { status });
    }
    let (outcome, _) = notify_outcome(Answer::Timeout);
    assert_eq!(outcome, OtherGhostOutcome::Failed);
}

#[test]
fn before_steady_the_event_is_not_accepted_and_nothing_is_sent() {
    let (rig, _) = spawn(Answer::Script);
    for method in [ShioriMethod::Get, ShioriMethod::Notify] {
        assert_eq!(
            send(&rig, method, Some(FROM), SecurityLevel::Local),
            OtherGhostOutcome::NotAccepted
        );
    }
    assert!(drain(&rig.calls).is_empty());
    close(rig);
}

#[test]
fn a_bad_name_is_not_accepted_and_the_receiver_keeps_running() {
    let (rig, _) = spawn(Answer::Script);
    boot_to_steady(&rig);
    for name in [" ", "\u{1}", "On\r\nX"] {
        assert_eq!(
            send_named(
                &rig,
                name,
                ShioriMethod::Get,
                Some(FROM),
                SecurityLevel::Local
            ),
            OtherGhostOutcome::NotAccepted,
            "{name:?}"
        );
    }
    assert!(drain(&rig.calls).is_empty(), "偽の SHIORI へは何も届かない");
    assert_eq!(
        send(&rig, ShioriMethod::Get, Some(FROM), SecurityLevel::Local),
        OtherGhostOutcome::Delivered,
        "受け手は止まらず次のイベントを受ける"
    );
    assert!(rig.notices.try_recv().is_err(), "停止の通知は出ていない");
    close(rig);
}

#[test]
fn sender_is_the_sending_ghost_with_internal_raise() {
    let (rig, seen) = spawn(Answer::NoContent);
    boot_to_steady(&rig);
    send(&rig, ShioriMethod::Get, Some(FROM), SecurityLevel::Local);
    send(
        &rig,
        ShioriMethod::Notify,
        Some(FROM),
        SecurityLevel::External,
    );
    close(rig);
    let seen = seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        vec![
            (
                FROM.to_string(),
                "internal,raise".to_string(),
                "local".to_string()
            ),
            (
                FROM.to_string(),
                "internal,raise".to_string(),
                "external".to_string()
            ),
        ]
    );
}

#[test]
fn shiori_request_log_sender_is_the_same_as_the_wire_sender() {
    let (shiori, _calls, seen) = spawn_fake_shiori(Answer::NoContent);
    let call = ShioriCall::Get {
        id: EventId::OtherGhost(OtherGhostId {
            name: EVENT.to_string(),
            from: Some(Arc::from(FROM)),
            level: SecurityLevel::Local,
        }),
        references: Vec::new(),
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
    };
    let ((), events) = log_capture_kit::capture(|| {
        round_trip_raw(&shiori, call);
    });
    let logged = events
        .iter()
        .find(|e| e.field_str("event") == Some("shiori_request"))
        .expect("shiori_request が残る");
    assert_eq!(
        logged.field_str("sender"),
        Some(FROM),
        "文字列の値として記録する"
    );
    assert_eq!(seen.lock().unwrap()[0].0, FROM);
    let _ = shiori.send(ShioriMsg::Close);
}

#[test]
fn other_notifies_keep_the_present_entrance_and_complete() {
    let (shiori, calls, _) = spawn_fake_shiori(Answer::Status(400));
    let status = || ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE);
    let notifies = [
        EventId::Static("OnSecondChange"),
        EventId::ScriptRaise("OnSelfNotify".to_string(), SecurityLevel::Local),
    ];
    for id in notifies {
        let outcome = round_trip_request(
            &shiori,
            ShioriCall::Notify {
                id,
                references: Vec::new(),
                status: status(),
            },
        );
        assert!(matches!(outcome, ShioriOutcome::Notified));
    }
    assert_eq!(
        drain_blocking(&calls, 2),
        vec![
            "NOTIFY OnSecondChange".to_string(),
            "NOTIFY OnSelfNotify".to_string()
        ]
    );
    let _ = shiori.send(ShioriMsg::Close);
}

/// 往復が済んだ後の呼び出しの要約を `n` 件読む（往復の返事より前に要約は送られている）。
fn drain_blocking(calls: &Receiver<String>, n: usize) -> Vec<String> {
    (0..n)
        .map(|_| calls.recv_timeout(LIMIT).expect("要約が届く"))
        .collect()
}
