//! 再生の開始に付く喋った中身（元のイベント・台本・種類）と、今のトークの控え。
//!
//! どの確かめも最上位の [`step`] を通し、台本を作る所ごとに出た再生の開始の `spoken` を見る。

use std::sync::Arc;

use dola::time::testing::at_ms;

use super::super::events::SourceEvent;
use super::super::other_ghost::OTHER_GHOST_ORIGIN;
use super::super::sstp::SstpAsk;
use super::super::translate::Translated;
use super::super::{Action, Input, Phase, State, step};
use crate::change::ShioriMethod;
use crate::msg::{EventId, ShioriOutcome};
use crate::other_ghost::OtherGhostId;
use crate::schedule::translate_test_support::{
    active, boot_until_greeting_deferred, config, only_get, pass_translate, steady, steady_none,
    strings,
};
use crate::talk::{StartTalk, TalkDone, TalkEndReason, TalkId};
use areka_talk::SecurityLevel;

const SCRIPT: &str = r"\0台本\e";
const TRANSLATED: &str = r"\0訳した台本\e";

fn value(script: &str, origin: &'static str) -> Input {
    Input::ShioriReply {
        outcome: ShioriOutcome::Value(script.to_string(), SecurityLevel::Local),
        origin,
    }
}

fn starts(actions: &[Action]) -> Vec<&StartTalk> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::StartTalk(start) => Some(start),
            _ => None,
        })
        .collect()
}

fn only_start(actions: &[Action]) -> &StartTalk {
    match starts(actions).as_slice() {
        [start] => start,
        other => panic!("再生の開始がちょうど 1 件のはず（{} 件）", other.len()),
    }
}

fn translate_to(state: State, script: &str) -> (State, Vec<Action>) {
    step(
        state,
        Input::TranslateDone(Ok(Translated::local(script))),
        &config(),
    )
}

/// 封の中身を確かめる: 台本は開始の台本と同じ字面、元のイベントは `heard`（ID と Reference の列）。
fn assert_sealed(start: &StartTalk, heard: Option<(&str, &str)>, owned: bool) {
    let spoken = start.meta.spoken.as_ref().expect("喋った中身が付く");
    assert_eq!(&*spoken.script, start.script.as_str());
    assert_eq!(
        spoken
            .heard
            .as_ref()
            .map(|h| (h.id.as_ref(), h.references.as_ref())),
        heard
    );
    assert_eq!(spoken.kinds.sstp_send_owned, owned);
    assert!(!spoken.was_broken());
}

fn assert_recorded_on_active(state: &State, start: &StartTalk) {
    let active = match &state.phase {
        Phase::Steady { talk: Some(active) } | Phase::BootVersion { talk: Some(active) } => active,
        _ => panic!("今のトークがあるはず"),
    };
    assert_eq!(active.talk_id, start.talk_id);
    let (recorded, sealed) = (active.spoken.as_ref(), start.meta.spoken.as_ref());
    assert!(
        recorded.zip(sealed).is_some_and(|(a, b)| Arc::ptr_eq(a, b)),
        "今のトークの控えは封と同じ中身"
    );
}

#[test]
fn translated_reply_is_sealed_with_the_translated_script_and_the_heard_event() {
    let (state, actions) = step(steady_none(), Input::Tick { now: at_ms(2_000) }, &config());
    let (id, references) = only_get(&actions);
    let (state, actions) = step(state, value(SCRIPT, "OnSecondChange"), &config());
    assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
    let (state, actions) = translate_to(state, TRANSLATED);
    let start = only_start(&actions);
    assert_eq!(start.script, TRANSLATED);
    assert_sealed(start, Some((&id, &references.join("\u{1}"))), false);
    assert_recorded_on_active(&state, start);
}

#[test]
fn untranslated_reply_is_sealed_in_the_same_step() {
    let mut state = steady_none();
    state.reply_source = Some(SourceEvent {
        id: EventId::Static("OnTranslate"),
        references: strings(&["a", "b"]),
    });
    let (state, actions) = step(state, value(SCRIPT, "OnTranslate"), &config());
    let start = only_start(&actions);
    assert_sealed(start, Some(("OnTranslate", "a\u{1}b")), false);
    assert_recorded_on_active(&state, start);
}

#[test]
fn queued_reply_is_sealed_with_the_queued_heard_event() {
    let mut state = steady(active(4, "OnMouseClick"));
    state.reply_source = Some(SourceEvent {
        id: EventId::Static("OnRaiseOtherFailure"),
        references: strings(&["204", "B", "OnX", "r0"]),
    });
    let (state, actions) = step(state, value(SCRIPT, "OnRaiseOtherFailure"), &config());
    assert!(actions.is_empty());
    let done = Input::TalkDone(TalkDone {
        talk_id: TalkId(4),
        reason: TalkEndReason::Ended,
        quit_reserved: false,
    });
    let (state, actions) = pass_translate(step(state, done, &config()), &config());
    let start = only_start(&actions);
    assert_eq!(start.script, SCRIPT);
    assert_sealed(
        start,
        Some(("OnRaiseOtherFailure", "204\u{1}B\u{1}OnX\u{1}r0")),
        false,
    );
    assert_recorded_on_active(&state, start);
}

#[test]
fn mcp_sakurascript_is_sealed_as_owned_without_a_heard_event() {
    let (state, _) = step(
        steady_none(),
        Input::SstpSend {
            script: SCRIPT.to_string(),
            ask: SstpAsk::mcp_send(None),
        },
        &config(),
    );
    let (state, actions) = translate_to(state, SCRIPT);
    let start = only_start(&actions);
    assert_sealed(start, None, true);
    let spoken = start.meta.spoken.as_ref().unwrap();
    assert_eq!(spoken.kinds_wire(false), "sstp-send,owned");
    assert_recorded_on_active(&state, start);
}

#[test]
fn mcp_raise_event_reply_is_not_owned() {
    let (state, _) = step(
        steady_none(),
        Input::SstpNotify {
            event: "OnTest".to_string(),
            references: strings(&["x"]),
            ask: SstpAsk::mcp_notify(None),
        },
        &config(),
    );
    let (_, actions) = pass_translate(
        step(
            state,
            value(SCRIPT, super::super::sstp::NOTIFY_ORIGIN),
            &config(),
        ),
        &config(),
    );
    let start = only_start(&actions);
    assert_sealed(start, Some(("OnTest", "x")), false);
}

#[test]
fn boot_greeting_is_sealed_with_the_boot_event() {
    let state = boot_until_greeting_deferred(&config());
    let (state, actions) = translate_to(state, r"\h挨拶\e");
    let start = only_start(&actions);
    let heard = start
        .meta
        .spoken
        .as_ref()
        .and_then(|s| s.heard.clone())
        .expect("起動の台詞にも元のイベントが付く");
    assert!(heard.id.starts_with("On"), "{}", heard.id);
    assert_sealed(start, Some((&heard.id, &heard.references)), false);
    assert_recorded_on_active(&state, start);
}

fn other_ghost_event() -> Input {
    Input::OtherGhostEvent {
        id: OtherGhostId {
            name: "OnHello".to_string(),
            from: Some(Arc::from("B")),
            level: SecurityLevel::Local,
        },
        references: strings(&["r0", "r1"]),
        method: ShioriMethod::Get,
    }
}

fn other_ghost_reply(outcome: ShioriOutcome) -> (State, Vec<Action>) {
    let (state, _) = step(steady_none(), other_ghost_event(), &config());
    pass_translate(
        step(
            state,
            Input::ShioriReply {
                outcome,
                origin: OTHER_GHOST_ORIGIN,
            },
            &config(),
        ),
        &config(),
    )
}

#[test]
fn other_ghost_event_reply_is_sealed_with_the_event_it_answered() {
    let (state, actions) = other_ghost_reply(ShioriOutcome::Value(
        SCRIPT.to_string(),
        SecurityLevel::Local,
    ));
    let start = only_start(&actions);
    assert_sealed(start, Some(("OnHello", "r0\u{1}r1")), false);
    assert_recorded_on_active(&state, start);
}

#[test]
fn no_content_and_empty_script_start_and_seal_nothing() {
    for outcome in [
        ShioriOutcome::NoContent,
        ShioriOutcome::Value(String::new(), SecurityLevel::Local),
    ] {
        let (state, actions) = other_ghost_reply(outcome);
        assert!(starts(&actions).is_empty());
        assert!(matches!(state.phase, Phase::Steady { talk: None }));
    }
}

fn assert_unsealed(state: &State, start: &StartTalk) {
    assert!(start.meta.spoken.is_none());
    match &state.phase {
        Phase::Steady { talk: Some(active) } => assert!(active.spoken.is_none()),
        _ => panic!("今のトークがあるはず"),
    }
}

#[test]
fn empty_reply_starts_an_unsealed_talk() {
    let mut state = steady_none();
    state.reply_source = Some(SourceEvent {
        id: EventId::Static("OnSecondChange"),
        references: strings(&["a"]),
    });
    let (state, actions) = step(state, value("", "OnSecondChange"), &config());
    let start = only_start(&actions);
    assert_eq!(start.script, "");
    assert_unsealed(&state, start);
}

#[test]
fn reply_translated_to_empty_starts_an_unsealed_talk() {
    let (state, _) = step(steady_none(), Input::Tick { now: at_ms(2_000) }, &config());
    let (state, actions) = step(state, value(SCRIPT, "OnSecondChange"), &config());
    assert!(matches!(actions.as_slice(), [Action::Translate(_)]));
    let (state, actions) = translate_to(state, "");
    let start = only_start(&actions);
    assert_eq!(start.script, "");
    assert_unsealed(&state, start);
}
