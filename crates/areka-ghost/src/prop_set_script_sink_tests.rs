//! `ScriptPropSetCueSink` の檻。
//!
//! 偽の書く口を持つ書きの列へ積まれた書きと、捕捉した記録の段で、分かれ方を固定する。

use super::*;
use crate::prop_sink::{PROP_SET_CUE_NAME, PropSetCueSink};
use crate::prop_write_queue::{PropWritePort, spawn_prop_write_queue};
use crate::test_log_capture::{capture_events, label_of};
use areka_sakura::contract::CueCommand;
use areka_sylphya::{ScopeRoots, SylphyaInit, WriteOutcome, spawn_sylphya, store::MemBackend};
use log_capture_kit::CapturedEvent;
use std::sync::{Arc, Mutex};
use tracing::Level;

const TARGET: &str = "areka_ghost::prop_set_script_sink";
const SECRET: &str = "secret-value-7f3a";

type Calls = Arc<Mutex<Vec<(String, String)>>>;

fn carrier(name: &str, tokens: &[&str]) -> TalkCue {
    dola::cue::test_support::carrier_cue("0", name, tokens)
}

fn set_property(tokens: &[&str]) -> TalkCue {
    let mut all = vec!["property"];
    all.extend_from_slice(tokens);
    carrier("set", &all)
}

/// cue を流し、列が書いた順の (名前, 値) と、流している間の記録を返す。
fn run(cues: Vec<TalkCue>) -> (Vec<(String, String)>, Vec<CapturedEvent>) {
    let calls: Calls = Arc::default();
    let seen = calls.clone();
    let port: PropWritePort = Box::new(move |name, value| {
        seen.lock()
            .unwrap()
            .push((name.to_string(), value.to_string()));
        WriteOutcome::Written
    });
    let (queue, handle) = spawn_prop_write_queue(port);
    let mut sink = ScriptPropSetCueSink::new(queue.clone());
    let events = capture_events(|| {
        for cue in cues {
            sink.emit(cue);
        }
    });
    queue.settle().unwrap();
    drop(sink);
    drop(queue);
    handle.join().unwrap();
    let written = calls.lock().unwrap().clone();
    (written, events)
}

fn of_level(events: &[CapturedEvent], level: Level) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == TARGET && e.level == level)
        .collect()
}

fn count_event(events: &[CapturedEvent], level: Level, name: &str) -> usize {
    of_level(events, level)
        .into_iter()
        .filter(|e| label_of(e, "event").as_deref() == Some(name))
        .count()
}

fn assert_no_value_logged(events: &[CapturedEvent]) {
    for e in events {
        for (field, value) in &e.fields {
            assert!(
                !value.debug.contains(SECRET),
                "値が記録に載った: field={field} event={e:?}"
            );
        }
    }
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_string(), value.to_string())
}

#[test]
fn name_and_value_are_enqueued_untouched() {
    let (written, events) = run(vec![set_property(&["My.Flag ", SECRET])]);
    assert_eq!(written, vec![pair("My.Flag ", SECRET)]);
    assert!(of_level(&events, Level::WARN).is_empty());
    assert!(of_level(&events, Level::ERROR).is_empty());
    assert_no_value_logged(&events);
}

#[test]
fn empty_value_is_enqueued() {
    let (written, events) = run(vec![set_property(&["my.flag", ""])]);
    assert_eq!(written, vec![pair("my.flag", "")]);
    assert!(of_level(&events, Level::WARN).is_empty());
}

#[test]
fn value_with_comma_in_one_argument_is_enqueued() {
    let (written, _) = run(vec![set_property(&["my.flag", "a,b"])]);
    assert_eq!(written, vec![pair("my.flag", "a,b")]);
}

#[test]
fn enqueued_in_arrival_order() {
    let (written, _) = run(vec![
        set_property(&["a", "1"]),
        set_property(&["b", "2"]),
        set_property(&["a", "3"]),
    ]);
    assert_eq!(
        written,
        vec![pair("a", "1"), pair("b", "2"), pair("a", "3")]
    );
}

#[test]
fn no_name_warns_and_enqueues_nothing() {
    let (written, events) = run(vec![set_property(&[])]);
    assert!(written.is_empty());
    assert_eq!(count_event(&events, Level::WARN, "property_set_no_name"), 1);
    assert_eq!(of_level(&events, Level::WARN).len(), 1);
}

#[test]
fn empty_or_blank_name_warns_and_enqueues_nothing() {
    let (written, events) = run(vec![
        set_property(&["", SECRET]),
        set_property(&["  \t", SECRET]),
    ]);
    assert!(written.is_empty());
    assert_eq!(count_event(&events, Level::WARN, "property_set_no_name"), 2);
    assert_no_value_logged(&events);
}

#[test]
fn name_only_warns_and_enqueues_nothing() {
    let (written, events) = run(vec![set_property(&["my.flag"])]);
    assert!(written.is_empty());
    assert_eq!(
        count_event(&events, Level::WARN, "property_set_no_value"),
        1
    );
    assert_eq!(of_level(&events, Level::WARN).len(), 1);
}

#[test]
fn extra_arguments_are_dropped_and_logged_at_debug() {
    let (written, events) = run(vec![set_property(&["my.flag", SECRET, "x", "y"])]);
    assert_eq!(written, vec![pair("my.flag", SECRET)]);
    assert_eq!(
        count_event(&events, Level::DEBUG, "property_set_extra_args"),
        1
    );
    let extra = of_level(&events, Level::DEBUG)
        .into_iter()
        .find(|e| label_of(e, "event").as_deref() == Some("property_set_extra_args"))
        .unwrap();
    assert_eq!(label_of(extra, "extra").as_deref(), Some("2"));
    assert!(of_level(&events, Level::WARN).is_empty());
    assert_no_value_logged(&events);
}

#[test]
fn other_selectors_and_commands_are_skipped_at_debug() {
    let (written, events) = run(vec![
        carrier("set", &["zorder", "my.flag", "1"]),
        carrier("set", &[]),
        carrier("get", &["property", "OnX", "baseware.name"]),
        carrier("get", &["property", "my.flag", "1"]),
        carrier(PROP_SET_CUE_NAME, &["areka.boot.count", "1"]),
        carrier("Set", &["property", "my.flag", "1"]),
        carrier("set", &["Property", "my.flag", "1"]),
    ]);
    assert!(written.is_empty());
    assert_eq!(of_level(&events, Level::DEBUG).len(), 7);
    assert!(of_level(&events, Level::WARN).is_empty());
    assert!(of_level(&events, Level::ERROR).is_empty());
}

#[test]
fn non_carrier_cues_are_skipped_without_warning() {
    let custom = |command: &str| TalkCue {
        command: CueCommand::Custom {
            command: command.to_string(),
            params: dola::DynamicValue::Null,
        },
        ..carrier("set", &["property", "a", "b"])
    };
    let (written, events) = run(vec![custom("fade"), custom("areka.prop.set")]);
    assert!(written.is_empty());
    assert_eq!(of_level(&events, Level::DEBUG).len(), 2);
    assert!(of_level(&events, Level::WARN).is_empty());
}

#[test]
fn own_non_canonical_custom_warns_and_enqueues_nothing() {
    let cue = TalkCue {
        command: CueCommand::Custom {
            command: PROP_SET_SCRIPT_CUE_NAME.to_string(),
            params: dola::DynamicValue::Null,
        },
        ..carrier("set", &["property", "a", "b"])
    };
    let (written, events) = run(vec![cue]);
    assert!(written.is_empty());
    assert_eq!(of_level(&events, Level::WARN).len(), 1);
}

#[test]
fn stopped_queue_logs_error_and_returns() {
    let port: PropWritePort = Box::new(|_, _| panic!("書く口の中の panic"));
    let (queue, handle) = spawn_prop_write_queue(port);
    queue.enqueue("a", "1").unwrap();
    assert!(queue.settle().is_err());
    assert!(handle.join().is_err());

    let mut sink = ScriptPropSetCueSink::new(queue);
    let events = capture_events(|| sink.emit(set_property(&["my.flag", SECRET])));
    assert_eq!(
        count_event(&events, Level::ERROR, "property_set_queue_gone"),
        1
    );
    let error = of_level(&events, Level::ERROR)[0];
    assert_eq!(label_of(error, "name").as_deref(), Some("my.flag"));
    assert_no_value_logged(&events);
}

#[test]
fn areka_prop_set_sink_ignores_set_property() {
    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    let mut sink = PropSetCueSink::new(parts.publisher.clone());
    let events = capture_events(|| sink.emit(set_property(&["areka.boot.count", "1"])));
    assert!(events.iter().all(|e| e.level != Level::WARN));
    parts.publisher.close();
    parts.handle.join().expect("clean close joins");
}

#[test]
fn get_property_sink_ignores_set_property() {
    use crate::prop_get_sink::PropGetCueSink;
    use areka_sylphya::AskerId;
    use std::sync::mpsc;

    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    let (tx, rx) = mpsc::channel();
    let mut sink = PropGetCueSink::new(
        parts.reader.clone(),
        AskerId::new("ghost/a"),
        tx,
        crate::prop_write_queue::spawn_prop_write_queue(crate::prop_write_queue::ghost_layer_port(
            parts.reader.clone(),
            AskerId::new("ghost/a"),
        ))
        .0,
    );
    let events = capture_events(|| sink.emit(set_property(&["OnX", "baseware.name"])));
    assert!(rx.try_recv().is_err());
    assert!(events.iter().all(|e| e.level != Level::WARN));
    parts.publisher.close();
    parts.handle.join().expect("clean close joins");
}
