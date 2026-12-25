use super::test_support::{ON_SAKURA, ON_TALK, TALK, entries, entries_through, items, undecided};
use crate::resolve::test_support::Crate;

/// `sakura` の中身と、`last` の `src/lib.rs` から出る項目。
#[track_caller]
fn assert_items(sakura: &str, last: &str, expected: &[&str]) {
    let entries = entries_through(sakura, &[("src/lib.rs", last)]);
    assert_eq!(items(&entries), expected);
}

#[test]
fn an_item_nobody_reexports_is_not_listed() {
    assert_items("use talk::TalkId;", "use talk::{TalkId, path::Place};", &[]);
}

#[test]
fn a_reexported_item_is_listed_with_the_reexport_itself_as_a_route() {
    assert_items(
        "pub use talk::TalkId;",
        "",
        &["talk::TalkId = 1+0 / 0+0", "  talk* = 1+0"],
    );
}

#[test]
fn a_glob_reexport_lists_every_public_item_even_without_a_route() {
    assert_items(
        "pub use talk::path::*;",
        "use sakura::Place;",
        &[
            "talk::path::Other = 0+0 / 0+0",
            "talk::path::Place = 0+0 / 1+0",
            "  sakura = 1+0",
        ],
    );
}

#[test]
fn an_item_in_a_reexported_module_is_listed_once_it_is_used_through_that_module() {
    let sakura = "pub use talk::path;";
    let module = ["talk::path = 1+0 / 0+0", "  talk* = 1+0"];
    assert_items(sakura, "use talk::path::Other;", &module);
    assert_items(
        sakura,
        "use sakura::path::Place; use talk::path::{Other, Place as Seat};",
        &[
            module[0],
            module[1],
            "talk::path::Place = 1+0 / 1+0",
            "  sakura::path = 1+0",
            "  talk::path* = 1+0",
        ],
    );
}

#[test]
fn own_relays_lead_to_the_owner() {
    assert_items(
        "mod contract { pub use talk::*; pub struct Own; } pub use contract::*;",
        "use sakura::{TalkId, Own};",
        &[
            "talk::Kind = 0+0 / 0+0",
            "talk::TalkId = 0+0 / 1+0",
            "  sakura = 1+0",
            "talk::path = 0+0 / 0+0",
        ],
    );
}

#[test]
fn an_item_of_an_outside_crate_is_listed_only_when_a_reexport_leads_to_it() {
    let sakura = "pub use serde::de::Error; pub use serde::Serialize;";
    assert_items(sakura, "use sakura::Error;", &[]);
    assert_items(
        sakura,
        "pub use sakura::Error; use sakura::Serialize;",
        &["serde::de::Error = 0+0 / 1+0", "  sakura = 1+0"],
    );
}

#[test]
fn an_outside_glob_does_not_hide_a_workspace_item() {
    let entries = entries_through(
        "pub use talk::TalkId;",
        &[(
            "src/lib.rs",
            "use serde::prelude::*; use sakura::TalkId; use path::Place;",
        )],
    );
    assert_eq!(
        items(&entries),
        [
            "talk::TalkId = 1+0 / 1+0",
            "  sakura = 1+0",
            "  talk* = 1+0",
        ]
    );
    assert!(undecided(&entries).is_empty());
}

#[test]
fn items_with_the_same_name_are_told_apart_by_owner_and_module() {
    let sakura = "pub struct TalkId; pub mod other { pub struct TalkId; }";
    let mid = "pub use talk::TalkId as A; pub use sakura::TalkId as B; pub use sakura::other::TalkId as C;";
    let deps = format!("{ON_TALK}{ON_SAKURA}");
    let crates = [
        TALK,
        ("sakura", "", &[("src/lib.rs", sakura)][..]),
        ("mid", &deps, &[("src/lib.rs", mid)]),
        (
            "last",
            "mid = { path = \"../mid\" }\n",
            &[("src/lib.rs", "use mid::{A, C};")],
        ),
    ];
    assert_eq!(
        items(&entries(&crates)),
        [
            "sakura::TalkId = 1+0 / 0+0",
            "  sakura* = 1+0",
            "sakura::other::TalkId = 1+0 / 1+0",
            "  mid = 1+0",
            "  sakura::other* = 1+0",
            "talk::TalkId = 1+0 / 1+0",
            "  mid = 1+0",
            "  talk* = 1+0",
        ]
    );
}

#[test]
fn a_function_and_a_module_of_the_same_name_do_not_mix() {
    let word: Crate<'_> = (
        "word",
        "",
        &[("src/lib.rs", "pub fn pattern() {} pub struct Rule;")],
    );
    let last = "use sakura::pattern; use sakura::Rule;";
    let through_the_module = "use sakura::pattern; use sakura::pattern::Rule;";
    let expected = |route: &str| {
        [
            "word::Rule = 1+0 / 1+0".to_owned(),
            format!("  {route} = 1+0"),
            "  word* = 1+0".to_owned(),
            "word::pattern = 1+0 / 1+0".to_owned(),
            "  sakura = 1+0".to_owned(),
            "  word* = 1+0".to_owned(),
        ]
    };
    for (vis, last, route) in [
        ("", last, "sakura"),
        ("pub ", last, "sakura"),
        ("pub ", through_the_module, "sakura::pattern"),
    ] {
        let sakura = format!(
            "{vis}mod pattern {{ pub use word::{{pattern, Rule}}; }} pub use pattern::{{pattern, Rule}};"
        );
        let entries = entries(&[
            word,
            (
                "sakura",
                "word = { path = \"../word\" }\n",
                &[("src/lib.rs", &sakura)],
            ),
            ("last", ON_SAKURA, &[("src/lib.rs", last)]),
        ]);
        assert_eq!(items(&entries), expected(route), "{vis}mod: {last}");
    }
}

#[test]
fn a_type_made_by_a_macro_and_an_exported_macro_belong_to_their_crate() {
    let made: Crate<'_> = (
        "made",
        "",
        &[(
            "src/lib.rs",
            "mod ids { id_type!(pub struct MadeId;); #[macro_export] macro_rules! tell { () => {} } } pub use ids::MadeId;",
        )],
    );
    let sakura: Crate<'_> = (
        "sakura",
        "made = { path = \"../made\" }\n",
        &[("src/lib.rs", "pub use made::{MadeId, tell};")],
    );
    let last: Crate<'_> = (
        "last",
        ON_SAKURA,
        &[("src/lib.rs", "use sakura::{MadeId, tell};")],
    );
    let entries = entries(&[made, sakura, last]);
    assert_eq!(
        items(&entries),
        [
            "made::tell = 1+0 / 1+0",
            "  made* = 1+0",
            "  sakura = 1+0",
            "made::ids::MadeId = 1+0 / 1+0",
            "  made* = 1+0",
            "  sakura = 1+0",
        ]
    );
    assert!(undecided(&entries).is_empty());
}
