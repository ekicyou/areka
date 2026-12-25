use super::test_support::{Crate, assert_uses, load, module};
use super::{NamedType, Resolver, Start};

const TALK: Crate<'_> = (
    "talk",
    "",
    &[("src/lib.rs", "pub struct TalkId; pub enum Kind { A, B }")],
);
const ON_TALK: &str = "talk = { path = \"../talk\" }\n";

#[test]
fn a_reexport_of_a_reexport_leads_to_the_first_owner() {
    let sakura = "pub mod contract { pub use talk::TalkId; } pub use contract::TalkId;";
    let kanade = "pub use sakura::contract::TalkId as Id;";
    assert_uses(
        &[
            TALK,
            ("sakura", ON_TALK, &[("src/lib.rs", sakura)]),
            (
                "kanade",
                "sakura = { path = \"../sakura\" }",
                &[("src/lib.rs", kanade)],
            ),
            (
                "last",
                "sakura = { path = \"../sakura\" }\nkanade = { path = \"../kanade\" }\ntalk = { path = \"../talk\" }",
                &[(
                    "src/lib.rs",
                    "use {sakura::{TalkId, contract::{self, TalkId as T}}, kanade::Id, talk::TalkId as U};",
                )],
            ),
        ],
        &[
            "[sakura] sakura -> item talk::TalkId",
            "[sakura] sakura -> module sakura::contract",
            "[sakura] sakura::contract -> item talk::TalkId",
            "[kanade] kanade -> item talk::TalkId",
            "[talk] talk -> item talk::TalkId",
        ],
    );
}

#[test]
fn items_of_the_same_name_are_told_apart_by_owner_and_module() {
    let sakura = "pub struct TalkId; pub mod a { pub fn code() {} } pub mod b { pub fn code() {} }";
    assert_uses(
        &[
            TALK,
            ("sakura", "", &[("src/lib.rs", sakura)]),
            (
                "last",
                "sakura = { path = \"../sakura\" }\ntalk = { path = \"../talk\" }",
                &[(
                    "src/lib.rs",
                    "use talk::TalkId; use sakura::TalkId as T; use sakura::{a::code, b::code as c};",
                )],
            ),
        ],
        &[
            "[talk] talk -> item talk::TalkId",
            "[sakura] sakura -> item sakura::TalkId",
            "[sakura] sakura::a -> item sakura::a::code",
            "[sakura] sakura::b -> item sakura::b::code",
        ],
    );
}

#[test]
fn the_last_name_prefers_a_function_and_a_middle_name_prefers_a_module() {
    for module in ["pub mod word", "mod word"] {
        let parsers = format!(
            "{module} {{ pub struct Word; pub fn word() {{}} }} pub use word::{{Word, word}};"
        );
        assert_uses(
            &[
                ("parsers", "", &[("src/lib.rs", &parsers)]),
                (
                    "last",
                    "parsers = { path = \"../parsers\" }",
                    &[("src/lib.rs", "pub use parsers::{Word, word};")],
                ),
            ],
            &[
                "[parsers] parsers -> item parsers::word::Word",
                "[parsers] parsers -> item parsers::word::word",
            ],
        );
    }
    let sources = [
        (
            "src/lib.rs",
            "mod word { pub fn word() {} pub struct Word; } use word::word; use word::Word;",
        ),
        (
            "src/main.rs",
            "fn word() {} mod word { pub struct Word; } use word::Word;",
        ),
    ];
    assert_uses(
        &[("last", "", &sources)],
        &[
            "[own] word -> item last::word::word",
            "[own] word -> item last::word::Word",
            "[own] word -> item last::word::Word",
        ],
    );
}

#[test]
fn a_module_alone_is_found_when_nothing_else_has_its_name() {
    let source = "pub use talk::path; pub mod place { pub use talk::path::place; }";
    assert_uses(
        &[
            (
                "talk",
                "",
                &[("src/lib.rs", "pub mod path { pub mod place {} }")],
            ),
            ("sakura", ON_TALK, &[("src/lib.rs", source)]),
            (
                "last",
                "sakura = { path = \"../sakura\" }",
                &[(
                    "src/lib.rs",
                    "use sakura::path; use sakura::place; use sakura::place::place as p;",
                )],
            ),
        ],
        &[
            "[sakura] sakura -> module talk::path",
            "[sakura] sakura -> module sakura::place",
            "[sakura] sakura::place -> module talk::path::place",
        ],
    );
}

#[test]
fn a_crate_can_be_the_item() {
    let sakura = "pub use talk; pub use talk as speech; pub use talk::{self as again};";
    assert_uses(
        &[
            TALK,
            ("sakura", ON_TALK, &[("src/lib.rs", sakura)]),
            (
                "last",
                "sakura = { path = \"../sakura\" }\nid = { path = \"../talk\", package = \"talk\" }",
                &[(
                    "src/lib.rs",
                    "use id as x; use sakura::speech; use sakura::{again::TalkId, talk::TalkId as T};",
                )],
            ),
        ],
        &[
            "[talk]  -> crate talk::talk",
            "[sakura] sakura -> crate talk::talk",
            "[sakura] sakura::again -> item talk::TalkId",
            "[sakura] sakura::talk -> item talk::TalkId",
        ],
    );
}

#[test]
fn a_name_from_outside_keeps_the_path_that_brought_it() {
    let client = "pub use host::protocol; pub use ::std::rc::Rc as Shared; pub use serde;";
    assert_uses(
        &[
            ("client", "", &[("src/lib.rs", client)]),
            (
                "last",
                "client = { path = \"../client\" }",
                &[(
                    "src/lib.rs",
                    "use client::{protocol, protocol::Headers, Shared, serde}; use std::fmt; use windows as w;",
                )],
            ),
        ],
        &[
            "[client] client -> external host::protocol",
            "[client] client::protocol -> external host::protocol::Headers",
            "[client] client -> external std::rc::Rc",
            "[client] client -> external serde::serde",
            "[outside] std -> external std::fmt",
            "[outside]  -> external windows::windows",
        ],
    );
}

#[test]
fn a_type_made_by_a_macro_belongs_to_the_module_that_names_it() {
    let flags = "macro_rules! made { () => { pub struct Fixed; } } made!(); flags! { pub struct Style: u32 { const A = 1; } }";
    assert_uses(
        &[
            (
                "win",
                "",
                &[
                    ("src/lib.rs", "mod flags; pub use flags::{Fixed, Style};"),
                    ("src/flags.rs", flags),
                ],
            ),
            (
                "last",
                "win = { path = \"../win\" }",
                &[(
                    "src/lib.rs",
                    "use win::{Fixed, Style, Style::A, Other}; use Style::B; fn f() { use Fixed::*; } check!(win::go());",
                )],
            ),
        ],
        &[
            "[win] win -> made win::flags::Fixed",
            "[win] win -> made win::flags::Style",
            "[win] win::Style -> inside win::flags::Style",
            "[win] win -> missing win::Other",
            "[win] win::Style -> inside win::flags::Style",
            "[win] win::Fixed -> made win::flags::Fixed",
        ],
    );
}

#[test]
fn an_exported_macro_is_found_at_the_root() {
    let kit = "mod deep { #[macro_export] macro_rules! source { () => {} } macro_rules! hidden { () => {} } pub(crate) use hidden; pub(crate) use source; }";
    let files: &[(&str, &str)] = &[("src/lib.rs", kit)];
    assert_uses(
        &[
            ("kit", "", files),
            (
                "last",
                "kit = { path = \"../kit\" }",
                &[("src/lib.rs", "use kit::source;")],
            ),
        ],
        &["[kit] kit -> item kit::source"],
    );
    assert_uses(
        &[("kit", "", files)],
        &[
            "[own]  -> item kit::deep::hidden",
            "[own]  -> item kit::source",
        ],
    );
}

#[test]
fn a_path_that_goes_on_after_an_item_points_inside_it() {
    let sakura = "pub use talk::Kind; pub use talk::Kind::A;";
    assert_uses(
        &[
            TALK,
            ("sakura", ON_TALK, &[("src/lib.rs", sakura)]),
            (
                "last",
                "sakura = { path = \"../sakura\" }",
                &[(
                    "src/lib.rs",
                    "use sakura::Kind::{B, *}; use sakura::A; use sakura::Kind; use Kind::A as a;",
                )],
            ),
        ],
        &[
            "[sakura] sakura::Kind -> inside talk::Kind",
            "[sakura] sakura::Kind -> item talk::Kind",
            "[sakura] sakura -> inside talk::Kind",
            "[sakura] sakura -> item talk::Kind",
            "[sakura] sakura::Kind -> inside talk::Kind",
        ],
    );
}

#[test]
fn another_package_sees_only_public_names() {
    let sakura = "use talk::TalkId; pub(crate) struct Kind; pub mod shown { fn hidden() {} pub use super::inner::hidden; } mod inner { pub fn hidden() {} pub struct Kind; } pub use inner::Kind;";
    assert_uses(
        &[
            TALK,
            ("sakura", ON_TALK, &[("src/lib.rs", sakura)]),
            (
                "last",
                "sakura = { path = \"../sakura\" }",
                &[(
                    "src/lib.rs",
                    "use sakura::{Kind, TalkId, shown::hidden, inner::Kind as K};",
                )],
            ),
        ],
        &[
            "[sakura] sakura -> item sakura::inner::Kind",
            "[sakura] sakura -> missing sakura::TalkId",
            "[sakura] sakura::shown -> item sakura::inner::hidden",
            "[sakura] sakura::inner -> missing sakura::inner::Kind",
        ],
    );
}

#[test]
fn the_production_name_comes_before_the_test_one() {
    let talk = "#[cfg(test)] pub use fake::TalkId; #[cfg(not(test))] pub use real::TalkId; pub mod fake { pub struct TalkId; } pub mod real { pub struct TalkId; #[cfg(feature = \"test-support\")] pub fn hold() {} }";
    assert_uses(
        &[
            ("talk", "", &[("src/lib.rs", talk)]),
            (
                "last",
                ON_TALK,
                &[("src/lib.rs", "use talk::{TalkId, real::hold};")],
            ),
        ],
        &[
            "[talk] talk -> item talk::real::TalkId",
            "[talk] talk::real -> item talk::real::hold",
        ],
    );
}

#[test]
fn names_that_lead_back_to_themselves_are_missing() {
    let ring = "pub mod a { pub use super::b::Ring; } pub mod b { pub use super::a::Ring; } pub use ring::ring; pub use a::a;";
    assert_uses(
        &[
            ("ring", "", &[("src/lib.rs", ring)]),
            (
                "last",
                "ring = { path = \"../ring\" }",
                &[(
                    "src/lib.rs",
                    "use ring::{a::Ring, b::Ring as B, ring as r}; use super::super::Up;",
                )],
            ),
        ],
        &[
            "[ring] ring::a -> missing ring::a::Ring",
            "[ring] ring::b -> missing ring::b::Ring",
            "[ring] ring -> external ring::ring",
            "[own] super::super -> missing last::super::super::Up",
        ],
    );
}

#[test]
fn a_type_path_finds_the_declaration_or_the_name_outside() {
    let loaded = load(&[
        TALK,
        (
            "sakura",
            ON_TALK,
            &[(
                "src/lib.rs",
                "pub mod seam { pub type Hook = fn(); pub fn Kind() {} } pub use seam::Hook as Call;",
            )],
        ),
        (
            "last",
            "sakura = { path = \"../sakura\" }",
            &[(
                "src/lib.rs",
                "use sakura::Call; use ::std::sync::mpsc::Receiver as End; use made::Made; \
                 mod made { build! { Made } } mod std { pub struct Own; } fn only() {}",
            )],
        ),
    ]);
    let tree = loaded.build().unwrap();
    let resolver = Resolver::new(&tree);
    let last = module(&tree, "last");
    let seam = module(&tree, "sakura::seam");
    let find = |path: &[&'static str]| resolver.named_type(last, path, false);
    let hook = Some(NamedType::Declared(seam, "Hook"));
    assert_eq!(find(&["Call"]), hook);
    assert_eq!(find(&["sakura", "seam", "Hook"]), hook);
    let own = Some(NamedType::Declared(module(&tree, "last::std"), "Own"));
    assert_eq!(find(&["crate", "std", "Own"]), own);
    assert_eq!(find(&["std", "Own"]), own);
    let outside = |name| Some(NamedType::Outside(name));
    assert_eq!(
        resolver.named_type(last, &["std", "Own"], true),
        outside("Own")
    );
    assert_eq!(find(&["End"]), outside("Receiver"));
    assert_eq!(find(&["Vec"]), outside("Vec"));
    assert_eq!(find(&["only"]), outside("only"));
    assert_eq!(find(&["sakura", "none", "Kind"]), outside("Kind"));
    for path in [&["sakura", "seam"][..], &["Made"]] {
        assert_eq!(find(path), None, "{path:?}");
    }
    assert_eq!(resolver.start_of(last, "std"), Start::OwnPackage);
}
