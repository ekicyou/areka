//! `ScriptRaiseCueSink` の檻。

use super::*;
use crate::test_log_capture::{CapturedEvent, capture};
use areka_sakura::contract::TalkMeta;
use areka_talk::SstpKind;
use std::sync::mpsc::{self, Receiver};
use tracing::Level;

fn carrier(name: &str, tokens: &[&str]) -> TalkCue {
    dola::cue::test_support::carrier_cue("0", name, tokens)
}

fn rig(origin: ScriptOrigin) -> (Box<dyn BootCueSink>, Receiver<KanadeMsg>) {
    let (tx, rx) = mpsc::channel();
    let mut sink = ScriptRaiseCueSink::new(tx).clone_box();
    sink.begin_talk(TalkId(7), origin, &TalkMeta::default());
    (sink, rx)
}

fn raise_of(rx: &Receiver<KanadeMsg>) -> ScriptRaise {
    match rx.try_recv().expect("one message") {
        KanadeMsg::ScriptRaise(raise) => raise,
        _ => panic!("not ScriptRaise"),
    }
}

fn warns(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events.iter().filter(|e| e.level == Level::WARN).collect()
}

fn emit_all(sink: &mut dyn CueSink, cues: Vec<TalkCue>) -> Vec<CapturedEvent> {
    capture(|| cues.into_iter().for_each(|cue| sink.emit(cue)))
}

#[test]
fn raise_sends_get_and_notify_sends_notify_with_the_given_name() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    sink.emit(carrier("raise", &["OnA"]));
    sink.emit(carrier("notify", &["OnB"]));
    let first = raise_of(&rx);
    let second = raise_of(&rx);
    assert_eq!(
        (first.id.as_str(), first.method),
        ("OnA", ShioriMethod::Get)
    );
    assert_eq!(
        (second.id.as_str(), second.method),
        ("OnB", ShioriMethod::Notify)
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn other_commands_are_skipped_without_warning() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    let events = emit_all(
        sink.as_mut(),
        vec![
            carrier("get", &["OnX"]),
            carrier("raiseother", &["OnX"]),
            carrier("notifyother", &["OnX"]),
        ],
    );
    assert!(rx.try_recv().is_err());
    assert!(warns(&events).is_empty());
}

#[test]
fn first_token_is_the_name_and_the_rest_are_references_verbatim() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    sink.emit(carrier("raise", &["OnX", "a", "", "b,c"]));
    assert_eq!(
        raise_of(&rx),
        ScriptRaise {
            id: "OnX".into(),
            references: vec!["a".into(), String::new(), "b,c".into()],
            method: ShioriMethod::Get,
            talk_id: TalkId(7),
            level: SecurityLevel::Local,
        }
    );
}

#[test]
fn names_outside_the_on_prefix_or_any_table_are_sent_as_is() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    sink.emit(carrier("raise", &["Custom.Thing"]));
    sink.emit(carrier("notify", &["OnNoSuchEventAnywhere"]));
    assert_eq!(raise_of(&rx).id, "Custom.Thing");
    assert_eq!(raise_of(&rx).id, "OnNoSuchEventAnywhere");
}

#[test]
fn two_cues_in_a_row_arrive_in_the_same_order() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    sink.emit(carrier("raise", &["OnFirst", "1"]));
    sink.emit(carrier("raise", &["OnSecond", "2"]));
    let ids: Vec<String> = [raise_of(&rx), raise_of(&rx)]
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, ["OnFirst", "OnSecond"]);
}

#[test]
fn talk_id_is_the_one_given_to_begin_talk() {
    let (tx, rx) = mpsc::channel();
    let mut sink = ScriptRaiseCueSink::new(tx);
    sink.begin_talk(TalkId(3), ScriptOrigin::GHOST, &TalkMeta::default());
    sink.emit(carrier("raise", &["OnA"]));
    sink.begin_talk(TalkId(11), ScriptOrigin::GHOST, &TalkMeta::default());
    sink.emit(carrier("raise", &["OnA"]));
    assert_eq!(raise_of(&rx).talk_id, TalkId(3));
    assert_eq!(raise_of(&rx).talk_id, TalkId(11));
}

#[test]
fn level_follows_the_origin() {
    let owned_not = ScriptOrigin {
        sstp: SstpKind::NotOwned,
        ..ScriptOrigin::GHOST
    };
    let cases = [
        (ScriptOrigin::GHOST, SecurityLevel::Local),
        (ScriptOrigin::HOST_POST, SecurityLevel::Local),
        (ScriptOrigin::MCP_SEND, SecurityLevel::Local),
        (ScriptOrigin::MCP_NOTIFY, SecurityLevel::Local),
        (
            ScriptOrigin::GHOST.lowered_by(SecurityLevel::External),
            SecurityLevel::External,
        ),
        (owned_not, SecurityLevel::External),
    ];
    for (origin, expected) in cases {
        let (mut sink, rx) = rig(origin);
        sink.emit(carrier("raise", &["OnA"]));
        assert_eq!(raise_of(&rx).level, expected, "{origin:?}");
    }
}

#[test]
fn each_unreadable_form_sends_nothing_and_warns_exactly_once() {
    let cases: [(&str, TalkCue, &str); 7] = [
        ("no name", carrier("raise", &[]), "script_raise_empty_event"),
        (
            "empty name",
            carrier("notify", &[""]),
            "script_raise_empty_event",
        ),
        (
            "blank name",
            carrier("raise", &[" \t"]),
            "script_raise_empty_event",
        ),
        (
            "CR in name",
            carrier("raise", &["On\rX"]),
            "script_raise_control_char",
        ),
        (
            "LF in name",
            carrier("raise", &["On\nX"]),
            "script_raise_control_char",
        ),
        (
            "NUL in reference",
            carrier("notify", &["OnX", "ok", "a\0b"]),
            "script_raise_control_char",
        ),
        (
            "LF in reference",
            carrier("raise", &["OnX", "a\nb"]),
            "script_raise_control_char",
        ),
    ];
    for (label, cue, event) in cases {
        let (mut sink, rx) = rig(ScriptOrigin::GHOST);
        let events = emit_all(sink.as_mut(), vec![cue]);
        assert!(rx.try_recv().is_err(), "{label}");
        let warned = warns(&events);
        assert_eq!(warned.len(), 1, "{label}");
        assert_eq!(warned[0].event.as_deref(), Some(event), "{label}");
    }
}

#[test]
fn own_non_canonical_carrier_warns_once_and_foreign_ones_do_not() {
    let custom = |command: &str| TalkCue {
        command: CueCommand::Custom {
            command: command.to_string(),
            params: dola::DynamicValue::Null,
        },
        ..carrier("raise", &["OnX"])
    };
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    let events = emit_all(sink.as_mut(), vec![custom("raise"), custom("notify")]);
    assert!(rx.try_recv().is_err());
    let warned = warns(&events);
    assert_eq!(warned.len(), 2);
    assert!(
        warned
            .iter()
            .all(|e| e.event.as_deref() == Some("script_raise_non_canonical"))
    );

    let events = emit_all(sink.as_mut(), vec![custom("fade")]);
    assert!(rx.try_recv().is_err());
    assert!(warns(&events).is_empty());
}

#[test]
fn cue_before_begin_talk_sends_nothing_and_warns_once() {
    let (tx, rx) = mpsc::channel();
    let mut sink = ScriptRaiseCueSink::new(tx);
    let events = emit_all(&mut sink, vec![carrier("raise", &["OnX"])]);
    assert!(rx.try_recv().is_err());
    let warned = warns(&events);
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0].event.as_deref(), Some("script_raise_no_talk"));
}

#[test]
fn clone_does_not_inherit_the_talk() {
    let (sink, rx) = rig(ScriptOrigin::GHOST);
    let mut cloned = sink.clone_box();
    let events = emit_all(cloned.as_mut(), vec![carrier("raise", &["OnX"])]);
    assert!(rx.try_recv().is_err());
    assert_eq!(warns(&events).len(), 1);
}

#[test]
fn stopped_kanade_sends_nothing_and_warns_once() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    drop(rx);
    let events = emit_all(sink.as_mut(), vec![carrier("raise", &["OnX"])]);
    let warned = warns(&events);
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0].event.as_deref(), Some("script_raise_kanade_gone"));
}
