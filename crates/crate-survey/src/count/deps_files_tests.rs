use super::count;
use crate::resolve::Resolver;
use crate::resolve::test_support::{Crate, load};

const TALK: Crate<'_> = ("talk", "", &[]);
const ON_TALK: &str = "talk = { path = \"../talk\" }\n";

/// 最後のクレートの依存を、`相手 本番 テスト` の形で並べる。
#[track_caller]
fn assert_files(crates: &[Crate<'_>], expected: &[&str]) {
    let mut all = crates.to_vec();
    for (_, _, sources) in &mut all {
        if sources.is_empty() {
            *sources = &[("src/lib.rs", "")];
        }
    }
    let loaded = load(&all);
    let tree = loaded.build().unwrap();
    let deps = count(&tree, &Resolver::new(&tree)).unwrap();
    let last = crates.last().unwrap().0;
    let rows = deps.dependencies.iter().filter(|row| row.from == last);
    let rows: Vec<_> = rows
        .map(|row| format!("{} {} {}", row.to, row.files_prod, row.files_test))
        .collect();
    assert_eq!(rows, expected);
}

#[test]
fn files_that_name_the_crate_are_counted_once_per_class() {
    let files = [
        (
            "src/lib.rs",
            "mod twice; mod both; mod inner; mod quiet; #[cfg(test)] mod tests;",
        ),
        (
            "src/twice.rs",
            "use talk::A; use talk::B; mod m { fn f() { talk::a(); } }",
        ),
        (
            "src/both.rs",
            "use talk::A; #[cfg(test)] mod tests { use talk::B; }",
        ),
        ("src/inner.rs", "#[cfg(test)] mod tests { use talk::B; }"),
        (
            "src/quiet.rs",
            "// talk::A\nconst TEXT: &str = \"talk::A\"; fn f(talk: u8) {}",
        ),
        ("src/tests.rs", "fn f() { talk::a(); }"),
        ("tests/run.rs", "extern crate talk;"),
    ];
    assert_files(&[TALK, ("last", ON_TALK, &files)], &["talk 2 4"]);
}

#[test]
fn a_file_that_only_uses_a_module_named_like_the_crate_is_not_counted() {
    let files = [
        ("src/lib.rs", "mod own; mod named;"),
        (
            "src/own.rs",
            "mod talk { pub fn a() {} } use talk::a; fn f() { talk::a(); }",
        ),
        ("src/named.rs", "use talk::a;"),
    ];
    assert_files(&[TALK, ("last", ON_TALK, &files)], &["talk 1 0"]);
}

#[test]
fn the_name_taken_over_by_a_use_of_another_crate_does_not_count() {
    let deps = format!("{ON_TALK}sakura = {{ path = \"../sakura\" }}\n");
    let sakura: Crate<'_> = ("sakura", "", &[("src/lib.rs", "pub mod talk {}")]);
    let files = [("src/lib.rs", "use sakura::talk; fn f() { talk::a(); }")];
    assert_files(
        &[TALK, sakura, ("last", &deps, &files)],
        &["sakura 1 0", "talk 0 0"],
    );
}

#[test]
fn a_renamed_crate_is_counted_by_its_new_name() {
    let deps = "voice = { package = \"talk\", path = \"../talk\" }\n";
    let files = [
        ("src/lib.rs", "mod new; mod old;"),
        ("src/new.rs", "use voice::A;"),
        ("src/old.rs", "use talk::A;"),
    ];
    assert_files(&[TALK, ("last", deps, &files)], &["talk 1 0"]);
}

#[test]
fn a_file_shared_by_two_trees_is_counted_once() {
    let files = [
        ("src/lib.rs", "mod shared;"),
        ("src/shared.rs", "use talk::A;"),
        ("tests/run.rs", "#[path = \"../src/shared.rs\"] mod shared;"),
    ];
    assert_files(&[TALK, ("last", ON_TALK, &files)], &["talk 1 0"]);
}

#[test]
fn a_build_script_counts_as_production() {
    let deps = "[build-dependencies]\ntalk = { path = \"../talk\" }\n";
    let files = [
        ("src/lib.rs", ""),
        ("build.rs", "fn main() { talk::run(); }"),
    ];
    assert_files(&[TALK, ("last", deps, &files)], &["talk 1 0"]);
}
