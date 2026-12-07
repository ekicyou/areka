//! `ScriptRaiseCueSink` の檻。

use super::*;
use areka_sakura::contract::TalkMeta;
use std::sync::mpsc::{self, Receiver};

fn carrier(name: &str, tokens: &[&str]) -> TalkCue {
    dola::cue::test_support::carrier_cue("0", name, tokens)
}

fn rig(origin: ScriptOrigin) -> (Box<dyn BootCueSink>, Receiver<KanadeMsg>) {
    let (tx, rx) = mpsc::channel();
    let mut sink = ScriptRaiseCueSink::new(tx).clone_box();
    sink.begin_talk(TalkId(7), origin, &TalkMeta::default());
    (sink, rx)
}

#[test]
fn raise_sends_get_with_first_token_as_name_and_rest_as_references() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    sink.emit(carrier("raise", &["OnTest", "a", ""]));
    let KanadeMsg::ScriptRaise(raise) = rx.try_recv().expect("one message") else {
        panic!("not ScriptRaise");
    };
    assert_eq!(
        raise,
        ScriptRaise {
            id: "OnTest".into(),
            references: vec!["a".into(), String::new()],
            method: ShioriMethod::Get,
            talk_id: TalkId(7),
            level: SecurityLevel::Local,
        }
    );
}

#[test]
fn notify_from_external_script_carries_external_level() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST.lowered_by(SecurityLevel::External));
    sink.emit(carrier("notify", &["OnTest"]));
    let KanadeMsg::ScriptRaise(raise) = rx.try_recv().expect("one message") else {
        panic!("not ScriptRaise");
    };
    assert_eq!(raise.method, ShioriMethod::Notify);
    assert_eq!(raise.level, SecurityLevel::External);
    assert!(raise.references.is_empty());
}

#[test]
fn refused_cues_send_nothing() {
    let (mut sink, rx) = rig(ScriptOrigin::GHOST);
    sink.emit(carrier("raise", &[]));
    sink.emit(carrier("raise", &[" "]));
    sink.emit(carrier("raise", &["On\nTest"]));
    sink.emit(carrier("notify", &["OnTest", "a\0b"]));
    sink.emit(carrier("get", &["property", "OnTest", "x"]));
    assert!(rx.try_recv().is_err());

    let (tx, rx) = mpsc::channel();
    let mut original = ScriptRaiseCueSink::new(tx);
    original.emit(carrier("raise", &["OnTest"]));
    assert!(rx.try_recv().is_err());
}
