use super::*;
use crate::actor::{SylphyaInit, spawn_sylphya};
use crate::asker::{AskerContext, AskerId};
use crate::kvs::WriteOutcome;
use crate::persist::{PersistScope, ScopeRoots};
use crate::store::MemBackend;
use crate::test_log_capture::capture;
use crate::value::DottedResolution;
use log_capture_kit::CapturedEvent;
use std::path::PathBuf;

const ACTOR_TARGET: &str = "areka_sylphya::actor";

const FULL_KEY_RUNTIME_NAMES: &[&str] = &[
    "currentghost.shelllist(master).menu",
    "CurrentGhost.Sound(BGM).Pause",
    "currentghost.scope(0).surface.num",
    "currentghost.char2.bind.menu",
    "currentghost.seriko.cursor.scope(0).mousedownlist(Head).path",
];

const TAIL_RUNTIME_NAMES: &[&str] = &["surface.num", "menu"];

const NOT_SETTABLE_NAMES: &[&str] = &[
    "currentghost.seriko.cursor.scope(0).mousedownlist(Head).name",
    "myplugin.name",
];

const UNREADABLE_NAMES: &[&str] = &["a..b", "foo(bar", ""];

fn by_name(key: &str) -> ByName {
    rule_of(KEY_TABLE, key).by_name
}

#[test]
fn full_key_forms_of_runtime_values_are_refused_as_runtime_commands() {
    for key in FULL_KEY_RUNTIME_NAMES {
        assert_eq!(
            by_name(key),
            ByName::Refused(Refusal::RuntimeCommand),
            "{key}"
        );
        assert_eq!(classify_set(key), SetClass::RuntimeCommand, "{key}");
    }
}

#[test]
fn tail_forms_stay_runtime_commands() {
    for key in TAIL_RUNTIME_NAMES {
        assert_eq!(
            by_name(key),
            ByName::Refused(Refusal::RuntimeCommand),
            "{key}"
        );
    }
}

#[test]
fn a_sibling_leaf_under_a_runtime_family_stays_not_settable() {
    for key in NOT_SETTABLE_NAMES {
        assert_eq!(by_name(key), ByName::Refused(Refusal::NotSettable), "{key}");
    }
}

#[test]
fn char_star_needs_at_least_one_digit() {
    assert_eq!(
        by_name("currentghost.char10.bind.menu"),
        ByName::Refused(Refusal::RuntimeCommand)
    );
    assert_eq!(
        by_name("currentghost.char.bind.menu"),
        ByName::Refused(Refusal::NotSettable)
    );
    assert_eq!(
        by_name("currentghost.charx.bind.menu"),
        ByName::Refused(Refusal::NotSettable)
    );
}

#[test]
fn every_full_key_form_with_concrete_selectors_hits_the_runtime_row() {
    for (_, form) in crate::vocab::dotted::SET_EFFECTIVE_FULL_KEYS {
        let concrete = form.replace("(*)", "(0)").replace("char*", "char3");
        assert_eq!(
            by_name(&concrete),
            ByName::Refused(Refusal::RuntimeCommand),
            "{concrete}"
        );
    }
}

fn refused_names() -> Vec<&'static str> {
    FULL_KEY_RUNTIME_NAMES
        .iter()
        .chain(TAIL_RUNTIME_NAMES)
        .chain(NOT_SETTABLE_NAMES)
        .chain(UNREADABLE_NAMES)
        .copied()
        .collect()
}

fn asker() -> AskerId {
    AskerId::new("ghost/test")
}

fn init() -> SylphyaInit {
    SylphyaInit::new(
        ScopeRoots {
            ghost: Some(PathBuf::from("/g")),
            ..ScopeRoots::default()
        },
        MemBackend::new(),
    )
}

/// 名前ごとの断りの `warn!` の文（ちょうど 1 件であることも確かめる）。
fn the_one_warn<'a>(events: &'a [CapturedEvent], key: &str) -> &'a str {
    let hits: Vec<&CapturedEvent> = events
        .iter()
        .filter(|e| {
            e.level == tracing::Level::WARN
                && e.target == ACTOR_TARGET
                && e.field_str("key") == Some(key)
        })
        .collect();
    assert_eq!(hits.len(), 1, "{key:?}: {hits:?}");
    hits[0].message()
}

#[test]
fn both_by_name_ports_refuse_the_same_names_with_the_same_warning() {
    let names = refused_names();

    let kvs_events = capture(|| {
        let parts = spawn_sylphya(init());
        let kvs = parts.reader.kvs(asker());
        for key in &names {
            assert_eq!(
                kvs.set(PersistScope::Ghost, key, "1"),
                WriteOutcome::Refused,
                "{key:?}"
            );
            assert_eq!(kvs.get(key), None, "{key:?}");
        }
    });

    let publisher_events = capture(|| {
        let parts = spawn_sylphya(init());
        for key in &names {
            parts.publisher.set(asker(), key.to_string(), "1".into());
        }
        parts.publisher.barrier().expect("barrier");
        let ctx = AskerContext { asker: asker() };
        for key in &names {
            assert!(
                !matches!(
                    parts.reader.resolve_dotted_str(&ctx, key),
                    DottedResolution::Value(_)
                ),
                "{key:?}"
            );
        }
    });

    for key in &names {
        assert_eq!(
            the_one_warn(&kvs_events, key),
            the_one_warn(&publisher_events, key),
            "{key:?}"
        );
    }
}
