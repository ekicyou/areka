use super::test_support::{ON_SAKURA, ON_TALK, TALK, entries, entries_through, items};
use crate::lib_test_support::manifest;
use crate::modules::test_support::Loaded;
use crate::report::{ClassCounts, ItemRow, RouteRow};
use crate::resolve::Resolver;

const SAKURA: &str = "pub mod contract { pub use talk::TalkId; } pub use contract::TalkId;";

/// `last` のファイルから出る、`talk::TalkId` を引く道。
#[track_caller]
fn assert_routes(last: &[(&str, &str)], expected: &[&str]) {
    assert_eq!(items(&entries_through(SAKURA, last)), expected);
}

#[test]
fn an_item_row_splits_the_routes_by_where_they_start() {
    let last = [
        ("src/lib.rs", "mod a; mod b;"),
        ("src/a.rs", "use sakura::TalkId;"),
        ("src/b.rs", "use sakura::contract::TalkId;"),
        ("tests/run.rs", "use sakura::TalkId;"),
    ];
    let mut entries = entries_through(SAKURA, &last);
    let row = entries.items.pop().unwrap();
    assert!(entries.items.is_empty());
    let route = |route: &str, from_owner, files_prod, files_test| RouteRow {
        route: route.to_owned(),
        from_owner,
        files_prod,
        files_test,
    };
    let expected = ItemRow {
        item: "talk::TalkId".to_owned(),
        owner: "talk".to_owned(),
        name: "TalkId".to_owned(),
        routes_owner: ClassCounts { prod: 1, test: 0 },
        routes_non_owner: ClassCounts { prod: 2, test: 1 },
        routes: vec![
            route("sakura", false, 1, 1),
            route("sakura::contract", false, 1, 0),
            route("talk", true, 1, 0),
        ],
    };
    assert_eq!(row, expected);
}

#[test]
fn a_file_counts_once_per_route_and_class() {
    assert_routes(
        &[(
            "src/lib.rs",
            "use talk::TalkId; mod a { use talk::{TalkId as Id, TalkId}; }\n\
             fn f() { use talk::TalkId; }\n\
             #[cfg(test)] mod tests { use talk::TalkId; use sakura::TalkId as Id; }",
        )],
        &[
            "talk::TalkId = 1+1 / 0+1",
            "  sakura = 0+1",
            "  talk* = 2+1",
        ],
    );
}

#[test]
fn a_shortened_path_is_counted_by_the_route_it_stands_for() {
    assert_routes(
        &[(
            "src/lib.rs",
            "use sakura::contract; use contract::TalkId; mod a { use super::contract::TalkId; }",
        )],
        &[
            "talk::TalkId = 1+0 / 1+0",
            "  sakura::contract = 1+0",
            "  talk* = 1+0",
        ],
    );
}

#[test]
fn a_use_of_the_own_library_is_not_a_route() {
    let run = "use last::TalkId; use last::ids::TalkId as Id;";
    assert_routes(
        &[
            (
                "src/lib.rs",
                "pub mod ids { pub use talk::TalkId; } pub use ids::TalkId; use crate::TalkId as Own;",
            ),
            ("src/main.rs", "use last::TalkId;"),
            ("tests/run.rs", run),
            ("examples/show.rs", run),
            ("benches/speed.rs", run),
        ],
        &["talk::TalkId = 1+0 / 0+0", "  talk* = 2+0"],
    );
}

#[test]
fn a_path_written_in_an_expression_or_a_type_is_not_a_route() {
    assert_routes(
        &[(
            "src/lib.rs",
            "fn f(id: sakura::TalkId) -> talk::TalkId { sakura::contract::TalkId::new(talk::TalkId) }",
        )],
        &["talk::TalkId = 1+0 / 0+0", "  talk* = 1+0"],
    );
}

#[test]
fn a_glob_is_not_a_route_to_what_it_opens() {
    let entries = entries_through(
        "pub use talk::path;",
        &[("src/lib.rs", "use sakura::path::*; use talk::path::*;")],
    );
    assert_eq!(items(&entries), ["talk::path = 1+0 / 0+0", "  talk* = 1+0"]);
}

#[test]
fn a_whole_crate_has_an_empty_route_from_itself() {
    let sakura = [("src/lib.rs", "pub use talk;")];
    let last = [("src/lib.rs", "use sakura::talk;")];
    let entries = entries(&[
        TALK,
        ("sakura", ON_TALK, &sakura),
        ("last", ON_SAKURA, &last),
    ]);
    assert_eq!(
        items(&entries),
        ["talk::talk = 1+0 / 1+0", "  * = 1+0", "  sakura = 1+0"]
    );
}

#[test]
fn a_library_named_unlike_its_package_is_still_the_owner() {
    let voice = manifest("areka-voice", "[lib]\nname = \"voice\"\n");
    let last = manifest(
        "last",
        "[dependencies]\nareka-voice = { path = \"../v\" }\n",
    );
    let loaded = Loaded::new(&[
        ("crates/v/Cargo.toml", &voice),
        ("crates/v/src/lib.rs", "pub struct Tone;"),
        ("crates/last/Cargo.toml", &last),
        ("crates/last/src/lib.rs", "pub use voice::Tone;"),
    ]);
    let tree = loaded.build().unwrap();
    let entries = super::count(&tree, &Resolver::new(&tree));
    assert_eq!(
        items(&entries),
        ["areka-voice::Tone = 1+0 / 0+0", "  voice* = 1+0"]
    );
}
