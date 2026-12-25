use super::Resolver;
use super::test_support::{Crate, assert_uses, item, load, module};

const TALK: Crate<'_> = (
    "talk",
    "",
    &[(
        "src/lib.rs",
        "pub struct TalkId; pub(crate) struct Hidden; pub mod path { pub struct Place; } pub enum Kind { A }",
    )],
);
const ON_TALK: &str = "talk = { path = \"../talk\" }\n";
const ON_SAKURA: &str = "sakura = { path = \"../sakura\" }\n";

/// 見本の `sakura` の中身と、それを引く `use` の結果。
#[track_caller]
fn assert_through(sakura: &str, uses: &str, expected: &[&str]) {
    assert_uses(
        &[
            TALK,
            ("sakura", ON_TALK, &[("src/lib.rs", sakura)]),
            ("last", ON_SAKURA, &[("src/lib.rs", uses)]),
        ],
        expected,
    );
}

#[test]
fn a_glob_relays_an_own_module_and_another_crate() {
    assert_through(
        "mod contract { pub use talk::*; pub struct Own; } pub use contract::*;",
        "use sakura::{TalkId, Own, path, path::Place, *};",
        &[
            "[sakura] sakura -> item talk::TalkId",
            "[sakura] sakura -> item sakura::contract::Own",
            "[sakura] sakura -> module talk::path",
            "[sakura] sakura::path -> item talk::path::Place",
            "[sakura] sakura -> crate sakura::sakura",
        ],
    );
}

#[test]
fn a_named_use_comes_before_a_glob() {
    assert_through(
        "pub use talk::*; pub use own::TalkId; mod own { pub struct TalkId; }",
        "use sakura::TalkId;",
        &["[sakura] sakura -> item sakura::own::TalkId"],
    );
}

#[test]
fn a_glob_of_an_outside_crate_does_not_hide_a_dependency() {
    let source = "use bevy::prelude::*; use talk::TalkId; use path::Place; use talk::*;";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[outside] bevy::prelude -> external bevy::prelude",
            "[talk] talk -> item talk::TalkId",
            "[talk] talk::path -> item talk::path::Place",
            "[talk] talk -> crate talk::talk",
        ],
    );
}

#[test]
fn a_missing_name_is_undecided_only_when_a_glob_leaves_the_crate() {
    let missing = &["[sakura] sakura -> missing sakura::Gone"][..];
    let undecided = &["[sakura] sakura -> undecided"][..];
    for (sakura, expected) in [
        ("pub struct Other;", missing),
        ("mod own { pub struct Other; } pub use own::*;", missing),
        ("use bevy::prelude::*;", missing),
        ("pub use bevy::prelude::*;", undecided),
        ("pub use talk::*;", undecided),
        ("mod own { pub use bevy::*; } pub use own::*;", undecided),
        ("mod own { pub use bevy::*; } pub use own::Gone;", undecided),
        (
            "pub use own::Gone; mod own {} pub use bevy::*;",
            &["[sakura] sakura -> missing sakura::own::Gone"],
        ),
    ] {
        assert_through(sakura, "use sakura::Gone;", expected);
    }
    assert_through(
        "pub mod own { pub use bevy::*; }",
        "use sakura::{own::Gone, own::deep::Gone as G, lost::deep::Gone as L};",
        &[
            "[sakura] sakura::own -> undecided",
            "[sakura] sakura::own::deep -> undecided",
            "[sakura] sakura::lost::deep -> missing sakura::lost::deep::Gone",
        ],
    );
}

#[test]
fn globs_that_lead_back_to_each_other_end() {
    assert_through(
        "pub mod a { pub use super::b::*; pub use super::*; pub struct InA; } pub mod b { pub use super::a::*; pub struct InB; } pub use a::*;",
        "use sakura::{InA, InB, a::InB as B, b::a::b::InA as A, Gone};",
        &[
            "[sakura] sakura -> item sakura::a::InA",
            "[sakura] sakura -> item sakura::b::InB",
            "[sakura] sakura::a -> item sakura::b::InB",
            "[sakura] sakura::b::a::b -> item sakura::a::InA",
            "[sakura] sakura -> missing sakura::Gone",
        ],
    );
}

#[test]
fn a_glob_can_start_from_a_name_another_glob_brings() {
    let source =
        "use path::*; use talk::*; mod child { use super::Place; use super::*; use talk::TalkId; }";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[talk] talk::path -> module talk::path",
            "[talk] talk -> crate talk::talk",
            "[own] super -> item talk::path::Place",
            "[own] super -> crate last::last",
            "[talk] talk -> item talk::TalkId",
        ],
    );
}

#[test]
fn a_glob_gives_a_child_the_private_names_of_its_parent() {
    let source = "struct Secret; use talk::TalkId; mod common { pub(super) use super::*; } mod other { use super::common::{Secret, TalkId}; use super::common::*; }";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[talk] talk -> item talk::TalkId",
            "[own] super -> crate last::last",
            "[own] super::common -> item last::Secret",
            "[own] super::common -> item talk::TalkId",
            "[own] super::common -> module last::common",
        ],
    );
}

#[test]
fn a_glob_shows_another_package_only_public_names() {
    assert_through(
        "pub use inner::*; mod inner { pub(crate) struct Kind; use super::secret::Low; } mod secret { pub struct Low; pub struct Kind; } pub use secret::*;",
        "use sakura::{Kind, Low};",
        &[
            "[sakura] sakura -> item sakura::secret::Kind",
            "[sakura] sakura -> item sakura::secret::Low",
        ],
    );
}

#[test]
fn a_glob_opens_into_the_public_items_of_its_module() {
    let sakura = "pub mod contract { pub use talk::*; pub use talk::Kind::A; pub use bevy::World; pub use made::Made; pub fn path() {} fn hidden() {} pub(crate) use talk::TalkId as Secret; use talk::path::Place; pub use super::*; } mod made { make!(Made); } pub trait Say {} pub use talk::TalkId as _;";
    let loaded = load(&[
        TALK,
        ("sakura", ON_TALK, &[("src/lib.rs", sakura)]),
        (
            "last",
            ON_SAKURA,
            &[(
                "src/lib.rs",
                "pub use sakura::contract::*; pub use sakura::contract::Kind::*;",
            )],
        ),
    ]);
    let tree = loaded.build().unwrap();
    let resolver = Resolver::new(&tree);
    let last = module(&tree, "last");
    let uses = &tree.bodies[tree.modules[last].body].content.uses;
    let open = |at: usize| -> Vec<String> {
        let items = resolver.glob_items(last, &uses[at]);
        items.iter().map(|(id, kind)| item(id, *kind)).collect()
    };
    assert_eq!(
        open(0),
        [
            "external bevy::World",
            "item sakura::Say",
            "module sakura::contract",
            "item sakura::contract::path",
            "made sakura::made::Made",
            "item talk::Kind",
            "item talk::TalkId",
            "module talk::path",
        ]
    );
    assert_eq!(open(1), [""; 0]);
}

#[test]
fn a_use_that_names_its_own_head_finds_it_through_a_glob() {
    let sakura = "pub mod y { pub use ::talk::*; pub use path; pub use path::Place; }";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", sakura)])],
        &[
            "[talk] talk -> crate talk::talk",
            "[talk] talk -> module talk::path",
            "[talk] talk::path -> item talk::path::Place",
        ],
    );
    assert_through(
        sakura,
        "use sakura::y::{Place, path};",
        &[
            "[sakura] sakura::y -> item talk::path::Place",
            "[sakura] sakura::y -> module talk::path",
        ],
    );
    let own =
        "pub enum Kind { A, B } mod child { use super::*; use talk::*; use Kind; use Kind::B; }";
    assert_uses(
        &[
            ("talk", "", &[("src/lib.rs", "pub struct TalkId;")]),
            ("last", ON_TALK, &[("src/lib.rs", own)]),
        ],
        &[
            "[own] super -> crate last::last",
            "[talk] talk -> crate talk::talk",
            "[own] super -> item last::Kind",
            "[own] super::Kind -> inside last::Kind",
        ],
    );
}
