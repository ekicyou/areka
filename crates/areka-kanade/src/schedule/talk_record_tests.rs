//! 閉じるきっかけの台本の控えのテスト。

use crate::actor_stop::stop_term;
use crate::msg::{CloseReason, ShioriDownKind, ShioriFailure, ShioriOutcome};
use crate::schedule::translate_test_support::config as cfg;
use crate::schedule::translate_test_support::steady_none;
use crate::schedule::{ActiveTalk, Input, Phase, State, TermCause, step};
use crate::talk::{TalkDone, TalkEndReason, TalkId};

const TALK: TalkId = TalkId(4);
const FAREWELL: &str = r"\0またね\e";
const QUITTING: &str = r"\0じゃあね\-";

fn steady_playing(script: &str) -> State {
    State {
        phase: Phase::Steady {
            talk: Some(ActiveTalk {
                talk_id: TALK,
                origin: "OnSecondChange",
                script: script.to_string(),
            }),
        },
        ..steady_none()
    }
}

fn close_pending() -> State {
    let (s, _) = step(
        steady_none(),
        Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        },
        &cfg(),
    );
    assert!(matches!(s.phase, Phase::ClosePending { then: None }));
    s
}

fn reply(s: State, outcome: ShioriOutcome) -> State {
    step(
        s,
        Input::ShioriReply {
            outcome,
            origin: "OnClose",
        },
        &cfg(),
    )
    .0
}

fn talk_done(s: State, talk_id: TalkId, reason: TalkEndReason) -> State {
    step(
        s,
        Input::TalkDone(TalkDone {
            talk_id,
            reason,
            quit_reserved: matches!(reason, TalkEndReason::Quit),
        }),
        &cfg(),
    )
    .0
}

#[test]
fn handshake_notes_the_script_on_close_returned() {
    let s = reply(
        close_pending(),
        ShioriOutcome::Value(FAREWELL.to_string(), areka_talk::SecurityLevel::Local),
    );
    let Phase::CloseTalkWait { talk_id, .. } = s.phase else {
        panic!("別れの台詞の待ちへ入る");
    };
    assert_eq!(s.talk_record.closing.as_deref(), Some(FAREWELL));

    let s = talk_done(s, talk_id, TalkEndReason::Ended);
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Quit
        }
    ));
    assert_eq!(
        s.talk_record.closing.as_deref(),
        Some(FAREWELL),
        "別れの台詞を終えても控えは変わらない"
    );
}

#[test]
fn quit_mark_notes_the_current_talk() {
    let s = talk_done(steady_playing(QUITTING), TALK, TalkEndReason::Quit);
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Quit
        }
    ));
    assert_eq!(s.talk_record.closing.as_deref(), Some(QUITTING));
}

#[test]
fn a_talk_ending_without_quit_is_not_noted() {
    let s = talk_done(steady_playing(FAREWELL), TALK, TalkEndReason::Ended);
    assert!(matches!(s.phase, Phase::Steady { talk: None }));
    assert_eq!(s.talk_record.closing, None);
}

#[test]
fn close_no_content_notes_nothing() {
    let s = reply(close_pending(), ShioriOutcome::NoContent);
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::CloseSilent
        }
    ));
    assert_eq!(s.talk_record.closing, None);
}

#[test]
fn force_quit_notes_nothing() {
    let (s, _) = step(
        steady_playing(QUITTING),
        Input::ForceQuit {
            reason: CloseReason::System,
        },
        &cfg(),
    );
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Forced
        }
    ));
    assert_eq!(s.talk_record.closing, None);
}

#[test]
fn shiori_failure_notes_nothing() {
    let s = reply(
        close_pending(),
        ShioriOutcome::Failed(ShioriFailure::Timeout("t".to_string())),
    );
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Fault(_)
        }
    ));
    assert_eq!(s.talk_record.closing, None);
}

fn close_talk_waiting() -> State {
    let s = reply(
        close_pending(),
        ShioriOutcome::Value(FAREWELL.to_string(), areka_talk::SecurityLevel::Local),
    );
    assert!(matches!(s.phase, Phase::CloseTalkWait { .. }));
    assert_eq!(s.talk_record.closing.as_deref(), Some(FAREWELL));
    s
}

#[test]
fn force_quit_after_the_farewell_stops_without_the_script() {
    let (s, _) = step(
        close_talk_waiting(),
        Input::ForceQuit {
            reason: CloseReason::System,
        },
        &cfg(),
    );
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Forced
        }
    ));
    assert_eq!(stop_term(&s).2, None);
}

#[test]
fn shiori_down_after_the_farewell_stops_without_the_script() {
    let (s, _) = step(
        close_talk_waiting(),
        Input::ShioriDown {
            kind: ShioriDownKind::HelperExited,
            reason: "test".into(),
        },
        &cfg(),
    );
    assert!(matches!(
        s.phase,
        Phase::Unloading {
            cause: TermCause::Fault(_)
        }
    ));
    assert_eq!(stop_term(&s).2, None);
}
