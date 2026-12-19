//! 他のゴーストから届いたイベントの受けの判断と、その返事の扱いの運行表のテスト。

use super::OTHER_GHOST_ORIGIN;
use crate::change::ShioriMethod;
use crate::msg::{CloseReason, EventId, ShioriCall, ShioriOutcome};
use crate::other_ghost::OtherGhostId;
use crate::schedule::log_capture::{CapturedEvent, assert_not_logged, capture, logged_once};
use crate::schedule::translate_test_support::{
    active, change_request, config as cfg, non_steady_states, pass_translate, steady, strings,
};
use crate::schedule::{Action, Input, Phase, State, phase_label, step};
use crate::talk::{TalkId, TalkSender};
use areka_talk::SecurityLevel;
use std::sync::Arc;
use tracing::Level;

fn id(from: Option<&str>) -> OtherGhostId {
    OtherGhostId {
        name: "OnHello".to_string(),
        from: from.map(Arc::from),
        level: SecurityLevel::Local,
    }
}

fn event(from: Option<&str>, references: &[&str], method: ShioriMethod) -> Input {
    Input::OtherGhostEvent {
        id: id(from),
        references: strings(references),
        method,
    }
}

fn run(s: State, input: Input) -> (State, Vec<Action>, Vec<CapturedEvent>) {
    let mut out = None;
    let ev = capture(|| out = Some(step(s, input, &cfg())));
    let (s, actions) = out.expect("step は必ず結果を返す");
    (s, actions, ev)
}

fn playing() -> State {
    steady(active(4, "OnMouseClick"))
}

fn sent(actions: &[Action]) -> &ShioriCall {
    match actions {
        [Action::ShioriRequest(call)] => call,
        _ => panic!("要求がちょうど 1 件のはず（{} 件）", actions.len()),
    }
}

fn reply(s: State, outcome: ShioriOutcome) -> (State, Vec<Action>) {
    pass_translate(
        step(
            s,
            Input::ShioriReply {
                outcome,
                origin: OTHER_GHOST_ORIGIN,
            },
            &cfg(),
        ),
        &cfg(),
    )
}

fn value(script: &str) -> ShioriOutcome {
    ShioriOutcome::Value(script.to_string(), SecurityLevel::Local)
}

#[test]
fn steady_sends_get_or_notify_with_the_event_id_and_references() {
    for state in [steady(None), playing()] {
        let (_, actions, ev) = run(state, event(Some("A"), &["x", ""], ShioriMethod::Get));
        match sent(&actions) {
            ShioriCall::Get {
                id: got,
                references,
                ..
            } => {
                assert_eq!(*got, EventId::OtherGhost(id(Some("A"))));
                assert_eq!(*references, strings(&["x", ""]));
            }
            _ => panic!("GET のはず"),
        }
        assert_not_logged(&ev, "other_ghost_event_not_accepted");
    }
    let (_, actions, _) = run(playing(), event(None, &[], ShioriMethod::Notify));
    assert!(matches!(sent(&actions), ShioriCall::Notify { .. }));
}

#[test]
fn references_with_line_breaks_are_sent_for_the_shell_to_clean() {
    let (_, actions, _) = run(playing(), event(Some("A"), &["a\r\nb"], ShioriMethod::Get));
    assert!(
        matches!(sent(&actions), ShioriCall::Get { references, .. } if references == &strings(&["a\r\nb"]))
    );
}

#[test]
fn not_steady_or_pending_close_or_change_is_refused_with_one_info() {
    let mut cases = non_steady_states();
    cases.push((
        "close_pending",
        State {
            pending_close: Some(CloseReason::System),
            ..playing()
        },
    ));
    cases.push((
        "change_pending",
        State {
            pending_change: Some(change_request()),
            ..playing()
        },
    ));
    for (label, s) in cases {
        let phase = phase_label(&s.phase);
        let (s, actions, ev) = run(s, event(Some("A"), &[], ShioriMethod::Get));
        logged_once(&ev, Level::INFO, "other_ghost_event_not_accepted");
        assert!(actions.is_empty(), "{label}");
        assert_eq!(phase_label(&s.phase), phase, "{label}: 相は変えない");
    }
}

#[test]
fn blank_control_or_line_breaking_names_are_refused_with_one_warning() {
    for name in [
        "",
        "  \t",
        "\u{1}\u{7}",
        "On\rHello",
        "On\nHello",
        "On\0Hello",
    ] {
        let input = Input::OtherGhostEvent {
            id: OtherGhostId {
                name: name.to_string(),
                ..id(Some("A"))
            },
            references: Vec::new(),
            method: ShioriMethod::Get,
        };
        let (s, actions, ev) = run(playing(), input);
        logged_once(&ev, Level::WARN, "other_ghost_event_invalid");
        assert!(actions.is_empty(), "{name:?}");
        assert!(
            matches!(s.phase, Phase::Steady { .. }),
            "{name:?}: 定常のまま"
        );
    }
}

#[test]
fn talk_number_change_does_not_discard_the_reply() {
    let (s, actions, _) = run(playing(), event(Some("A"), &[], ShioriMethod::Get));
    assert_eq!(actions.len(), 1);
    let (s, _) = step(
        s,
        Input::TalkDone(crate::talk::TalkDone {
            talk_id: TalkId(4),
            reason: crate::talk::TalkEndReason::Ended,
            quit_reserved: false,
        }),
        &cfg(),
    );
    let (_, actions) = reply(s, value("\\0返し\\e"));
    assert!(matches!(actions.as_slice(), [Action::StartTalk(_)]));
}

#[test]
fn reply_during_playback_replaces_the_current_talk_and_marks_the_sender() {
    let (s, _, _) = run(playing(), event(Some("A"), &[], ShioriMethod::Get));
    let (s, actions) = reply(s, value("\\0返し\\e"));
    match actions.as_slice() {
        [Action::StartTalk(t)] => {
            assert_eq!(t.talk_id, TalkId(10));
            assert_eq!(t.meta.sender, TalkSender::Ghost("A".to_string()));
        }
        _ => panic!("再生の開始がちょうど 1 件のはず"),
    }
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(10)));
}

#[test]
fn reply_without_a_sender_keeps_the_runner_as_sender() {
    let (s, _, _) = run(steady(None), event(None, &[], ShioriMethod::Get));
    let (_, actions) = reply(s, value("\\0返し\\e"));
    match actions.as_slice() {
        [Action::StartTalk(t)] => assert_eq!(t.meta.sender, TalkSender::Runner),
        _ => panic!("再生の開始がちょうど 1 件のはず"),
    }
}

#[test]
fn empty_script_reply_starts_nothing() {
    let (s, _, _) = run(playing(), event(Some("A"), &[], ShioriMethod::Get));
    let mut out = None;
    let ev = capture(|| out = Some(reply(s, value(""))));
    let (s, actions) = out.unwrap();
    assert!(actions.is_empty());
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(4)));
    logged_once(&ev, Level::DEBUG, "other_ghost_empty_reply");
}

#[test]
fn no_content_starts_nothing() {
    let (s, _, _) = run(playing(), event(Some("A"), &[], ShioriMethod::Get));
    let (s, actions) = reply(s, ShioriOutcome::NoContent);
    assert!(actions.is_empty());
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(4)));
}

#[test]
fn notify_reply_starts_nothing() {
    let (s, _, _) = run(playing(), event(Some("A"), &[], ShioriMethod::Notify));
    let (s, actions) = reply(s, ShioriOutcome::Notified);
    assert!(actions.is_empty());
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(4)));
}

const FAILURE_EVENTS: [&str; 2] = ["OnRaiseOtherFailure", "OnNotifyOtherFailure"];

fn failure_reply(s: State, origin: &'static str, script: &str) -> (State, Vec<Action>) {
    step(
        s,
        Input::ShioriReply {
            outcome: value(script),
            origin,
        },
        &cfg(),
    )
}

#[test]
fn failure_events_are_allowed_and_never_replace_the_current_talk() {
    for name in FAILURE_EVENTS {
        assert!(crate::schedule::events::is_allowed_event_id(name), "{name}");
        assert!(
            crate::schedule::events::allowed_static(name).is_some(),
            "{name}"
        );
        assert!(
            !crate::schedule::events::value_replaces_active_talk(name),
            "{name}"
        );
    }
}

#[test]
fn failure_reply_during_playback_is_queued_and_starts_after_the_talk_ends() {
    for origin in FAILURE_EVENTS {
        let (s, actions) = failure_reply(playing(), origin, r"\0失敗\e");
        assert!(actions.is_empty(), "{origin}: 今のトークを切らない");
        assert_eq!(s.waits.entries().count(), 1, "{origin}");
        assert_eq!(crate::schedule::current_talk_id(&s.phase), Some(TalkId(4)));

        let done = Input::TalkDone(crate::talk::TalkDone {
            talk_id: TalkId(4),
            reason: crate::talk::TalkEndReason::Ended,
            quit_reserved: false,
        });
        let (s, actions) = pass_translate(step(s, done, &cfg()), &cfg());
        assert!(s.waits.is_empty(), "{origin}");
        let started = actions
            .iter()
            .find_map(|a| match a {
                Action::StartTalk(start) => Some(start),
                _ => None,
            })
            .expect("終わった後に始まる");
        assert_eq!(started.script, r"\0失敗\e", "{origin}");
        assert_eq!(started.kind, crate::talk::StartKind::WhenIdle, "{origin}");
    }
}

#[test]
fn failure_reply_while_idle_starts_only_when_idle() {
    for origin in FAILURE_EVENTS {
        let (s, actions) = pass_translate(failure_reply(steady(None), origin, r"\0失敗\e"), &cfg());
        assert!(s.waits.is_empty(), "{origin}");
        let kind = actions.iter().find_map(|a| match a {
            Action::StartTalk(start) => Some(start.kind),
            _ => None,
        });
        assert_eq!(kind, Some(crate::talk::StartKind::WhenIdle), "{origin}");
    }
}

fn failure_source(origin: &'static str) -> crate::schedule::events::SourceEvent {
    crate::schedule::events::SourceEvent {
        id: EventId::Static(origin),
        references: strings(&["204", "B", "OnX", "r0"]),
    }
}

fn translated_source(actions: &[Action]) -> &crate::schedule::translate::ScriptSource {
    match actions {
        [Action::Translate(request)] => &request.source,
        _ => panic!("翻訳の依頼がちょうど 1 件のはず（{} 件）", actions.len()),
    }
}

#[test]
fn failure_reply_queued_during_playback_keeps_the_original_event_and_references() {
    for origin in FAILURE_EVENTS {
        let mut s = playing();
        s.reply_source = Some(failure_source(origin));
        let (s, _) = failure_reply(s, origin, r"\0失敗\e");
        let expected = crate::schedule::translate::ScriptSource::Event(failure_source(origin));
        let queued = s.waits.entries().next().expect("列に入る");
        assert_eq!(queued.source, expected, "{origin}");

        let done = Input::TalkDone(crate::talk::TalkDone {
            talk_id: TalkId(4),
            reason: crate::talk::TalkEndReason::Ended,
            quit_reserved: false,
        });
        let (_, actions) = step(s, done, &cfg());
        assert_eq!(translated_source(&actions), &expected, "{origin}");
    }
}

#[test]
fn failure_reply_while_idle_translates_with_the_original_event_and_references() {
    for origin in FAILURE_EVENTS {
        let mut s = steady(None);
        s.reply_source = Some(failure_source(origin));
        let (_, actions) = failure_reply(s, origin, r"\0失敗\e");
        assert_eq!(
            translated_source(&actions),
            &crate::schedule::translate::ScriptSource::Event(failure_source(origin)),
            "{origin}"
        );
    }
}
