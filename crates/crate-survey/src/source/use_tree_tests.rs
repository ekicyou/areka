use super::{UseItem, read};
use crate::source::cursor::{Cursor, Vis};
use crate::source::lex::lex;

/// `use` の後の木を読み、`道 as 別名` の形にして返す。
fn items(tree: &str) -> Vec<String> {
    read_items(tree).iter().map(render).collect()
}

fn read_items(tree: &str) -> Vec<UseItem> {
    let source = format!("{tree};");
    let tokens = lex(&source).unwrap();
    let cursor = Cursor { tokens: &tokens };
    let prefix = UseItem {
        vis: Vis::Private,
        absolute: false,
        segments: Vec::new(),
        glob: false,
        alias: None,
        line: 0,
        test: false,
        in_block: false,
    };
    let mut out = Vec::new();
    let end = read(cursor, 0, prefix, &mut out);
    assert_eq!(cursor.text(end), ";", "{tree}");
    out
}

fn render(item: &UseItem) -> String {
    let start = if item.absolute { "::" } else { "" };
    let glob = if item.glob { "::*" } else { "" };
    let alias = item.alias.as_ref().map(|name| format!(" as {name}"));
    let path = item.segments.join("::");
    format!("{start}{path}{glob}{}", alias.unwrap_or_default())
}

#[test]
fn a_plain_path_is_one_item() {
    assert_eq!(items("a"), ["a"]);
    assert_eq!(items("a::b::C"), ["a::b::C"]);
    assert_eq!(items("crate::a"), ["crate::a"]);
    assert_eq!(items("super::super::a"), ["super::super::a"]);
}

#[test]
fn nested_braces_open_into_one_item_each() {
    assert_eq!(
        items("a::{b, c::{D, e::F}, g::H,}"),
        ["a::b", "a::c::D", "a::c::e::F", "a::g::H"]
    );
    assert_eq!(items("{a::B, c::{D}}"), ["a::B", "c::D"]);
}

#[test]
fn self_in_braces_points_at_the_enclosing_path() {
    assert_eq!(items("a::b::{self}"), ["a::b"]);
    assert_eq!(items("a::{self, B}"), ["a", "a::B"]);
    assert_eq!(items("a::{self as b, C}"), ["a as b", "a::C"]);
    assert_eq!(items("super::{self}"), ["super"]);
}

#[test]
fn a_leading_self_stays_a_segment() {
    assert_eq!(items("self::a"), ["self::a"]);
    assert_eq!(items("self::{a, b::C}"), ["self::a", "self::b::C"]);
    assert_eq!(items("{self::a, b}"), ["self::a", "b"]);
}

#[test]
fn aliases_keep_the_original_name() {
    assert_eq!(items("a::B as C"), ["a::B as C"]);
    assert_eq!(items("a as _"), ["a as _"]);
    assert_eq!(items("a::{B as C, D}"), ["a::B as C", "a::D"]);
}

#[test]
fn globs_keep_the_path_before_the_star() {
    assert_eq!(items("a::b::*"), ["a::b::*"]);
    assert_eq!(items("a::{b::*, C, *}"), ["a::b::*", "a::C", "a::*"]);
}

#[test]
fn a_leading_colon_pair_is_absolute() {
    assert_eq!(items("::a::B"), ["::a::B"]);
    assert_eq!(items("::a::{B, c::D}"), ["::a::B", "::a::c::D"]);
    assert_eq!(items("::{a::B, c}"), ["::a::B", "::c"]);
    assert_eq!(items("{::a::B, c}"), ["::a::B", "c"]);
}

#[test]
fn raw_names_lose_the_prefix() {
    assert_eq!(items("a::r#type as r#match"), ["a::type as match"]);
}

#[test]
fn empty_braces_have_no_items() {
    assert!(items("a::{}").is_empty());
}

#[test]
fn each_item_has_the_line_of_its_own_name() {
    let lines: Vec<u32> =
        read_items("a::{\n    b,\n    c::{\n        D as E,\n        *,\n    },\n}")
            .iter()
            .map(|item| item.line)
            .collect();
    assert_eq!(lines, [2, 4, 5]);
}
