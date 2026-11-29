//! `property[…]` の名前の展開の檻（写しに無い名前は空の文字列）。

use super::*;

fn snapshot(pairs: &[(&str, &str)]) -> SystemVarSnapshot {
    let mut vars = SystemVarSnapshot::default();
    for (name, value) in pairs {
        vars.insert(*name, *value);
    }
    vars
}

#[test]
fn absent_property_name_expands_to_empty_text() {
    let vars = SystemVarSnapshot::default();
    assert_eq!(
        resolve_system_var("property[currentghost.name]", &vars),
        ResolvedVar::Text(String::new())
    );
}

#[test]
fn present_property_name_expands_to_snapshot_value() {
    let vars = snapshot(&[("property[currentghost.name]", "さくら")]);
    assert_eq!(
        resolve_system_var("property[currentghost.name]", &vars),
        ResolvedVar::Text("さくら".to_owned())
    );
}

#[test]
fn other_names_keep_their_arms() {
    let vars = SystemVarSnapshot::default();
    assert_eq!(
        resolve_system_var("username", &vars),
        ResolvedVar::Text(DEFAULT_USERNAME.to_owned())
    );
    assert_eq!(
        resolve_system_var("selfname", &vars),
        ResolvedVar::PassThrough("%selfname".to_owned())
    );
    assert_eq!(
        resolve_system_var("property[]", &vars),
        ResolvedVar::PassThrough("%property[]".to_owned())
    );
}

#[test]
fn expand_replaces_absent_property_with_empty_without_fallback() {
    let vars = SystemVarSnapshot::default();
    let (out, events) = log_capture_kit::capture(|| {
        expand_system_vars(r"\0あ%property[currentghost.name]い\e", &vars)
    });
    assert_eq!(out, r"\0あい\e");
    assert!(
        events
            .iter()
            .all(|e| e.field_str("event") != Some("sysvar_expand_fallback"))
    );
}

#[test]
fn expand_uses_snapshot_value_for_present_property() {
    let vars = snapshot(&[("property[a.b]", "x")]);
    assert_eq!(expand_system_vars(r"%property[a.b]", &vars), "x");
}
