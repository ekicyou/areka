//! 台本が名前を書いたイベントを送るかの判断と、その返事の運行表のテスト。
//!
//! `step` を直に駆動し、送る（GET／NOTIFY・名前と安全度と Reference は伝言のまま）・
//! 置き換え済みと定常以外と検査違反は行動なしで記録 1 件・空の返事は何もしない・台本の返事は
//! 新しいトークで外からの出どころが上がらない、を固定する。

use super::SCRIPT_RAISE_ORIGIN;
use crate::change::ShioriMethod;
use crate::msg::{CloseReason, EventId, ScriptRaise, ShioriCall, ShioriOutcome};
use crate::schedule::log_capture::{CapturedEvent, assert_not_logged, capture, logged_once};
use crate::schedule::translate_test_support::{
    active, change_request, config as cfg, non_steady_states, pass_translate, steady, strings,
};
use crate::schedule::{Action, Input, Phase, State, phase_label, step};
use crate::talk::{ScriptOrigin, TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;
use tracing::Level;

fn raise(id: &str, references: &[&str], method: ShioriMethod, talk: u64) -> Input {
    Input::ScriptRaise(ScriptRaise {
        id: id.to_string(),
        references: strings(references),
        method,
        talk_id: TalkId(talk),
        level: SecurityLevel::Local,
    })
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

fn sent(actions: &[Action]) -> (&ShioriCall, EventId, Vec<String>) {
    match actions {
        [Action::ShioriRequest(call)] => match call {
            ShioriCall::Get { id, references, .. } | ShioriCall::Notify { id, references, .. } => {
                (call, id.clone(), references.clone())
            }
        },
        _ => panic!("要求がちょうど 1 件のはず（{} 件）", actions.len()),
    }
}

fn warn_count(ev: &[CapturedEvent]) -> usize {
    ev.iter().filter(|e| e.level == Level::WARN).count()
}

#[test]
fn no_current_talk_sends_one_get_verbatim() {
    let refs = ["a", "", "c"];
    let (s, actions, ev) = run(steady(None), raise("MyEvent", &refs, ShioriMethod::Get, 99));
    let (call, id, references) = sent(&actions);
    assert!(matches!(call, ShioriCall::Get { .. }));
    assert_eq!(
        id,
        EventId::ScriptRaise("MyEvent".to_string(), SecurityLevel::Local)
    );
    assert_eq!(references, strings(&refs), "欠番を詰めない");
    assert!(matches!(s.phase, Phase::Steady { talk: None }));
    logged_once(&ev, Level::DEBUG, "script_raise_sent");
}

#[test]
fn same_talk_number_sends_and_notify_stays_notify() {
    let (_, actions, _) = run(playing(), raise("OnX", &["1"], ShioriMethod::Get, 4));
    assert!(matches!(sent(&actions).0, ShioriCall::Get { .. }));
    let (_, actions, _) = run(playing(), raise("OnX", &["1"], ShioriMethod::Notify, 4));
    assert!(matches!(sent(&actions).0, ShioriCall::Notify { .. }));
}

#[test]
fn external_level_is_carried_into_the_event_id() {
    let input = Input::ScriptRaise(ScriptRaise {
        id: "OnX".to_string(),
        references: Vec::new(),
        method: ShioriMethod::Get,
        talk_id: TalkId(4),
        level: SecurityLevel::External,
    });
    let (_, actions, _) = run(playing(), input);
    assert_eq!(
        sent(&actions).1,
        EventId::ScriptRaise("OnX".to_string(), SecurityLevel::External)
    );
}

#[test]
fn replaced_talk_number_sends_nothing_with_one_info() {
    let (s, actions, ev) = run(playing(), raise("OnX", &[], ShioriMethod::Get, 3));
    assert!(actions.is_empty());
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(4)));
    logged_once(&ev, Level::INFO, "script_raise_replaced");
    assert_not_logged(&ev, "script_raise_sent");
}

#[test]
fn raise_ahead_of_its_talk_done_is_still_sent() {
    let (s, actions, _) = run(playing(), raise("OnX", &[], ShioriMethod::Get, 4));
    assert_eq!(sent(&actions).1.as_str(), "OnX");
    let done = TalkDone {
        talk_id: TalkId(4),
        reason: TalkEndReason::Ended,
        quit_reserved: false,
    };
    let (s, _) = step(s, Input::TalkDone(done), &cfg());
    assert!(matches!(s.phase, Phase::Steady { talk: None }));
}

#[test]
fn non_steady_phases_and_pending_close_or_change_send_nothing_with_one_warn() {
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
        let (s, actions, ev) = run(s, raise("OnX", &[], ShioriMethod::Notify, 4));
        logged_once(&ev, Level::WARN, "script_raise_not_steady");
        assert_eq!(warn_count(&ev), 1, "{label}");
        assert!(actions.is_empty(), "{label}");
        assert_eq!(phase_label(&s.phase), phase, "{label}: 相は変えない");
    }
}

#[test]
fn invalid_name_or_reference_sends_nothing_with_one_warn() {
    for (id, refs) in [
        ("", &["a"][..]),
        (" \t", &["a"][..]),
        ("On\rX", &[][..]),
        ("OnX", &["a\n"][..]),
        ("OnX", &["", "a\0"][..]),
    ] {
        let (_, actions, ev) = run(playing(), raise(id, refs, ShioriMethod::Get, 4));
        logged_once(&ev, Level::WARN, "script_raise_invalid");
        assert_eq!(warn_count(&ev), 1, "{id:?}");
        assert!(actions.is_empty(), "{id:?}");
    }
}

fn reply(s: State, outcome: ShioriOutcome, origin: &'static str) -> (State, Vec<Action>) {
    pass_translate(
        step(s, Input::ShioriReply { outcome, origin }, &cfg()),
        &cfg(),
    )
}

fn value(script: &str, level: SecurityLevel) -> ShioriOutcome {
    ShioriOutcome::Value(script.to_string(), level)
}

#[test]
fn empty_200_keeps_the_current_talk() {
    let mut out = None;
    let ev = capture(|| {
        out = Some(reply(
            playing(),
            value("", SecurityLevel::Local),
            SCRIPT_RAISE_ORIGIN,
        ))
    });
    let (s, actions) = out.unwrap();
    assert!(actions.is_empty());
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(4)));
    assert_eq!(s.next_talk_id, 10);
    logged_once(&ev, Level::DEBUG, "script_raise_empty_reply");
}

#[test]
fn no_content_does_nothing() {
    let (s, actions) = reply(playing(), ShioriOutcome::NoContent, SCRIPT_RAISE_ORIGIN);
    assert!(actions.is_empty());
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(4)));
}

#[test]
fn script_reply_replaces_the_talk_with_a_new_number() {
    for script in ["\\0返し\\e", "  "] {
        let (s, actions) = reply(
            playing(),
            value(script, SecurityLevel::Local),
            SCRIPT_RAISE_ORIGIN,
        );
        match actions.as_slice() {
            [Action::StartTalk(t)] => assert_eq!(t.talk_id, TalkId(10), "{script:?}"),
            _ => panic!("再生の開始がちょうど 1 件のはず: {script:?}"),
        }
        assert!(
            matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(10)),
            "{script:?}"
        );
    }
}

#[test]
fn script_reply_to_a_raise_starts_a_talk_with_the_raise_origin_never_raised() {
    for level in [SecurityLevel::Local, SecurityLevel::External] {
        let input = Input::ScriptRaise(ScriptRaise {
            id: "OnX".to_string(),
            references: Vec::new(),
            method: ShioriMethod::Get,
            talk_id: TalkId(4),
            level,
        });
        let (s, _, _) = run(playing(), input);
        let (_, actions) = reply(
            s,
            value("\\0返し\\e", SecurityLevel::Local),
            SCRIPT_RAISE_ORIGIN,
        );
        match actions.as_slice() {
            [Action::StartTalk(t)] => {
                assert_eq!(t.origin, ScriptOrigin::RAISE.lowered_by(level));
                assert_ne!(t.origin, ScriptOrigin::GHOST.lowered_by(level));
            }
            _ => panic!("再生の開始がちょうど 1 件のはず"),
        }
    }
}

#[test]
fn empty_200_under_another_label_is_handled_as_before() {
    let (s, actions, ev) = {
        let mut out = None;
        let ev = capture(|| {
            out = Some(reply(
                playing(),
                value("", SecurityLevel::Local),
                "PropertyEvent",
            ))
        });
        let (s, a) = out.unwrap();
        (s, a, ev)
    };
    assert_not_logged(&ev, "script_raise_empty_reply");
    match actions.as_slice() {
        [Action::StartTalk(t)] => assert_eq!(t.talk_id, TalkId(10)),
        _ => panic!("再生の開始がちょうど 1 件のはず"),
    }
    assert!(matches!(s.phase, Phase::Steady { talk: Some(ref t) } if t.talk_id == TalkId(10)));
    assert_eq!(s.next_talk_id, 11);
}
