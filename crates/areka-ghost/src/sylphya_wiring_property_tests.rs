//! 源が台本の `%property[…]` の値を写しへ入れる檻（本物の sylphya）。

use super::*;
use crate::prop_get_sink::PropGetCueSink;
use crate::test_log_capture::{CapturedEvent, assert_logged_event, capture};
use areka_kanade::KanadeMsg;
use areka_sakura::contract::CueSink;
use areka_sylphya::{PersistScope, SylphyaInit, spawn_sylphya, store::MemBackend};
use std::sync::mpsc;
use tracing::Level;

const ASKER: &str = "ghost/a";
const TARGET: &str = "areka_ghost::sylphya_wiring";

fn rig() -> SylphyaParts {
    let parts = spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()));
    parts.publisher.publish_static(
        AskerId::new(ASKER),
        vec![],
        vec![("baseware.name".to_string(), "areka".to_string())],
    );
    parts
        .publisher
        .barrier()
        .expect("barrier while actor alive");
    parts
        .reader
        .kvs(AskerId::new(ASKER))
        .set(PersistScope::Ghost, "My.Flag", "on");
    parts
}

fn sources(parts: &SylphyaParts) -> [SystemVarSource; 2] {
    [
        from_sylphya_provider(parts.reader.clone(), AskerId::new(ASKER)),
        translate_snapshot_source(parts.reader.clone(), AskerId::new(ASKER)),
    ]
}

fn get_property_value(parts: &SylphyaParts, name: &str) -> String {
    let (tx, rx) = mpsc::channel();
    let mut sink = PropGetCueSink::new(
        parts.reader.clone(),
        AskerId::new(ASKER),
        tx,
        crate::prop_write_queue::spawn_prop_write_queue(crate::prop_write_queue::ghost_layer_port(
            parts.reader.clone(),
            AskerId::new(ASKER),
        ))
        .0,
    );
    sink.emit(dola::cue::test_support::carrier_cue(
        "0",
        "get",
        &["property", "OnX", name],
    ));
    match rx.try_recv().expect("sent") {
        KanadeMsg::PropertyEvent { mut references, .. } => references.remove(0),
        _ => panic!("PropertyEvent 以外が届いた"),
    }
}

fn warns(events: &[CapturedEvent]) -> usize {
    events.iter().filter(|e| e.level == Level::WARN).count()
}

#[test]
fn a_written_free_name_has_its_value_in_both_snapshots() {
    let parts = rig();
    for source in sources(&parts) {
        let snapshot = source("\\0%property[My.Flag]と%property[my.flag]\\e");
        assert_eq!(snapshot.get("property[My.Flag]"), Some("on"));
        assert_eq!(snapshot.get("property[my.flag]"), Some("on"));
    }
}

#[test]
fn layered_dotted_values_match_the_get_property_sink() {
    let parts = rig();
    for name in ["My.Flag", "baseware.name", "no.such.name"] {
        let expected = get_property_value(&parts, name);
        for source in sources(&parts) {
            let snapshot = source(&format!("%property[{name}]"));
            assert_eq!(
                snapshot.get(&format!("property[{name}]")).unwrap_or(""),
                expected,
                "{name}"
            );
        }
    }
    assert_eq!(get_property_value(&parts, "baseware.name"), "areka");
}

#[test]
fn a_missing_name_is_empty() {
    let parts = rig();
    for source in sources(&parts) {
        let snapshot = source("%property[no.such.name]");
        assert_eq!(snapshot.get("property[no.such.name]").unwrap_or(""), "");
    }
}

#[test]
fn an_unreadable_name_is_empty_and_logged_below_warn() {
    let parts = rig();
    for source in sources(&parts) {
        let mut snapshot = None;
        let events = capture(|| snapshot = Some(source("%property[a..b]")));
        assert_eq!(
            snapshot
                .expect("snapshot")
                .get("property[a..b]")
                .unwrap_or(""),
            ""
        );
        assert_logged_event(&events, Level::DEBUG, TARGET, "property_var_unreadable");
        assert_eq!(warns(&events), 0, "{events:?}");
    }
}

#[test]
fn a_script_without_property_vars_adds_no_property_keys() {
    let parts = rig();
    for source in sources(&parts) {
        let snapshot = source("\\0こんにちは%selfname\\e");
        assert_eq!(snapshot.get("property[My.Flag]"), None);
    }
}

#[test]
fn the_snapshot_is_frozen_at_the_call() {
    let parts = rig();
    for source in sources(&parts) {
        let snapshot = source("%property[My.Flag]");
        parts
            .reader
            .kvs(AskerId::new(ASKER))
            .set(PersistScope::Ghost, "My.Flag", "off");
        assert_eq!(snapshot.get("property[My.Flag]"), Some("on"));
        parts
            .reader
            .kvs(AskerId::new(ASKER))
            .set(PersistScope::Ghost, "My.Flag", "on");
    }
}
