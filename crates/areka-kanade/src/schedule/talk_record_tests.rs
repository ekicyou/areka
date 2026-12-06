//! 閉じるきっかけの台本の控えのテスト。

use crate::actor_stop::stop_term;
use crate::msg::{CloseReason, ShioriDownKind, ShioriFailure, ShioriOutcome};
use crate::schedule::translate_test_support::config as cfg;
use crate::schedule::translate_test_support::{pass_translate, steady_none};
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

const GREETING: &str = r"\0おはよう\e";

fn boot_talk_ended(actions: &[crate::schedule::Action]) -> Vec<Option<String>> {
    actions
        .iter()
        .filter_map(|a| match a {
            crate::schedule::Action::Notice(crate::change::KanadeNotice::BootTalkEnded {
                script,
            }) => Some(script.clone()),
            _ => None,
        })
        .collect()
}

/// 起動の台詞の見張りのテストの運び手（知らせた起動の台本を順に溜める）。
struct Run {
    state: State,
    ended: Vec<Option<String>>,
}

impl Run {
    fn input(mut self, input: Input) -> Self {
        let out = pass_translate(step(self.state, input, &cfg()), &cfg());
        self.ended.extend(boot_talk_ended(&out.1));
        self.state = out.0;
        self
    }

    fn reply(self, outcome: ShioriOutcome) -> Self {
        self.input(Input::ShioriReply {
            outcome,
            origin: "test",
        })
    }

    fn done(self, talk_id: TalkId, reason: TalkEndReason) -> Self {
        self.input(Input::TalkDone(TalkDone {
            talk_id,
            reason,
            quit_reserved: matches!(reason, TalkEndReason::Quit),
        }))
    }

    fn tick(self) -> Self {
        self.input(Input::Tick {
            now: dola::time::testing::at_ms(1_000),
        })
    }

    fn talk_id(&self) -> TalkId {
        crate::schedule::current_talk_id(&self.state.phase).expect("再生中のトークがあるはず")
    }
}

fn value(script: &str) -> ShioriOutcome {
    ShioriOutcome::Value(script.to_string(), areka_talk::SecurityLevel::Local)
}

/// 起動の根の応答まで進める（`pending_close` があれば起動の最初に終了要求を挟む）。
fn boot_to_root(pending_close: bool) -> Run {
    let mut run = Run {
        state: State::initial(),
        ended: Vec::new(),
    }
    .input(Input::Boot);
    if pending_close {
        run = run.input(Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        });
    }
    let run = run
        .reply(ShioriOutcome::Notified)
        .reply(ShioriOutcome::NoContent);
    assert!(matches!(run.state.phase, Phase::BootType));
    run
}

/// 起動の台詞（`script`）を流したまま定常へ入る。
fn boot_playing(script: &str) -> Run {
    let run = boot_to_root(false)
        .reply(value(script))
        .reply(ShioriOutcome::Notified);
    assert!(matches!(run.state.phase, Phase::Steady { talk: Some(_) }));
    assert!(run.ended.is_empty(), "起動の台詞の再生中は送らない");
    run
}

#[test]
fn no_content_boot_reports_once_right_after_steady() {
    let run = boot_to_root(false)
        .reply(ShioriOutcome::NoContent)
        .reply(ShioriOutcome::NoContent);
    assert!(matches!(run.state.phase, Phase::BootVersion { talk: None }));
    assert!(run.ended.is_empty(), "起動の段では送らない");

    let run = run.reply(ShioriOutcome::Notified);
    assert!(matches!(run.state.phase, Phase::Steady { talk: None }));
    assert_eq!(run.ended, vec![None]);

    let run = run.tick().tick();
    assert_eq!(run.ended, vec![None], "2 度目は送らない");
}

#[test]
fn boot_talk_ending_during_boot_reports_once_on_steady() {
    let run = boot_to_root(false).reply(value(GREETING));
    let talk = run.talk_id();
    let run = run.done(talk, TalkEndReason::Ended);
    assert!(matches!(run.state.phase, Phase::BootVersion { talk: None }));
    assert!(run.ended.is_empty(), "起動の段では送らない");

    let run = run.reply(ShioriOutcome::Notified).tick();
    assert_eq!(run.ended, vec![Some(GREETING.to_string())]);
}

#[test]
fn boot_talk_ending_in_steady_reports_once() {
    let run = boot_playing(GREETING);
    let talk = run.talk_id();
    let run = run.tick().done(talk, TalkEndReason::Ended).tick();
    assert_eq!(run.ended, vec![Some(GREETING.to_string())]);
}

#[test]
fn interrupted_boot_talk_reports_once() {
    let run = boot_playing(GREETING);
    let talk = run.talk_id();
    let run = run
        .input(Input::UserBreak {
            scope: 0,
            talk_id: Some(talk),
        })
        .done(talk, TalkEndReason::Interrupted)
        .tick();
    assert!(matches!(run.state.phase, Phase::Steady { .. }));
    assert_eq!(run.ended, vec![Some(GREETING.to_string())]);
}

#[test]
fn replaced_boot_talk_reports_once() {
    let run = boot_playing(GREETING);
    let boot_talk = run.talk_id();
    let run = run.input(Input::ShioriReply {
        outcome: value(r"\0やあ\e"),
        origin: "OnMouseClick",
    });
    assert_ne!(run.talk_id(), boot_talk, "別のトークに置き換わったはず");
    assert_eq!(run.ended, vec![Some(GREETING.to_string())]);

    let next = run.talk_id();
    let run = run
        .done(boot_talk, TalkEndReason::Ended)
        .done(next, TalkEndReason::Ended)
        .tick();
    assert_eq!(run.ended.len(), 1, "置き換えた後は送らない");
}

#[test]
fn close_requested_during_boot_reports_nothing() {
    let run = boot_to_root(true)
        .reply(ShioriOutcome::NoContent)
        .reply(ShioriOutcome::NoContent)
        .reply(ShioriOutcome::Notified);
    assert!(matches!(run.state.phase, Phase::Steady { talk: None }));
    assert!(run.state.pending_close.is_some());

    let run = run.tick();
    assert!(matches!(run.state.phase, Phase::ClosePending { .. }));
    let run = run.reply(ShioriOutcome::NoContent).tick();
    assert!(run.ended.is_empty());
    assert!(run.state.talk_record.boot.is_none());
}

#[test]
fn close_requested_during_the_boot_talk_reports_nothing() {
    let run = boot_playing(GREETING);
    let talk = run.talk_id();
    let run = run
        .input(Input::CloseRequest {
            reason: CloseReason::User { scope: 0 },
        })
        .done(talk, TalkEndReason::Ended);
    assert!(matches!(run.state.phase, Phase::ClosePending { .. }));
    let run = run.reply(ShioriOutcome::NoContent).tick();
    assert!(run.ended.is_empty());
}

#[test]
fn change_during_the_boot_talk_reports_nothing_even_if_cancelled() {
    let run = boot_playing(GREETING);
    let talk = run.talk_id();
    let run = run
        .input(Input::ChangeGhost(
            crate::schedule::translate_test_support::change_request(),
        ))
        .done(talk, TalkEndReason::Ended);
    assert!(crate::schedule::change::is_change_phase(&run.state.phase));
    assert!(run.state.talk_record.boot.is_none());

    let run = run.reply(value(r"\0じゃあね\e"));
    let farewell = run.talk_id();
    let run = run
        .input(Input::UserBreak {
            scope: 0,
            talk_id: Some(farewell),
        })
        .done(farewell, TalkEndReason::Interrupted)
        .tick();
    assert!(
        matches!(run.state.phase, Phase::Steady { talk: None }),
        "切替は中止されて定常へ戻ったはず"
    );
    assert!(run.ended.is_empty());
}

#[test]
fn quit_mark_in_the_boot_talk_reports_nothing() {
    let run = boot_playing(QUITTING);
    let talk = run.talk_id();
    let run = run.done(talk, TalkEndReason::Quit);
    assert!(matches!(
        run.state.phase,
        Phase::Unloading {
            cause: TermCause::Quit
        }
    ));
    assert!(run.ended.is_empty());
}

#[test]
fn the_report_adds_no_shiori_request() {
    let run = boot_to_root(false).reply(value(GREETING));
    let talk = run.talk_id();
    let run = run.done(talk, TalkEndReason::Ended);
    let (_, actions) = step(
        run.state,
        Input::ShioriReply {
            outcome: ShioriOutcome::Notified,
            origin: "test",
        },
        &cfg(),
    );
    assert_eq!(boot_talk_ended(&actions).len(), 1);
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, crate::schedule::Action::ShioriRequest(_))),
        "知らせは UI へだけ出て SHIORI へは何も送らない"
    );
}
