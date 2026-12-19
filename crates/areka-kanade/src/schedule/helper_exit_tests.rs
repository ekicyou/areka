use tracing::Level;

use crate::msg::{
    CloseReason, ShioriDownKind, ShioriFailure, ShioriFault, ShioriFaultKind, ShioriOutcome,
};
use crate::schedule::log_capture::{assert_not_logged, logged_once, step_capturing};
use crate::schedule::translate_test_support::{config, steady_none};
use crate::schedule::{Action, Input, Phase, State, TermCause, step};

fn close_pending() -> State {
    let (s, _) = step(
        steady_none(),
        Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        },
        &config(),
    );
    assert!(matches!(s.phase, Phase::ClosePending { then: None }));
    s
}

fn helper_down() -> Input {
    Input::ShioriDown {
        kind: ShioriDownKind::HelperExited,
        reason: "helper exited".into(),
    }
}

fn timeout() -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::Failed(ShioriFailure::Timeout("30s".into())),
        origin: "test",
    }
}

#[test]
fn helper_exit_while_closing_unloads_as_close() {
    let (s, actions, events) = step_capturing(close_pending(), helper_down(), &config());
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::HelperExitedWhileClosing
        }
    ));
    assert!(s.helper_gone);
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    let ev = logged_once(&events, Level::INFO, "close_helper_exited");
    assert_eq!(
        ev.fields.get("phase").map(String::as_str),
        Some("ClosePending")
    );
    assert_eq!(
        ev.fields.get("treated_as_close").map(String::as_str),
        Some("true")
    );
}

#[test]
fn failure_while_closing_after_helper_gone_unloads_as_close() {
    let mut s = close_pending();
    s.helper_gone = true;
    let (s, actions, events) = step_capturing(s, timeout(), &config());
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::HelperExitedWhileClosing
        }
    ));
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    logged_once(&events, Level::INFO, "close_helper_exited");
}

#[test]
fn timeout_while_closing_with_live_helper_is_a_fault() {
    let (s, actions, events) = step_capturing(close_pending(), timeout(), &config());
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Fault(_)
        }
    ));
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
    assert_not_logged(&events, "close_helper_exited");
}

#[test]
fn helper_exit_outside_closing_is_a_fault() {
    let (s, actions) = step(steady_none(), helper_down(), &config());
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Fault(_)
        }
    ));
    assert!(matches!(actions.as_slice(), [Action::ShioriUnload]));
}

#[test]
fn helper_exit_after_the_end_is_decided_keeps_it() {
    let decided = [
        Phase::Unloading {
            cause: TermCause::Quit,
        },
        Phase::Unloading {
            cause: TermCause::Fault(ShioriFault {
                kind: ShioriFaultKind::Timeout,
                reason: "first".into(),
            }),
        },
        Phase::Stopped,
    ];
    for phase in decided {
        let kept = phase_cause(&phase);
        let s = State {
            phase,
            ..State::initial()
        };
        let (s, actions, events) = step_capturing(s, helper_down(), &config());
        assert_eq!(phase_cause(&s.phase), kept);
        assert!(actions.is_empty());
        logged_once(&events, Level::INFO, "fault_after_decided");
    }
}

fn phase_cause(phase: &Phase) -> Option<&'static str> {
    match phase {
        Phase::Unloading { cause } => Some(cause.label()),
        Phase::Stopped => Some("stopped"),
        _ => None,
    }
}
