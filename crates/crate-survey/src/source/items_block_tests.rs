use super::tests::body;
use super::{ModBody, Vis};

/// 道と、ブロックの中か、テストか。
fn uses(body: &ModBody) -> Vec<(String, bool, bool)> {
    let uses = body.uses.iter();
    uses.map(|u| (u.segments.join("::"), u.in_block, u.test))
        .collect()
}

#[track_caller]
fn assert_uses(source: &str, expected: &[(&str, bool, bool)]) {
    let uses = uses(&body(source));
    let uses: Vec<(&str, bool, bool)> = uses.iter().map(|(p, b, t)| (&**p, *b, *t)).collect();
    assert_eq!(uses, expected, "{source}");
}

#[test]
fn module_level_uses_keep_visibility_and_order() {
    let body = body("pub use a::{B, c::*};\npub(crate) use d as e;\nuse ::f::G;");
    let read: Vec<_> = body
        .uses
        .iter()
        .map(|u| (u.vis, u.absolute, u.glob, u.alias.as_deref(), u.line))
        .collect();
    assert_eq!(
        read,
        [
            (Vis::Public, false, false, None, 1),
            (Vis::Public, false, true, None, 1),
            (Vis::Restricted, false, false, Some("e"), 2),
            (Vis::Private, true, false, None, 3),
        ]
    );
    assert!(body.uses.iter().all(|u| !u.in_block && !u.test));
}

#[test]
fn uses_inside_any_block_are_marked() {
    assert_uses(
        "
        fn f() { use a::A; { use a::B; } let g = || { use a::C; }; }
        impl X { fn m() { use a::D; } }
        trait T { fn m() { use a::E; } }
        const _: () = { use a::F; };
        use a::Last;",
        &[
            ("a::A", true, false),
            ("a::B", true, false),
            ("a::C", true, false),
            ("a::D", true, false),
            ("a::E", true, false),
            ("a::F", true, false),
            ("a::Last", false, false),
        ],
    );
}

#[test]
fn declarations_inside_a_block_are_not_the_modules() {
    let body = body("fn f() { struct A(fn()); mod b { use c::D; } fn e() {} type G = u8; }");
    let decls: Vec<&str> = body.decls.iter().map(|d| &*d.name).collect();
    assert_eq!(decls, ["f"]);
    assert!(body.structs.is_empty() && body.mods.is_empty() && body.aliases.is_empty());
    assert_eq!(uses(&body), [("c::D".to_owned(), true, false)]);
}

#[test]
fn precise_capturing_is_not_a_use() {
    assert_uses(
        "fn f<'a, T>(x: &'a T) -> impl X + use<'a, T> { x } use a::B;",
        &[("a::B", false, false)],
    );
}

#[test]
fn uses_inside_macro_arguments_are_not_uses() {
    assert_uses(
        "
        macro_rules! m { () => { use a::A; }; }
        m! { use a::B; }
        fn f() { x::m!(use a::C;); m![use a::D;]; if !(y) { use a::E; } }
        use a::F;",
        &[("a::E", true, false), ("a::F", false, false)],
    );
}
