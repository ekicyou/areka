//! 停止通知（[`KanadeStopped`]）の発行点の檻。
//!
//! 検証するのは 4 つである:
//!
//! 1. **原因の写し**——`Unloading{cause}` の 5 値がそのまま公開語彙 [`KanadeStopCause`] へ写る。
//!    wildcard 無しの写像ゆえ、内部語彙が増えたときは実装がコンパイルで止まる。
//! 2. **投函**——通知端が生きていれば運行の通知の「停止」（`KanadeNotice::Stopped`）がちょうど
//!    1 件届く。切替の中身（`handoff`）は、止まる直前の運行状態の切替の帳簿から写す。
//! 3. **切断**——受信端が落ちていれば `warn!`（`event="stop_notify_failed"`）を 1 件残して
//!    そのまま返る（panic しない・log-first）。
//! 4. **運行の通知の転送**——運行表の `Action::Notice` はそのままの値で送出端へ 1 件流れる。受け口が
//!    消えていれば `warn!`（`event="notice_send_failed"`）、結線していなければ `debug!` を 1 件残す。
//!
//! いずれも呼出スレッドで同期に走る素の関数の観測であり、アクタースレッドを跨がない。ゆえに
//! スレッドローカルの捕捉窓（`schedule::log_capture`）で足り、全スレッド捕捉の窓口は要らない。

use std::sync::mpsc;

use tracing::Level;

use super::{Drive, drive, execute_actions, execute_batch, notify_stop};
use crate::actor_stop::stop_cause_of;
use crate::change::{
    CancelReason, ChangeHandoff, ChangeOrigin, ChangeRequest, ChangeTarget, KanadeNotice,
};
use crate::msg::{
    KanadeStopCause, KanadeStopped, ShioriFault, ShioriFaultKind, ShioriMsg, ShioriOutcome,
};
use crate::schedule::change::ChangeState;
use crate::schedule::log_capture::{assert_not_logged, capture, logged_once};
use crate::schedule::translate_test_support::config;
use crate::schedule::{Action, Input, Phase, State, TermCause};
use crate::talk::TalkCommand;

/// 停止の通知（切替の相を経ていない停止＝切替の中身は無し）。
fn stopped(cause: KanadeStopCause) -> KanadeNotice {
    KanadeNotice::Stopped(KanadeStopped {
        cause,
        handoff: None,
        closing_script: None,
    })
}

/// 指定 phase の運行状態を組む（`State::initial()` の phase だけを差し替える）。
fn state_in(phase: Phase) -> State {
    let mut state = State::initial();
    state.phase = phase;
    state
}

/// `Unloading{cause}` の 6 値が公開語彙へ写る（原因を問わず）。
/// Fault は種類と理由をそのまま運び、閉じる途中の手伝いの死は無言の閉鎖になる。
#[test]
fn unloading_cause_maps_to_the_public_vocabulary_for_all_six_values() {
    let fault = ShioriFault {
        kind: ShioriFaultKind::ConnectFailed,
        reason: "connect refused".to_string(),
    };
    let pairs = [
        (TermCause::Quit, KanadeStopCause::Quit),
        (TermCause::Forced, KanadeStopCause::Forced),
        (TermCause::CloseSilent, KanadeStopCause::CloseSilent),
        (
            TermCause::DeadlineExceeded,
            KanadeStopCause::DeadlineExceeded,
        ),
        (
            TermCause::Fault(fault.clone()),
            KanadeStopCause::Fault(fault),
        ),
        (
            TermCause::HelperExitedWhileClosing,
            KanadeStopCause::CloseSilent,
        ),
    ];
    for (internal, public) in pairs {
        let state = state_in(Phase::Unloading { cause: internal });
        assert_eq!(
            stop_cause_of(&state),
            Some(public),
            "Unloading の原因は公開語彙へそのまま写る"
        );
    }
}

/// 終了系列でない運行状態からは原因を控えない（`None`）。
#[test]
fn a_state_outside_the_termination_sequence_carries_no_cause() {
    for phase in [
        Phase::Idle,
        Phase::Steady { talk: None },
        Phase::Stopped,
        Phase::ClosePending { then: None },
    ] {
        assert_eq!(
            stop_cause_of(&state_in(phase)),
            None,
            "終了系列の外では原因を控えない"
        );
    }
}

/// 通知端が生きていれば `KanadeNotice::Stopped` がちょうど 1 件届き、警告は出ない。
#[test]
fn notify_stop_delivers_exactly_one_message_and_logs_nothing() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();

    let events = capture(|| notify_stop(Some(&tx), Some(KanadeStopCause::Quit), None, None));

    assert_eq!(
        rx.try_recv(),
        Ok(stopped(KanadeStopCause::Quit)),
        "停止通知はちょうど 1 件・原因つきで届く"
    );
    assert!(
        rx.try_recv().is_err(),
        "停止通知は 1 件だけ（2 件目は送らない）"
    );
    assert_not_logged(&events, "stop_notify_failed");
    assert_not_logged(&events, "stop_cause_unknown");
}

/// 通知端が無い構成（既存の呼び手）では何も送らず何も記録しない。
#[test]
fn notify_stop_without_a_sink_is_a_silent_no_op() {
    let events = capture(|| notify_stop(None, Some(KanadeStopCause::Forced), None, None));
    assert!(
        events.is_empty(),
        "通知端が無い構成では記録も発生しない: {events:#?}"
    );
}

/// 受信端が落ちていれば `warn!` 1 件（`event="stop_notify_failed"`・原因つき）を残して返る。
///
/// panic しないことが要点である——ここで落ちると終了系列そのものが完走しなくなる。
#[test]
fn notify_stop_warns_once_when_the_receiver_is_gone_and_does_not_panic() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();
    drop(rx);

    let events = capture(|| {
        notify_stop(
            Some(&tx),
            Some(KanadeStopCause::DeadlineExceeded),
            None,
            None,
        )
    });

    let warned = logged_once(&events, Level::WARN, "stop_notify_failed");
    assert_eq!(
        warned.fields.get("cause").map(String::as_str),
        Some("DeadlineExceeded"),
        "警告は原因を載せる: {warned:#?}"
    );
}

/// 原因を控えられないまま止まったときは、原因不明の Fault を送り `warn!` を 1 件残す。
#[test]
fn notify_stop_without_a_cause_sends_an_unknown_fault() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();

    let events = capture(|| notify_stop(Some(&tx), None, None, None));

    assert_eq!(
        rx.try_recv(),
        Ok(stopped(KanadeStopCause::Fault(ShioriFault::unknown()))),
        "原因不明は種類 Unknown の Fault として届く"
    );
    logged_once(&events, Level::WARN, "stop_cause_unknown");
}

/// `Action::Notice` を 1 つだけ載せたバッチを実行する（SHIORI・再生へは何も出ない）。
fn run_notice(sink: Option<&mpsc::Sender<KanadeNotice>>, notice: KanadeNotice) -> bool {
    let (shiori_tx, _shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let result = execute_actions(
        vec![Action::Notice(notice)],
        &shiori_tx,
        &sakura_tx,
        &(Box::new(|_, _| {}) as crate::schedule::resources::ResourceSink),
        sink,
        (None, None, None),
    );
    assert!(
        result.last_reply.is_none(),
        "通知は SHIORI 往復を起こさない"
    );
    result.stop
}

/// 運行表の「通知を送る」は、そのままの値で送出端へ 1 件流れ、運行は止まらない。
#[test]
fn notice_action_is_forwarded_to_the_sink_as_is() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();
    let cancelled = KanadeNotice::ChangeCancelled {
        reason: CancelReason::UserBreak,
    };

    let events = capture(|| {
        assert!(
            !run_notice(Some(&tx), cancelled.clone()),
            "通知は停止ではない"
        );
    });

    assert_eq!(rx.try_recv(), Ok(cancelled), "通知はそのままの値で届く");
    assert!(rx.try_recv().is_err(), "通知は 1 件だけ");
    assert_not_logged(&events, "notice_send_failed");
}

/// 受け口が消えていれば `warn!(notice_send_failed)` を 1 件残して続ける（panic しない）。
#[test]
fn notice_send_failure_warns_once_and_continues() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();
    drop(rx);

    let events = capture(|| {
        assert!(!run_notice(Some(&tx), KanadeNotice::Steady));
    });

    logged_once(&events, Level::WARN, "notice_send_failed");
}

/// 送出端を結線していない構成では `debug!` を 1 件残すだけ（黙って捨てない）。
#[test]
fn notice_without_a_sink_is_recorded_at_debug() {
    let events = capture(|| {
        assert!(!run_notice(None, KanadeNotice::Steady));
    });

    logged_once(&events, Level::DEBUG, "notice_no_sink");
    assert_not_logged(&events, "notice_send_failed");
}

/// 起動の記録の指示を、書き手（`boot_record`）と通知の送出端を添えて実行する。
fn run_record_boot(
    boot_record: Option<&crate::msg::BootRecordSink>,
    sink: &mpsc::Sender<KanadeNotice>,
) {
    let (shiori_tx, _shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let result = execute_batch(
        &State::initial(),
        vec![Action::RecordBoot, Action::Notice(KanadeNotice::Steady)],
        &shiori_tx,
        &sakura_tx,
        &(Box::new(|_, _| {}) as crate::schedule::resources::ResourceSink),
        Some(sink),
        (None, None, None),
        &crate::translate::TranslateSeams::passthrough(),
        None,
        boot_record,
        "",
    );
    assert!(!result.stop);
    assert!(result.last_reply.is_none());
}

/// 起動の記録の指示は書き手を 1 回呼ぶだけで、通知の送出端へは何も流さない。
#[test]
fn record_boot_calls_the_writer_once_and_sends_no_notice() {
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = std::sync::Arc::clone(&calls);
    let writer: crate::msg::BootRecordSink = Box::new(move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let (tx, rx) = mpsc::channel::<KanadeNotice>();

    let events = capture(|| run_record_boot(Some(&writer), &tx));

    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(
        rx.try_recv(),
        Ok(KanadeNotice::Steady),
        "後ろの通知だけが届く"
    );
    assert!(rx.try_recv().is_err());
    assert_not_logged(&events, "boot_record_no_sink");
}

/// 書き手が無ければ `warn!(boot_record_no_sink)` を 1 件残し、残りの指示を続ける。
#[test]
fn record_boot_without_a_writer_warns_and_continues() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();

    let events = capture(|| run_record_boot(None, &tx));

    logged_once(&events, Level::WARN, "boot_record_no_sink");
    assert_eq!(rx.try_recv(), Ok(KanadeNotice::Steady), "残りの指示は続く");
}

/// 切替の帳簿を持ったまま終了系列を終えると、停止通知に切替の中身（台本ごと）が載る。
///
/// 控えは `drive` が停止原因を控えるのと同じ時点（step の直前）で取る。Unload の応答で
/// `Stopped` へ移った後の停止の実行点まで、その控えが運ばれることを実際の駆動で確かめる。
#[test]
fn stop_notice_carries_the_change_handoff_taken_from_the_state() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();
    let (shiori_tx, _shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let mut state = state_in(Phase::Unloading {
        cause: TermCause::CloseSilent,
    });
    state.change = Some(ChangeState {
        req: ChangeRequest {
            target: ChangeTarget {
                sakura_name: "B".to_string(),
                name: "ghost B".to_string(),
                dir: "C:/ghost/B".to_string(),
            },
            origin: ChangeOrigin::Manual,
            raise_event: true,
        },
        script: Some(r"\0またね\e".to_string()),
    });

    let (outcome, _) = drive(
        &mut state,
        Input::ShioriReply {
            outcome: ShioriOutcome::Unloaded,
            origin: "Unload",
        },
        &config(),
        &shiori_tx,
        &sakura_tx,
        &(Box::new(|_, _| {}) as crate::schedule::resources::ResourceSink),
        Some(&tx),
    );

    assert!(matches!(outcome, Drive::Stop), "Unload の応答で停止する");
    assert_eq!(
        rx.try_recv(),
        Ok(KanadeNotice::Stopped(KanadeStopped {
            cause: KanadeStopCause::CloseSilent,
            handoff: Some(ChangeHandoff {
                script: Some(r"\0またね\e".to_string()),
            }),
            closing_script: None,
        })),
        "停止通知は原因と切替の中身を運ぶ"
    );
    assert!(rx.try_recv().is_err(), "停止通知は 1 件だけ");
}

#[test]
fn stop_notice_carries_the_closing_script_taken_from_the_state() {
    let (tx, rx) = mpsc::channel::<KanadeNotice>();
    let (shiori_tx, _shiori_rx) = mpsc::channel::<ShioriMsg>();
    let (sakura_tx, _sakura_rx) = mpsc::channel::<TalkCommand>();
    let mut state = state_in(Phase::Unloading {
        cause: TermCause::Quit,
    });
    state.talk_record.closing = Some(r"\0じゃあね\-".to_string());

    let (outcome, _) = drive(
        &mut state,
        Input::ShioriReply {
            outcome: ShioriOutcome::Unloaded,
            origin: "Unload",
        },
        &config(),
        &shiori_tx,
        &sakura_tx,
        &(Box::new(|_, _| {}) as crate::schedule::resources::ResourceSink),
        Some(&tx),
    );

    assert!(matches!(outcome, Drive::Stop));
    assert_eq!(
        rx.try_recv(),
        Ok(KanadeNotice::Stopped(KanadeStopped {
            cause: KanadeStopCause::Quit,
            handoff: None,
            closing_script: Some(r"\0じゃあね\-".to_string()),
        })),
    );
}

#[test]
fn helper_exit_while_closing_carries_no_closing_script() {
    let mut state = state_in(Phase::Unloading {
        cause: TermCause::HelperExitedWhileClosing,
    });
    state.talk_record.closing = Some(r"\0じゃあね\-".to_string());
    let (cause, _, closing) = crate::actor_stop::stop_term(&state);
    assert_eq!(cause, Some(KanadeStopCause::CloseSilent));
    assert_eq!(closing, None);
}

#[test]
fn term_cause_labels_are_distinct_words() {
    let labels = [
        TermCause::Quit.label(),
        TermCause::Forced.label(),
        TermCause::CloseSilent.label(),
        TermCause::DeadlineExceeded.label(),
        TermCause::Fault(ShioriFault::unknown()).label(),
        TermCause::HelperExitedWhileClosing.label(),
    ];
    let mut sorted = labels.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 6);
}
