use super::test_support::{
    ON_SAKURA, ON_TALK, TALK, entries, entries_through, items, reexports, undecided,
};
use crate::modules::Class;
use crate::report::{ClassCounts, ReexportRow};
use crate::resolve::Definition;

#[track_caller]
fn assert_reexports(last: &str, expected: &[&str]) {
    let entries = entries(&[TALK, ("last", ON_TALK, &[("src/lib.rs", last)])]);
    assert_eq!(reexports(&entries), expected);
}

#[test]
fn a_reexport_row_tells_the_place_the_original_name_and_the_owner() {
    let files = [
        ("src/lib.rs", "mod ids;"),
        (
            "src/ids.rs",
            "mod deep {\n    pub use talk::path::{\n        Place as Seat,\n    };\n}",
        ),
    ];
    let entries = entries(&[TALK, ("last", ON_TALK, &files)]);
    let row = ReexportRow {
        crate_name: "last".to_owned(),
        module: "ids::deep".to_owned(),
        name: "Place".to_owned(),
        exported_as: "Seat".to_owned(),
        route: "talk::path".to_owned(),
        glob: false,
        owner: Some("talk".to_owned()),
        item: Some("talk::path::Place".to_owned()),
        definition: Some(Definition::Declared),
        class: Class::Prod,
        file: "crates/last/src/ids.rs".to_owned(),
        line: 3,
    };
    assert_eq!(entries.reexports, [row]);
}

#[test]
fn every_name_in_the_braces_is_one_reexport() {
    assert_reexports(
        "pub use talk::{TalkId, path::{self, Place}, Kind as Sort};",
        &[
            "last:: talk TalkId > TalkId = talk::TalkId Declared prod",
            "last:: talk path > path = talk::path Module prod",
            "last:: talk::path Place > Place = talk::path::Place Declared prod",
            "last:: talk Kind > Sort = talk::Kind Declared prod",
        ],
    );
}

#[test]
fn a_glob_is_one_reexport_that_names_what_it_opens() {
    let source = "pub use talk::*; pub use talk::path::*; pub use talk::Kind::*;";
    let entries = entries(&[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])]);
    assert_eq!(
        reexports(&entries),
        [
            "last:: talk * > * = talk::talk Crate prod",
            "last:: talk::path * > * = talk::path Module prod",
            "last:: talk::Kind * > * = talk::Kind Declared prod",
        ]
    );
    assert!(entries.reexports.iter().all(|row| row.glob));
    assert_eq!(entries.crate_reexports[0], ClassCounts { prod: 3, test: 0 });
}

#[test]
fn only_unrestricted_uses_of_another_workspace_crate_are_reexports() {
    assert_reexports(
        "use talk::Kind; pub(crate) use talk::TalkId; pub use serde::Serialize; pub use serde::*;\n\
         mod own { pub struct Own; pub use talk::path; } pub use own::*; pub use own::{Own, path};\n\
         pub use talk;",
        &[
            "last::own talk path > path = talk::path Module prod",
            "last::  talk > talk = talk::talk Crate prod",
        ],
    );
}

#[test]
fn a_module_named_like_a_crate_is_not_that_crate() {
    assert_reexports(
        "pub mod talk { pub struct Player; } pub use talk::Player; pub use ::talk::TalkId;",
        &["last:: talk TalkId > TalkId = talk::TalkId Declared prod"],
    );
}

#[test]
fn a_chain_of_reexports_leads_to_the_last_crate_and_the_original_name() {
    let entries = entries_through(
        "pub use talk::TalkId as Id;",
        &[("src/lib.rs", "pub use sakura::Id as Third;")],
    );
    assert_eq!(
        reexports(&entries),
        [
            "last:: sakura TalkId > Third = talk::TalkId Declared prod",
            "sakura:: talk TalkId > Id = talk::TalkId Declared prod",
        ]
    );
    assert_eq!(entries.reexports[0].owner.as_deref(), Some("talk"));
}

#[test]
fn reexports_are_split_into_production_and_tests_per_crate() {
    let last = [
        (
            "src/lib.rs",
            "pub use talk::TalkId; #[cfg(test)] pub use talk::Kind; #[cfg(test)] mod tests;",
        ),
        ("src/tests.rs", "pub use sakura::TalkId;"),
        ("tests/run.rs", "pub use talk::path; pub use last::TalkId;"),
    ];
    let entries = entries_through("pub use talk::{TalkId, path};", &last);
    let counts = |prod, test| ClassCounts { prod, test };
    assert_eq!(
        entries.crate_reexports,
        [counts(1, 3), counts(2, 0), counts(0, 0)]
    );
}

#[test]
fn a_reexport_that_cannot_be_decided_has_no_owner() {
    let entries = entries_through(
        "pub use serde::*;",
        &[("src/lib.rs", "pub use sakura::Gone;")],
    );
    assert_eq!(
        reexports(&entries),
        ["last:: sakura Gone > Gone = ? ? prod"]
    );
    assert_eq!(entries.reexports[0].owner, None);
    assert_eq!(
        undecided(&entries),
        ["crates/last/src/lib.rs:1 sakura::Gone Unresolved prod"]
    );
    assert!(entries.items.is_empty());
}

#[test]
fn a_name_inside_an_item_is_a_reexport_but_neither_an_item_nor_a_route() {
    let entries = entries_through(
        "pub use talk::Kind; pub use talk::Kind::A;",
        &[("src/lib.rs", "use sakura::A; use talk::Kind::A as B;")],
    );
    assert_eq!(
        reexports(&entries),
        [
            "sakura:: talk Kind > Kind = talk::Kind Declared prod",
            "sakura:: talk::Kind A > A = ? ? prod",
        ]
    );
    assert_eq!(entries.reexports[1].owner.as_deref(), Some("talk"));
    assert_eq!(items(&entries), ["talk::Kind = 1+0 / 0+0", "  talk* = 1+0"]);
    assert!(entries.undecided.is_empty());
}

#[test]
fn a_glob_or_an_unreadable_name_of_another_package_is_undecided() {
    let last = [
        (
            "src/lib.rs",
            "use sakura::*;\nuse talk::{path::*, TalkId};\npub use talk::*;\n\
             use sakura::Gone;\nuse serde::*;\nmod own {}\nuse own::*;\nuse talk::Missing;",
        ),
        (
            "tests/run.rs",
            "use last::*;\nfn f() {\n    use talk::*;\n}",
        ),
    ];
    let entries = entries_through("pub use serde::*;", &last);
    assert_eq!(
        undecided(&entries),
        [
            "crates/last/src/lib.rs:1 sakura::* Glob prod",
            "crates/last/src/lib.rs:2 talk::path::* Glob prod",
            "crates/last/src/lib.rs:3 talk::* Glob prod",
            "crates/last/src/lib.rs:4 sakura::Gone Unresolved prod",
            "crates/last/tests/run.rs:3 talk::* Glob test",
        ]
    );
    assert!(entries.undecided.iter().all(|row| row.crate_name == "last"));
}

#[test]
fn a_renamed_crate_keeps_its_original_name_and_owner() {
    let deps = "voice = { package = \"talk\", path = \"../talk\" }\n";
    let last = [("src/lib.rs", "pub use voice; pub use voice::TalkId;")];
    let entries = entries(&[TALK, ("last", deps, &last)]);
    assert_eq!(
        reexports(&entries),
        [
            "last::  talk > voice = talk::talk Crate prod",
            "last:: voice TalkId > TalkId = talk::TalkId Declared prod",
        ]
    );
    assert_eq!(
        items(&entries),
        [
            "talk::TalkId = 1+0 / 0+0",
            "  voice* = 1+0",
            "talk::talk = 1+0 / 0+0",
            "  * = 1+0",
        ]
    );
}

#[test]
fn nothing_is_counted_without_a_use_of_another_package() {
    let sakura = ("sakura", ON_TALK, &[("src/lib.rs", "")][..]);
    let last = ("last", ON_SAKURA, &[("src/lib.rs", "use serde::X;")][..]);
    let entries = entries(&[TALK, sakura, last]);
    let none = ClassCounts { prod: 0, test: 0 };
    assert_eq!(entries.crate_reexports, vec![none; 3]);
    assert!(entries.reexports.is_empty());
    assert!(entries.items.is_empty());
    assert!(entries.undecided.is_empty());
}
