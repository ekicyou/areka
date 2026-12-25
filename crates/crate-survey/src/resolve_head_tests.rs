use super::test_support::{Crate, assert_uses, load, module};
use super::{Resolver, Start};

const TALK: Crate<'_> = (
    "talk",
    "",
    &[(
        "src/lib.rs",
        "pub mod contract { pub struct TalkId; } pub struct talk; pub fn say() {}",
    )],
);
const ON_TALK: &str = "talk = { path = \"../talk\" }\n";

#[test]
fn a_module_named_like_a_crate_wins_unless_the_path_is_absolute() {
    let source = "pub mod talk { pub fn tick() {} } pub use talk::tick; use ::talk::say; pub mod inner { use talk::say; use crate::talk::tick; }";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[own] talk -> item last::talk::tick",
            "[talk] talk -> item talk::say",
            "[talk] talk -> item talk::say",
            "[own] crate::talk -> item last::talk::tick",
        ],
    );
}

#[test]
fn a_function_named_like_a_crate_does_not_hide_it() {
    let source = "fn talk() {} const other: u32 = 0; use talk::say; pub use talk;";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[talk] talk -> item talk::say",
            "[talk]  -> crate talk::talk",
        ],
    );
}

#[test]
fn a_crate_that_is_not_a_dependency_is_outside() {
    let files: &[(&str, &str)] = &[("src/lib.rs", "use talk::contract::TalkId;")];
    assert_uses(
        &[TALK, ("last", "", files)],
        &["[outside] talk::contract -> external talk::contract::TalkId"],
    );
}

#[test]
fn development_and_build_dependencies_are_known() {
    let deps = "[dev-dependencies]\ntalk = { path = \"../talk\" }\n[build-dependencies]\nkit = { path = \"../kit\" }";
    assert_uses(
        &[
            TALK,
            ("kit", "", &[("src/lib.rs", "pub fn run() {}")]),
            (
                "last",
                deps,
                &[
                    ("src/lib.rs", "#[cfg(test)] use talk::say;"),
                    ("build.rs", "use kit::run;"),
                ],
            ),
        ],
        &[
            "[talk] talk -> item talk::say",
            "[kit] kit -> item kit::run",
        ],
    );
}

#[test]
fn a_head_named_by_a_use_is_replaced_by_its_path() {
    let source = "use talk::contract; use contract::TalkId; use talk::contract as c; use c::TalkId as T; pub use T as U; use say as speak; use talk::say; use std::sync::mpsc; use mpsc::Sender;";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[talk] talk -> module talk::contract",
            "[talk] talk::contract -> item talk::contract::TalkId",
            "[talk] talk -> module talk::contract",
            "[talk] talk::contract -> item talk::contract::TalkId",
            "[talk] talk::contract -> item talk::contract::TalkId",
            "[talk] talk -> item talk::say",
            "[talk] talk -> item talk::say",
            "[outside] std::sync -> external std::sync::mpsc",
            "[outside] std::sync::mpsc -> external std::sync::mpsc::Sender",
        ],
    );
}

#[test]
fn a_use_inside_a_block_does_not_name_anything_for_others() {
    let source = "fn f() { use talk::contract; use contract::TalkId; } use talk::say; fn g() { use say as s; }";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[talk] talk -> module talk::contract",
            "[outside] contract -> external contract::TalkId",
            "[talk] talk -> item talk::say",
            "[talk] talk -> item talk::say",
        ],
    );
}

#[test]
fn a_use_of_a_name_like_its_own_head_does_not_look_at_itself() {
    let source =
        "use talk; use talk::say; mod a { use talk::talk; } mod b { use super::talk::say; }";
    assert_uses(
        &[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])],
        &[
            "[talk]  -> crate talk::talk",
            "[talk] talk -> item talk::say",
            "[talk] talk -> item talk::talk",
            "[own] super::talk -> item talk::say",
        ],
    );
}

#[test]
fn the_own_library_is_known_outside_of_it() {
    let lib = "extern crate self as me; pub mod place { pub fn go() {} } use me::place::go; mod place2 { use me::place; use last::place as p; }";
    let sources = [
        ("src/lib.rs", lib),
        (
            "src/main.rs",
            "use last::place::go; mod place {} use crate::place;",
        ),
        ("tests/run.rs", "use last::place::{go}; use me::place;"),
    ];
    assert_uses(
        &[("last", "", &sources)],
        &[
            "[own] me::place -> item last::place::go",
            "[own] me -> module last::place",
            "[outside] last -> external last::place",
            "[own] last::place -> item last::place::go",
            "[own] crate -> module last::place",
            "[own] last::place -> item last::place::go",
            "[outside] me -> external me::place",
        ],
    );
}

#[test]
fn a_name_in_code_points_to_the_crate_or_to_a_module() {
    let source = "use talk::contract; fn talk() {} mod own { mod talk {} fn f() { talk::x(); } } mod child { use super::*; }";
    let loaded = load(&[TALK, ("last", ON_TALK, &[("src/lib.rs", source)])]);
    let tree = loaded.build().unwrap();
    let resolver = Resolver::new(&tree);
    let start = |path, name| resolver.start_of(module(&tree, path), name);
    let talk = || Start::OtherPackage("talk".to_owned());
    assert_eq!(start("last", "talk"), talk());
    assert_eq!(start("last", "contract"), talk());
    assert_eq!(start("last::child", "talk"), talk());
    assert_eq!(start("last::own", "talk"), Start::OwnPackage);
    assert_eq!(start("last", "serde"), Start::OutsideWorkspace);
}

#[test]
fn a_use_of_a_name_like_its_own_head_gives_the_same_answer_after_others_used_the_name() {
    let talk = "pub mod talk { pub struct Deep; }";
    let source =
        "use self::talk::Deep; pub use talk::talk; pub mod z { pub use super::talk::Deep; }";
    assert_uses(
        &[
            ("talk", "", &[("src/lib.rs", talk)]),
            ("last", ON_TALK, &[("src/lib.rs", source)]),
        ],
        &[
            "[own] self::talk -> item talk::talk::Deep",
            "[talk] talk -> module talk::talk",
            "[own] super::talk -> item talk::talk::Deep",
        ],
    );
}

#[test]
fn a_crate_named_by_a_use_of_another_crate_keeps_that_crate_on_the_route() {
    let source = "use sakura::talk; use talk::say; use sakura::talk as t; use t::say as s;";
    assert_uses(
        &[
            TALK,
            ("sakura", ON_TALK, &[("src/lib.rs", "pub use talk;")]),
            (
                "last",
                "sakura = { path = \"../sakura\" }\ntalk = { path = \"../talk\" }",
                &[("src/lib.rs", source)],
            ),
        ],
        &[
            "[sakura] sakura -> crate talk::talk",
            "[sakura] sakura::talk -> item talk::say",
            "[sakura] sakura -> crate talk::talk",
            "[sakura] sakura::talk -> item talk::say",
        ],
    );
}

#[test]
fn heads_that_name_each_other_are_not_taken_for_outside_crates() {
    let source = "use b::X as a; use a::Y as b;";
    assert_uses(
        &[("last", "", &[("src/lib.rs", source)])],
        &[
            "[own] b -> missing last::a::Y::X",
            "[own] a -> missing last::b::X::Y",
        ],
    );
}

#[test]
fn a_function_or_macro_renamed_by_one_name_does_not_hide_a_crate_or_module() {
    let source = "mod a { fn speak() {} use speak as talk; use talk::TalkId; }
        mod c { macro_rules! mk { () => {} } use mk as talk; use talk::TalkId; }
        pub mod g { pub use talk::*; pub fn say() {} pub use say as path; }
        mod h { use crate::g::path::Place; }";
    let talk = "pub struct TalkId; pub mod path { pub struct Place; }";
    assert_uses(
        &[
            ("talk", "", &[("src/lib.rs", talk)]),
            ("last", ON_TALK, &[("src/lib.rs", source)]),
        ],
        &[
            "[own]  -> item last::a::speak",
            "[talk] talk -> item talk::TalkId",
            "[own]  -> item last::c::mk",
            "[talk] talk -> item talk::TalkId",
            "[talk] talk -> crate talk::talk",
            "[own]  -> item last::g::say",
            "[own] crate::g::path -> item talk::path::Place",
        ],
    );
}
