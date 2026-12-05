//! `OnCloseAll` の握手と、強制終了の通知の列のテスト。

use super::super::log_capture::{capture, logged_once};
use super::super::translate_test_support::{
    config, non_steady_states, only_get, pass_translate, steady_none, strings,
};
use super::super::{Action, Input, Phase, State, TermCause, step};
use crate::msg::{CloseReason, ShioriCall, ShioriOutcome};
use crate::talk::TalkId;
use dola::time::testing::at_ms;
use tracing::Level;

fn run(state: State, input: Input) -> (State, Vec<Action>) {
    step(state, input, &config())
}

fn reply(state: State, outcome: ShioriOutcome) -> (State, Vec<Action>) {
    run(
        state,
        Input::ShioriReply {
            outcome,
            origin: "test",
        },
    )
}

fn begun(reason: CloseReason) -> (State, Vec<Action>) {
    run(steady_none(), Input::CloseRequest { reason })
}

fn notify_ids(actions: &[Action]) -> Vec<(String, Vec<String>)> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::ShioriRequest(ShioriCall::Notify { id, references, .. }) => {
                Some((id.as_str().to_string(), references.clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn user_all_begins_with_on_close_all_get() {
    let (s, actions) = begun(CloseReason::UserAll { scope: 2 });
    assert_eq!(
        only_get(&actions),
        ("OnCloseAll".to_string(), strings(&["user", "2", "2"]))
    );
    assert!(matches!(
        s.phase,
        Phase::ClosePending {
            then: Some(CloseReason::User { scope: 2 })
        }
    ));
}

#[test]
fn one_value_still_begins_with_on_close_get() {
    let (s, actions) = begun(CloseReason::User { scope: 1 });
    assert_eq!(
        only_get(&actions),
        ("OnClose".to_string(), strings(&["user", "1", "1"]))
    );
    assert!(matches!(s.phase, Phase::ClosePending { then: None }));
}

#[test]
fn script_reply_plays_farewell_without_on_close() {
    let (s, _) = begun(CloseReason::UserAll { scope: 1 });
    assert!(matches!(s.phase, Phase::ClosePending { then: Some(_) }));
    let (s, actions) = pass_translate(
        reply(
            s,
            ShioriOutcome::Value("bye".to_string(), areka_talk::SecurityLevel::Local),
        ),
        &config(),
    );
    assert!(matches!(s.phase, Phase::CloseTalkWait { .. }));
    assert!(
        matches!(actions.as_slice(), [Action::StartTalk(_)]),
        "OnClose は送らない"
    );
}

#[test]
fn no_content_sends_on_close_with_same_references_then_closes_silently() {
    let (s, _) = begun(CloseReason::UserAll { scope: 2 });
    let (s, actions) = reply(s, ShioriOutcome::NoContent);
    assert_eq!(
        only_get(&actions),
        ("OnClose".to_string(), strings(&["user", "2", "2"]))
    );
    assert!(matches!(s.phase, Phase::ClosePending { then: None }));

    let (s, actions) = reply(s, ShioriOutcome::NoContent);
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::CloseSilent
        }
    ));
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
}

#[test]
fn overlapping_close_request_is_logged_and_dropped() {
    let (s, _) = begun(CloseReason::UserAll { scope: 1 });
    let mut out = None;
    let ev = capture(|| {
        out = Some(run(
            s,
            Input::CloseRequest {
                reason: CloseReason::User { scope: 1 },
            },
        ));
    });
    let (s, actions) = out.expect("step は必ず結果を返す");
    assert!(actions.is_empty());
    assert!(matches!(s.phase, Phase::ClosePending { then: Some(_) }));
    logged_once(&ev, Level::WARN, "close_all_pending_input_ignored");
}

#[test]
fn tick_while_waiting_for_on_close_all_only_advances_time() {
    let (s, _) = begun(CloseReason::UserAll { scope: 1 });
    let (s, actions) = run(s, Input::Tick { now: at_ms(4_000) });
    assert!(actions.is_empty());
    assert_eq!(s.last_now, Some(at_ms(4_000)));
    assert!(matches!(s.phase, Phase::ClosePending { then: Some(_) }));
}

#[test]
fn force_quit_system_all_notifies_on_close_all_then_on_close() {
    let (s, actions) = run(
        steady_none(),
        Input::ForceQuit {
            reason: CloseReason::SystemAll,
        },
    );
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Forced
        }
    ));
    assert_eq!(
        notify_ids(&actions),
        vec![
            ("OnCloseAll".to_string(), strings(&["system"])),
            ("OnClose".to_string(), strings(&["system"])),
        ]
    );
    assert!(matches!(actions.last(), Some(Action::ShioriUnload)));
}

#[test]
fn force_quit_system_all_after_close_was_sent_adds_no_on_close_all() {
    let sent = [
        Phase::ClosePending { then: None },
        Phase::ClosePending {
            then: Some(CloseReason::System),
        },
        Phase::CloseTalkWait {
            talk_id: TalkId(3),
            deadline: None,
        },
        Phase::ChangeClosePending,
        Phase::ChangeCloseTalkWait {
            talk_id: TalkId(3),
            deadline: None,
        },
    ];
    for phase in sent {
        let state = State {
            phase,
            ..steady_none()
        };
        let (_, actions) = run(
            state,
            Input::ForceQuit {
                reason: CloseReason::SystemAll,
            },
        );
        assert_eq!(
            notify_ids(&actions),
            vec![("OnClose".to_string(), strings(&["system"]))]
        );
    }
}

#[test]
fn force_quit_system_all_during_boot_or_change_notifies_both() {
    let before_close = [
        "Idle",
        "BootInit",
        "BootPrefetch",
        "BootType",
        "BootMain",
        "BootVersion{None}",
        "BootVersion{Some}",
        "ChangePending",
        "ChangeTalkWait",
    ];
    for (name, state) in non_steady_states() {
        if !before_close.contains(&name) {
            continue;
        }
        let (_, actions) = run(
            state,
            Input::ForceQuit {
                reason: CloseReason::SystemAll,
            },
        );
        assert_eq!(notify_ids(&actions).len(), 2, "{name}");
    }
}

#[test]
fn force_quit_one_value_notifies_on_close_only() {
    let (_, actions) = run(
        steady_none(),
        Input::ForceQuit {
            reason: CloseReason::System,
        },
    );
    assert_eq!(
        notify_ids(&actions),
        vec![("OnClose".to_string(), strings(&["system"]))]
    );
}
