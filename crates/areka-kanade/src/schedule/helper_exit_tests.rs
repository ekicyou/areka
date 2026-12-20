use tracing::Level;

use crate::msg::{
    CloseReason, KanadeStopCause, ShioriDownKind, ShioriFailure, ShioriFault, ShioriFaultKind,
    ShioriOutcome,
};
use crate::schedule::log_capture::CapturedEvent;
use crate::schedule::log_capture::{assert_not_logged, logged_once, step_capturing};
use crate::schedule::translate_test_support::{active, config, steady_none};
use crate::schedule::{Action, Input, Phase, State, TermCause, step};
use crate::talk::TalkId;
use dola::time::testing::at_ms;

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

fn closing_states() -> Vec<(&'static str, State)> {
    let reason = Some(CloseReason::System);
    let talk_id = TalkId(9);
    let deadline = Some(at_ms(9_000));
    let with = |phase: Phase, pending_close: Option<CloseReason>| State {
        phase,
        pending_close,
        next_talk_id: 10,
        ..State::initial()
    };
    vec![
        (
            "Steady{Some}+pending_close",
            with(
                Phase::Steady {
                    talk: active(1, "OnBoot"),
                },
                reason,
            ),
        ),
        ("BootMain+pending_close", with(Phase::BootMain, reason)),
        (
            "ChangePending+pending_close",
            with(Phase::ChangePending, reason),
        ),
        (
            "Steady{Some}+pending_close(切替から合流)",
            with(
                Phase::Steady {
                    talk: active(2, "OnGhostChanging"),
                },
                reason,
            ),
        ),
        (
            "ClosePending{None}",
            with(Phase::ClosePending { then: None }, None),
        ),
        (
            "ClosePending{Some}",
            with(
                Phase::ClosePending {
                    then: Some(CloseReason::System),
                },
                None,
            ),
        ),
        (
            "CloseTalkWait",
            with(Phase::CloseTalkWait { talk_id, deadline }, None),
        ),
    ]
}

fn assert_closed_by_helper_exit(s: &State, actions: &[Action], events: &[CapturedEvent]) {
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::HelperExitedWhileClosing
        }
    ));
    assert!(matches!(actions, [Action::ShioriUnload]));
    logged_once(events, Level::INFO, "close_helper_exited");
}

#[test]
fn helper_exit_in_every_closing_phase_unloads_as_close() {
    for (label, s) in closing_states() {
        let (s, actions, events) = step_capturing(s, helper_down(), &config());
        assert!(s.helper_gone, "{label}");
        assert_closed_by_helper_exit(&s, &actions, &events);
    }
}

#[test]
fn transport_failures_while_closing_with_the_flag_unload_as_close() {
    for make in [
        || ShioriFailure::Ipc("pipe broken".into()),
        || ShioriFailure::Timeout("30s".into()),
    ] {
        for (label, mut s) in closing_states()
            .into_iter()
            .filter(|(_, s)| !matches!(s.phase, Phase::CloseTalkWait { .. }))
        {
            s.helper_gone = true;
            let input = Input::ShioriReply {
                outcome: ShioriOutcome::Failed(make()),
                origin: "test",
            };
            let (s, actions, events) = step_capturing(s, input, &config());
            assert!(
                matches!(
                    s.phase,
                    Phase::Unloading {
                        cause: TermCause::HelperExitedWhileClosing
                    }
                ),
                "{label}"
            );
            assert!(
                matches!(actions.as_slice(), [Action::ShioriUnload]),
                "{label}"
            );
            logged_once(&events, Level::INFO, "close_helper_exited");
        }
    }
}

#[test]
fn helper_exit_without_a_closing_reservation_is_a_fault() {
    let talk_id = TalkId(9);
    let deadline = Some(at_ms(9_000));
    let states = [
        ("Steady{None}", steady_none()),
        (
            "BootInit",
            State {
                phase: Phase::BootInit,
                ..State::initial()
            },
        ),
        (
            "ChangePending",
            State {
                phase: Phase::ChangePending,
                ..State::initial()
            },
        ),
        (
            "ChangeClosePending",
            State {
                phase: Phase::ChangeClosePending,
                ..State::initial()
            },
        ),
        (
            "ChangeCloseTalkWait",
            State {
                phase: Phase::ChangeCloseTalkWait { talk_id, deadline },
                ..State::initial()
            },
        ),
    ];
    for (label, s) in states {
        let (s, actions, events) = step_capturing(s, helper_down(), &config());
        assert!(
            matches!(
                s.phase,
                Phase::Unloading {
                    cause: TermCause::Fault(_)
                }
            ),
            "{label}"
        );
        assert!(
            matches!(actions.as_slice(), [Action::ShioriUnload]),
            "{label}"
        );
        assert_not_logged(&events, "close_helper_exited");
    }
}

#[test]
fn helper_exit_after_the_end_is_decided_keeps_it() {
    let fault = || {
        TermCause::Fault(ShioriFault {
            kind: ShioriFaultKind::Timeout,
            reason: "first".into(),
        })
    };
    let decided = [
        Phase::Unloading {
            cause: TermCause::Quit,
        },
        Phase::Unloading {
            cause: TermCause::CloseSilent,
        },
        Phase::Unloading {
            cause: TermCause::DeadlineExceeded,
        },
        Phase::Unloading {
            cause: TermCause::Forced,
        },
        Phase::Unloading { cause: fault() },
        Phase::Unloading {
            cause: TermCause::HelperExitedWhileClosing,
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
        let ev = logged_once(&events, Level::INFO, "fault_after_decided");
        assert_eq!(ev.fields.get("kept").map(String::as_str), kept);
        assert_not_logged(&events, "close_helper_exited");
    }
}

#[test]
fn helper_exit_close_stops_silently_without_script() {
    let (s, _, _) = step_capturing(close_pending(), helper_down(), &config());
    let mut s = s;
    s.talk_record.closing = Some(r"\0じゃあね\-".to_string());
    let (cause, _, closing) = crate::actor_stop::stop_term(&s);
    assert_eq!(cause, Some(KanadeStopCause::CloseSilent));
    assert_eq!(closing, None);
    let (s, actions) = step(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Unloaded,
            origin: "Unload",
        },
        &config(),
    );
    assert!(matches!(s.phase, Phase::Stopped));
    assert!(
        actions.iter().all(|a| matches!(a, Action::StopSelf)),
        "stop only"
    );
}

#[test]
fn helper_exit_close_stays_silent_when_the_unload_fails() {
    let (s, _, _) = step_capturing(close_pending(), helper_down(), &config());
    let (cause, _, closing) = crate::actor_stop::stop_term(&s);
    assert_eq!(cause, Some(KanadeStopCause::CloseSilent));
    assert_eq!(closing, None);
    let (s, actions) = step(
        s,
        Input::ShioriReply {
            outcome: ShioriOutcome::Failed(ShioriFailure::Timeout("30s".into())),
            origin: "Unload",
        },
        &config(),
    );
    assert!(matches!(s.phase, Phase::Stopped));
    assert!(
        actions.iter().all(|a| matches!(a, Action::StopSelf)),
        "stop only"
    );
}

fn phase_cause(phase: &Phase) -> Option<&'static str> {
    match phase {
        Phase::Unloading { cause } => Some(cause.label()),
        Phase::Stopped => Some("stopped"),
        _ => None,
    }
}
