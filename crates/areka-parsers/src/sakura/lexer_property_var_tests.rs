//! `%property[名前]` の字句と、名前の取り出しを固定するテスト。
//!
//! `%property[` から最初の `]` までが 1 つの差し込みになり、中が空・閉じなし・`property` 以外の
//! 名前・大小の違う綴り・タグの角括弧の中は今の字句のまま。すべて決定論。

use super::{Token, lex, property_var_name, property_var_names, substitute_system_vars};

fn sysvar(name: &str) -> Token {
    Token::SysVar(name.to_string())
}

fn text(s: &str) -> Token {
    Token::Text(s.to_string())
}

#[test]
fn closed_property_is_one_sysvar_with_surrounding_text() {
    assert_eq!(
        lex("名前は%property[baseware.name]です"),
        vec![
            text("名前は"),
            sysvar("property[baseware.name]"),
            text("です")
        ]
    );
}

#[test]
fn name_with_parentheses_is_taken_whole() {
    assert_eq!(
        lex("%property[currentghost.scope(0).scaling]"),
        vec![sysvar("property[currentghost.scope(0).scaling]")]
    );
    assert_eq!(
        property_var_name("property[currentghost.scope(0).scaling]"),
        Some("currentghost.scope(0).scaling")
    );
}

#[test]
fn open_bracket_inside_name_closes_at_first_close() {
    assert_eq!(
        lex("%property[a[b]c"),
        vec![sysvar("property[a[b]"), text("c")]
    );
    assert_eq!(property_var_name("property[a[b]"), Some("a[b"));
}

#[test]
fn empty_name_keeps_current_lexing() {
    assert_eq!(lex("%property[]"), vec![sysvar("property"), text("[]")]);
}

#[test]
fn unclosed_name_keeps_current_lexing() {
    assert_eq!(
        lex("%property[baseware.name"),
        vec![sysvar("property"), text("[baseware.name")]
    );
}

#[test]
fn many_unclosed_names_keep_current_lexing() {
    let script = "%property[".repeat(20_000);
    let tokens = lex(&script);
    assert_eq!(tokens.len(), 40_000);
    assert!(
        tokens
            .chunks(2)
            .all(|p| p == [sysvar("property"), text("[")])
    );
    assert_eq!(substitute_system_vars(&script, &mut |_| None), script);
}

#[test]
fn unclosed_name_reaches_a_later_close() {
    assert_eq!(
        lex("%property[x %property[y]z"),
        vec![sysvar("property[x %property[y]"), text("z")]
    );
    assert_eq!(
        lex("%property[x]%property[y"),
        vec![sysvar("property[x]"), sysvar("property"), text("[y")]
    );
}

#[test]
fn property_without_bracket_keeps_current_lexing() {
    assert_eq!(lex("%property。"), vec![sysvar("property"), text("。")]);
    assert_eq!(lex("%property"), vec![sysvar("property")]);
}

#[test]
fn other_case_or_name_keeps_current_lexing() {
    assert_eq!(lex("%Property[x]"), vec![sysvar("Property"), text("[x]")]);
    assert_eq!(lex("%PROPERTY[x]"), vec![sysvar("PROPERTY"), text("[x]")]);
    assert_eq!(lex("%propertyx[x]"), vec![sysvar("propertyx"), text("[x]")]);
}

#[test]
fn property_inside_tag_brackets_is_not_a_sysvar() {
    assert_eq!(
        lex("\\q[A%property[x]B,OnX]"),
        vec![
            Token::Tag {
                word: "q".to_string(),
                args: vec!["A%property[x".to_string()],
            },
            text("B,OnX]"),
        ]
    );
}

#[test]
fn substitute_replaces_the_same_span() {
    let out = substitute_system_vars(
        "名前は%property[baseware.name]です%property[]",
        &mut |n| property_var_name(n).map(|name| format!("<{name}>")),
    );
    assert_eq!(out, "名前は<baseware.name>です%property[]");
}

#[test]
fn names_in_order_without_duplicates() {
    assert_eq!(
        property_var_names(
            "%property[b]%username%property[a]\\q[%property[c],X]%property[b]%property[]"
        ),
        vec!["property[b]".to_string(), "property[a]".to_string()]
    );
    assert!(property_var_names("%username").is_empty());
}

#[test]
fn property_var_name_rejects_other_spellings() {
    assert_eq!(property_var_name("property[x]"), Some("x"));
    assert_eq!(property_var_name("property"), None);
    assert_eq!(property_var_name("property[]"), None);
    assert_eq!(property_var_name("username"), None);
    assert_eq!(property_var_name("Property[x]"), None);
}
