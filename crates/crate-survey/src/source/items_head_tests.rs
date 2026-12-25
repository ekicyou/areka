use std::collections::BTreeSet;

use super::{ModBody, extract};
use crate::source::lex::lex;

fn body(source: &str) -> ModBody {
    let names = ["areka_talk", "dola", "wintf"].map(str::to_owned);
    extract(&lex(source).unwrap(), &BTreeSet::from(names)).unwrap()
}

fn heads(body: &ModBody) -> Vec<(&str, bool)> {
    body.heads.iter().map(|h| (&*h.name, h.test)).collect()
}

#[track_caller]
fn assert_head(sources: &[&str], expected: &[(&str, bool)]) {
    for source in sources {
        assert_eq!(heads(&body(source)), expected, "{source}");
    }
}

#[test]
fn the_first_name_of_a_path_is_a_head() {
    assert_head(
        &[
            "fn f() { areka_talk::run(); }",
            "fn f(x: areka_talk::A) {}",
            "struct S { a: Vec<areka_talk::A> }",
            "struct S(areka_talk::A);",
            "type A = areka_talk::A;",
            "enum E { V(areka_talk::A) }",
            "impl areka_talk::A for B {}",
            "#[areka_talk::a] fn f() {}",
            "#[derive(areka_talk::A)] struct S;",
            "#[areka_talk::a] mod m {}",
            "fn f() { ::areka_talk::run(); return ::areka_talk::A; }",
            "fn f() { for i in 0..areka_talk::MAX {} }",
            "areka_talk::make! { X }",
            "extern \"C\" { fn f(x: areka_talk::A); }",
        ],
        &[("areka_talk", false)],
    );
}

#[test]
fn uses_and_extern_crates_name_a_head() {
    assert_head(
        &[
            "use areka_talk::A;",
            "use areka_talk as t;",
            "use areka_talk;",
            "use ::areka_talk::A;",
            "use areka_talk::{A, b::C};",
            "use {areka_talk::A, std::B};",
            "fn f() { use areka_talk as t; }",
            "extern crate areka_talk;",
            "extern crate areka_talk as t;",
            "fn f() { extern crate areka_talk; }",
        ],
        &[("areka_talk", false)],
    );
}

#[test]
fn macro_arguments_name_heads() {
    assert_head(
        &[
            "fn f() { assert_eq!(areka_talk::A, 1); }",
            "make! { struct S(areka_talk::A); }",
            "macro_rules! m { () => { areka_talk::a() }; }",
            "fn f() { m!(use areka_talk::A;); }",
        ],
        &[("areka_talk", false)],
    );
}

#[test]
fn other_places_of_the_name_are_not_heads() {
    assert_head(
        &[
            "use crate::areka_talk::A;",
            "use self::areka_talk;",
            "use a::{areka_talk::B};",
            "fn f() { a::areka_talk::b(); }",
            "fn f() { crate::areka_talk::b(); <T>::areka_talk::b(); }",
            "macro_rules! m { () => { $crate::areka_talk::b() }; }",
            "fn f() { x.areka_talk::<u8>(); }",
            "fn f(areka_talk: u8) { areka_talk; areka_talk(); }",
            "mod areka_talk {}",
            "// areka_talk::A\nconst A: &str = \"areka_talk::A\";",
            "use other::A;",
        ],
        &[],
    );
}

#[test]
fn heads_follow_the_condition_around_them() {
    assert_head(
        &[
            "#[cfg(test)] fn f() { areka_talk::a(); }",
            "#[cfg(test)] use areka_talk::A;",
            "#[cfg(test)] #[areka_talk::a] fn f() {}",
            "#[cfg(test)] #[areka_talk::a] mod m;",
            "fn f() { #[cfg(test)] areka_talk::a(); }",
            "fn f() { #[cfg(test)] use areka_talk as a; }",
            "struct S { #[cfg(test)] a: HashMap<u8, areka_talk::A> }",
            "impl X { #[cfg(test)] fn f() { areka_talk::a(); } }",
            "#[cfg(test)] extern crate areka_talk;",
            "#![cfg(test)] fn f() { areka_talk::a(); }",
            "make! { #[cfg(test)] fn f() { areka_talk::a(); } }",
        ],
        &[("areka_talk", true)],
    );
}

#[test]
fn a_name_is_kept_once_per_class() {
    let source = "
        use areka_talk::A;
        fn f() { areka_talk::a(); dola::b(); }
        #[cfg(test)] fn g() { areka_talk::a(); areka_talk::b(); }
        fn h() { areka_talk::a(); }";
    assert_head(
        &[source],
        &[("areka_talk", false), ("dola", false), ("areka_talk", true)],
    );
}

#[test]
fn heads_stay_in_the_module_that_names_them() {
    let body = body(
        "fn f() { dola::a(); } mod m { fn g() { wintf::a(); } } #[cfg(test)] mod t { use areka_talk::A; }",
    );
    assert_eq!(heads(&body), [("dola", false)]);
    let inner = |at: usize| heads(body.mods[at].body.as_ref().unwrap());
    assert_eq!(inner(0), [("wintf", false)]);
    assert_eq!(inner(1), [("areka_talk", true)]);
}
