use super::*;
use crate::actor::round_trip_request;
use crate::msg::{EventId, ShioriCall, ShioriMsg, ShioriOutcome};
use crate::schedule::resources::{ResourceOutcome, outcome_of, resource_get};
use crate::status::ExecutionSnapshot;
use std::sync::mpsc;
use std::thread;

#[test]
fn popupmenu_visible_names_by_scope() {
    assert_eq!(
        ResourceId::popupmenu_visible(0),
        ResourceId::Fixed("sakura.popupmenu.visible")
    );
    assert_eq!(
        ResourceId::popupmenu_visible(1),
        ResourceId::Fixed("kero.popupmenu.visible")
    );
    assert_eq!(
        ResourceId::popupmenu_visible(2).as_str(),
        "char2.popupmenu.visible"
    );
    assert_eq!(
        ResourceId::popupmenu_visible(17).as_str(),
        "char17.popupmenu.visible"
    );
}

#[test]
fn numbered_names_are_only_the_visible_family() {
    for scope in 2..64 {
        let id = ResourceId::popupmenu_visible(scope);
        assert!(matches!(id, ResourceId::Numbered(_)), "{id:?}");
        assert_eq!(id.as_str(), format!("char{scope}.popupmenu.visible"));
        assert_ne!(id.as_str(), format!("char{scope}.popupmenu.type"));
    }
    assert!(
        !ResourceId::Fixed("char2.popupmenu.type").is_allowed(),
        "固定の名前として組んでも許可表に無い名前は通らない"
    );
}

#[test]
fn fixed_names_are_judged_by_the_table_and_numbered_by_the_type() {
    assert!(ResourceId::Fixed("username").is_allowed());
    assert!(!ResourceId::Fixed("OnBoot").is_allowed());
    assert!(!ResourceId::Fixed("char2.popupmenu.visible").is_allowed());
    assert!(ResourceId::popupmenu_visible(2).is_allowed());
}

#[test]
fn resource_get_carries_the_numbered_arm() {
    let call = resource_get(
        &ResourceId::popupmenu_visible(2),
        &ExecutionSnapshot::INACTIVE,
    );
    let ShioriCall::Get { id, .. } = call else {
        panic!("リソース照会は GET");
    };
    assert!(matches!(id, EventId::NumberedResource(_)), "{id:?}");
    assert_eq!(id.as_str(), "char2.popupmenu.visible");
}

#[test]
fn numbered_visible_reaches_shiori_as_get_and_zero_comes_back() {
    let (shiori_tx, shiori_rx) = mpsc::channel::<ShioriMsg>();
    let fake = thread::spawn(move || {
        let Ok(ShioriMsg::Request { call, reply }) = shiori_rx.recv() else {
            panic!("照会が SHIORI へ届かない");
        };
        let ShioriCall::Get { id, .. } = call else {
            panic!("リソース照会は GET");
        };
        let _ = reply.send(ShioriOutcome::Value(
            "0".into(),
            areka_talk::SecurityLevel::Local,
        ));
        id.as_str().to_string()
    });
    let id = ResourceId::popupmenu_visible(2);
    let outcome = outcome_of(
        &id,
        round_trip_request(&shiori_tx, resource_get(&id, &ExecutionSnapshot::INACTIVE)),
    );
    drop(shiori_tx);
    assert_eq!(outcome, ResourceOutcome::Value("0".into()));
    assert_eq!(
        fake.join().expect("偽 SHIORI は panic しない"),
        "char2.popupmenu.visible"
    );
}

#[test]
fn char_default_position_names_by_scope_and_word() {
    for word in ["defaultx", "defaulty", "defaultleft", "defaulttop"] {
        let id = ResourceId::char_default_position(2, word).unwrap();
        assert!(matches!(id, ResourceId::Numbered(_)), "{id:?}");
        assert_eq!(id.as_str(), format!("char2.{word}"));
        assert!(id.is_allowed());
        assert_eq!(
            ResourceId::char_default_position(17, word)
                .unwrap()
                .as_str(),
            format!("char17.{word}")
        );
    }
}

#[test]
fn numbered_origins_differ_by_constructor() {
    let ResourceId::Numbered(visible) = ResourceId::popupmenu_visible(2) else {
        panic!("numbered")
    };
    assert_eq!(visible.origin(), "char*.popupmenu.visible");
    for word in ["defaultx", "defaulty", "defaultleft", "defaulttop"] {
        let ResourceId::Numbered(n) = ResourceId::char_default_position(3, word).unwrap() else {
            panic!("numbered")
        };
        assert_eq!(n.origin(), format!("char*.{word}"));
    }
}

#[test]
fn default_position_fixed_names_are_allowed() {
    for scope in ["sakura", "kero"] {
        for word in ["defaultx", "defaulty", "defaultleft", "defaulttop"] {
            let name: &'static str = Box::leak(format!("{scope}.{word}").into_boxed_str());
            assert!(ResourceId::Fixed(name).is_allowed(), "{name}");
        }
    }
}

#[test]
fn char_default_position_rejects_unknown_words() {
    for word in ["popupmenu.type", "defaultz", "", "default"] {
        assert_eq!(ResourceId::char_default_position(2, word), None, "{word}");
    }
}
