use std::collections::BTreeSet;

use super::tests::body;
use super::{ModBody, extract};
use crate::error::SourceReason;
use crate::source::lex::lex;

/// `use` の最後の名前のうち、テストの物。
fn test_uses(source: &str) -> Vec<String> {
    let uses = body(source).uses.into_iter().filter(|u| u.test);
    uses.map(|mut u| u.segments.pop().unwrap()).collect()
}

fn flags(body: &ModBody) -> Vec<(&str, bool)> {
    body.decls.iter().map(|d| (&*d.name, d.test)).collect()
}

#[test]
fn a_condition_covers_only_its_item() {
    let source = "
        #[cfg(test)] fn a() {}
        fn b() {}
        #[cfg(windows)] #[cfg(any(test, feature = \"test-support\"))] struct C;
        #[cfg(not(test))] const D: u8 = 1 << 2;
        #[cfg(test)] const E: u8 = 1 << 2;
        #[cfg(test)] macro_rules! f { () => {}; }
        type G = u8;";
    assert_eq!(
        flags(&body(source)),
        [
            ("a", true),
            ("b", false),
            ("C", true),
            ("D", false),
            ("E", true),
            ("f", true),
            ("G", false),
        ]
    );
}

#[test]
fn a_test_module_covers_its_contents() {
    let body = body(
        "
        #[cfg(test)] mod a { use x::Y; struct S; mod b { fn c() {} } mod d; }
        mod e { #![cfg(test)] struct S; }
        #[cfg(test)] mod f;
        mod g { struct S; }",
    );
    let mods: Vec<(&str, bool)> = body.mods.iter().map(|m| (&*m.name, m.test)).collect();
    assert_eq!(mods, [("a", true), ("e", true), ("f", true), ("g", false)]);

    let inner = |at: usize| body.mods[at].body.as_ref().unwrap();
    assert!(inner(0).test && inner(0).uses[0].test && inner(0).structs[0].test);
    assert!(inner(0).mods.iter().all(|m| m.test));
    assert!(inner(0).mods[0].body.as_ref().unwrap().decls[0].test);
    assert!(inner(1).test && inner(1).structs[0].test);
    assert!(!inner(3).test && !inner(3).structs[0].test);
    assert!(!body.test);
}

#[test]
fn an_inner_condition_covers_the_whole_file() {
    let tested = body("//! doc\n#![allow(x)]\n#![cfg(test)]\nuse a::B;\nstruct S;");
    assert!(tested.test && tested.uses[0].test && tested.structs[0].test);
    let production = body("#![cfg(windows)]\n#![cfg_attr(not(test), x = \"y\")]\nuse a::B;");
    assert!(!production.test && !production.uses[0].test);
}

#[test]
fn a_condition_on_a_field_covers_only_the_field() {
    let source = "
        struct A { #[cfg(test)] a: HashMap<u8, fn()>, b: fn(), #[cfg(windows)] c: fn() }
        struct B(#[cfg(test)] pub HashMap<u8, u8>, fn());";
    let body = body(source);
    let fields = |at: usize| -> Vec<(&str, bool)> {
        let fields = body.structs[at].fields.iter();
        fields.map(|f| (&*f.name, f.test)).collect()
    };
    assert_eq!(fields(0), [("a", true), ("b", false), ("c", false)]);
    assert_eq!(fields(1), [("0", true), ("1", false)]);
}

#[test]
fn a_condition_inside_a_block_covers_one_statement() {
    let source = "
        fn f() {
            #[cfg(test)] use a::A;
            use a::A0;
            #[cfg(test)] { use a::B; }
            { use a::B0; }
            #[cfg(test)] if x { use a::C; } else if y { use a::D; } else { use a::E; }
            { use a::E0; }
            #[cfg(test)] if let S { x } = y { use a::F; }
            { use a::F0; }
            #[cfg(test)] let g = || { use a::G; };
            { use a::G0; }
            #[cfg(test)] fn h() { use a::H; }
            fn h0() { use a::H0; }
            #[cfg(test)] log! { x }
            { use a::I0; }
            #[cfg(test)] call(|| { use a::J; });
            { use a::J0; }
            #[cfg(test)] 'x: for S { a } in b { use a::K; }
            { use a::K0; }
        }
        use a::L0;";
    let tests = test_uses(source);
    assert_eq!(tests, ["A", "B", "C", "D", "E", "F", "G", "H", "J", "K"]);
    assert_eq!(body(source).uses.len(), 20);
}

#[test]
fn a_condition_on_a_match_arm_covers_only_the_arm() {
    let source = "
        fn f() {
            match x {
                #[cfg(test)] A { b } if c => { use a::A; }
                B => { use a::B0; }
                #[cfg(test)] C | D => call(|| { use a::C; }),
                E => { use a::E0; }
                #[cfg(test)] F => match y { _ => { use a::F; } },
                _ => { use a::G0; }
            }
        }";
    assert_eq!(test_uses(source), ["A", "C", "F"]);
}

#[test]
fn a_condition_on_a_method_covers_only_the_method() {
    let source = "
        impl X {
            #[cfg(test)] pub(crate) const fn a() -> [u8; 1] { use a::A; }
            fn b() { use a::B0; }
            #[cfg(test)] const C: u8 = { use a::C; 1 };
            fn d() { use a::D0; }
        }
        #[cfg(test)] impl Y { fn e() { use a::E; } }
        impl Z { fn f() { use a::F0; } }";
    assert_eq!(test_uses(source), ["A", "C", "E"]);
}

#[test]
fn a_condition_on_the_last_value_of_a_group_ends_with_the_group() {
    let source = "
        fn f() { S { a: 1, #[cfg(test)] r#type: || { use a::A; } }; { use a::A0; } }
        fn g() { g(#[cfg(test)] { use a::B; }); { use a::B0; } }";
    assert_eq!(test_uses(source), ["A", "B"]);
}

#[test]
fn conditions_inside_cfg_attr_need_a_certain_outer_condition() {
    let source = "
        #[cfg_attr(not(test), cfg(test))] fn a() {}
        #[cfg_attr(windows, cfg(test))] fn b() {}
        #[cfg_attr(test, cfg(test))] fn c() {}";
    assert_eq!(
        flags(&body(source)),
        [("a", true), ("b", false), ("c", false)]
    );
}

#[test]
fn path_inside_cfg_attr_is_a_fault() {
    for source in [
        "fn a() {}\n\n#[cfg_attr(windows, path = \"w.rs\")]\nmod b;",
        "\nmod a {\n#[cfg_attr(test, allow(x), path = \"t.rs\")] mod b; }",
        "\n\n#[cfg_attr(test, cfg_attr(unix, path = \"t.rs\"))] mod b;",
    ] {
        let fault = extract(&lex(source).unwrap(), &BTreeSet::new()).unwrap_err();
        assert!(
            matches!(fault.reason, SourceReason::PathInCfgAttr),
            "{source}"
        );
        assert_eq!(fault.line, 3, "{source}");
    }
}

#[test]
fn other_uses_of_the_word_path_are_not_faults() {
    let source =
        "#[cfg_attr(windows, serde(path = \"x\"))] struct A; #[serde(path = \"x\")] mod b;";
    assert_eq!(body(source).mods[0].path, None);
}
