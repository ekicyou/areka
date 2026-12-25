use std::collections::BTreeSet;

use super::DeclKind::{Macro, Type, Value};
use super::Vis::{Private, Public, Restricted};
use super::{DeclKind, ModBody, StructDecl, Vis, extract};
use crate::source::lex::lex;

pub(super) fn body(source: &str) -> ModBody {
    extract(&lex(source).unwrap(), &BTreeSet::new()).unwrap()
}

fn decls(source: &str) -> Vec<(String, DeclKind, Vis)> {
    let decls = body(source).decls.into_iter();
    decls.map(|d| (d.name, d.kind, d.vis)).collect()
}

fn names(source: &str) -> Vec<String> {
    decls(source).into_iter().map(|(name, ..)| name).collect()
}

fn only_struct(source: &str) -> StructDecl {
    let mut structs = body(source).structs;
    assert_eq!(structs.len(), 1, "{source}");
    structs.remove(0)
}

/// フィールドの名前と、型の字句を空白でつないだ物。
fn fields(source: &str) -> Vec<(String, String)> {
    let tokens = lex(source).unwrap();
    let text = |range: std::ops::Range<usize>| {
        let texts: Vec<&str> = tokens[range].iter().map(|t| t.text).collect();
        texts.join(" ")
    };
    let fields = only_struct(source).fields.into_iter();
    fields.map(|f| (f.name, text(f.ty))).collect()
}

#[track_caller]
fn assert_fields(source: &str, expected: &[(&str, &str)]) {
    let fields = fields(source);
    let fields: Vec<(&str, &str)> = fields.iter().map(|(n, t)| (&**n, &**t)).collect();
    assert_eq!(fields, expected, "{source}");
}

#[test]
fn every_kind_of_declaration_is_read() {
    let source = "
        pub struct A;
        pub(crate) enum B { X, Y { z: u8 } }
        union C { x: u8 }
        pub trait D: Send { fn inner(&self); }
        pub unsafe auto trait E {}
        pub(in crate::x) type F = u8;
        pub fn g() {}
        const H: u8 = 1;
        pub static mut I: u8 = 1;
        static J: [u8; 2] = [1, 2];
        macro_rules! k { () => {}; }";
    let expected = [
        ("A", Type, Public),
        ("B", Type, Restricted),
        ("C", Type, Private),
        ("D", Type, Public),
        ("E", Type, Public),
        ("F", Type, Restricted),
        ("g", Value, Public),
        ("H", Value, Private),
        ("I", Value, Public),
        ("J", Value, Private),
        ("k", Macro, Private),
    ];
    assert_eq!(
        decls(source),
        expected.map(|(name, kind, vis)| (name.to_owned(), kind, vis))
    );
}

#[test]
fn function_modifiers_do_not_hide_the_name() {
    let source = r#"
        const fn a() {}
        async fn b() {}
        unsafe fn c() {}
        extern "C" fn d() {}
        pub const unsafe extern "system" fn e() {}
        extern fn f() {}
        unsafe impl Send for X {}
        fn last() {}"#;
    assert_eq!(names(source), ["a", "b", "c", "d", "e", "f", "last"]);
}

#[test]
fn foreign_items_belong_to_the_module() {
    let source = r#"
        unsafe extern "C" {
            #![allow(unused)]
            pub fn a(x: u8) -> u8;
            pub safe static B: u8;
            type C;
        }
        extern { fn d(); }
        fn last() {}"#;
    assert_eq!(names(source), ["a", "B", "C", "d", "last"]);
}

#[test]
fn a_shift_operator_does_not_hide_later_declarations() {
    let source = "
        const LIMIT: usize = 1 << 20;
        struct A { x: u8 }
        static MASK: u8 = 1 >> 2;
        const LESS: bool = 1 < 2;
        type B = [u8; 1 << 4];
        use a::b;
        mod c;";
    let body = body(source);
    let names: Vec<&str> = body.decls.iter().map(|d| &*d.name).collect();
    assert_eq!(names, ["LIMIT", "A", "MASK", "LESS", "B"]);
    assert_eq!(body.uses.len(), 1);
    assert_eq!(body.mods.len(), 1);
}

#[test]
fn braces_and_semicolons_inside_an_item_do_not_end_it() {
    let source = "
        const A: S = S { x: 1 };
        static B: fn() = || { a(); b(); };
        const _: () = { assert!(true); };
        fn c<const N: usize = { 1 }>(x: [u8; { 1; 2 }]) -> T<{ N }> where T<{ 1 }>: X { d(); }
        impl<const N: usize> T<{ N }> { fn inner() {} }
        enum E<T: X<Y = u8>> where T: Fn(u8) -> u8 { V(T) }
        fn last();";
    assert_eq!(names(source), ["A", "B", "c", "E", "last"]);
}

#[test]
fn text_in_comments_and_strings_declares_nothing() {
    let body = body(
        "// pub use a::B;\n/* struct C; */\nconst D: &str = \"; pub use a::B; struct C {\";\nfn e() {}",
    );
    assert_eq!(body.decls.len(), 2);
    assert!(body.uses.is_empty() && body.structs.is_empty());
}

#[test]
fn named_fields_keep_their_whole_type() {
    let source = "
        pub struct S<'a, T: X<Y = u8>, const N: usize = { 1 }>
        where
            T: Fn(u8) -> u8,
        {
            /// doc
            #[serde(default)]
            pub a: HashMap<String, Vec<fn(u8, u8) -> u8>>,
            pub(crate) b: Option<Box<dyn Fn(A) -> B + Send>>,
            c: [u8; 1 << 2],
            r#type: for<'x> fn(&'x u8)
        }";
    assert_fields(
        source,
        &[
            ("a", "HashMap < String , Vec < fn ( u8 , u8 ) -> u8 > >"),
            ("b", "Option < Box < dyn Fn ( A ) -> B + Send > >"),
            ("c", "[ u8 ; 1 < < 2 ]"),
            ("type", "for < 'x > fn ( & 'x u8 )"),
        ],
    );
    assert_eq!(only_struct(source).line, 2);
}

#[test]
fn unnamed_fields_are_numbered() {
    assert_fields(
        "pub(crate) struct S(pub fn(), pub(crate) Option<fn(A, B)>, #[x] pub (A, B), C,);",
        &[
            ("0", "fn ( )"),
            ("1", "Option < fn ( A , B ) >"),
            ("2", "( A , B )"),
            ("3", "C"),
        ],
    );
    assert_fields("struct S<T>(T) where T: Fn(u8);", &[("0", "T")]);
    assert_fields(
        "struct S(pub (crate::A, B));",
        &[("0", "( crate :: A , B )")],
    );
}

#[test]
fn structs_without_fields_are_read() {
    for source in ["struct S;", "struct S {}", "struct S();", "struct S<T>;"] {
        assert_fields(source, &[]);
    }
}

#[test]
fn derives_of_resource_are_read_by_the_last_name() {
    for source in [
        "#[derive(Resource)] struct S;",
        "#[derive(Clone, bevy_ecs::prelude::Resource, Default)] struct S;",
        "#[derive(Clone)] #[derive(Resource,)] #[x] pub struct S;",
        "#[cfg_attr(feature = \"x\", derive(Clone, Resource))] struct S;",
        "#[cfg_attr(windows, cfg_attr(not(test), derive(Resource)))] struct S;",
    ] {
        assert!(only_struct(source).resource, "{source}");
    }
    for source in [
        "struct S;",
        "#[derive(ResourceLike, Resource::Other)] struct S;",
        "#[doc = \"derive(Resource)\"] struct S;",
        "#[cfg_attr(test, derive(Resource))] struct S;",
        "#[cfg_attr(windows, cfg_attr(test, derive(Resource)))] struct S;",
    ] {
        assert!(!only_struct(source).resource, "{source}");
    }
}

#[test]
fn implementations_of_resource_keep_the_type_path() {
    let source = "
        impl Resource for A {}
        impl bevy_ecs::prelude::Resource for b::C {}
        unsafe impl<T: X<Y = u8>> Resource for D<T> where T: Send {}
        impl Resource for self::e::F<u8> {}
        impl !Resource for G {}
        impl Clone for H {}
        impl Resource { fn i() {} }
        impl From<Resource> for J {}
        #[cfg(test)]
        impl Resource for K {}";
    let expected: [&[&str]; 4] = [&["A"], &["b", "C"], &["D"], &["self", "e", "F"]];
    assert_eq!(body(source).resource_impls, expected);
}

#[test]
fn type_aliases_keep_parameters_and_the_type() {
    let source = "
        type A = fn(u8);
        pub type B<'a, T, U: X<Y = u8> = u8, const N: usize = 1> = Box<dyn Fn(&'a T, U) + 'a>;";
    let tokens = lex(source).unwrap();
    let aliases = body(source).aliases;
    let read: Vec<(&str, Vec<&str>, String, u32)> = aliases
        .iter()
        .map(|alias| {
            let params = alias.params.iter().map(|name| &**name).collect();
            let ty: Vec<&str> = tokens[alias.ty.clone()].iter().map(|t| t.text).collect();
            (&*alias.name, params, ty.join(" "), alias.line)
        })
        .collect();
    assert_eq!(
        read,
        [
            ("A", vec![], "fn ( u8 )".to_owned(), 2),
            (
                "B",
                vec!["T", "U", "N"],
                "Box < dyn Fn ( & 'a T , U ) + 'a >".to_owned(),
                3
            ),
        ]
    );
}

#[test]
fn modules_are_files_or_nested_bodies() {
    let source = "
        pub mod a;
        #[path = \"other/b.rs\"]
        mod b;
        pub(crate) mod c {
            use x::Y;
            pub mod d { struct E; }
            mod f;
        }
        fn last() {}";
    let body = body(source);
    let mods: Vec<_> = body
        .mods
        .iter()
        .map(|m| (&*m.name, m.vis, m.line, m.path.as_deref(), m.body.is_some()))
        .collect();
    assert_eq!(
        mods,
        [
            ("a", Public, 2, None, false),
            ("b", Private, 4, Some("other/b.rs"), false),
            ("c", Restricted, 5, None, true),
        ]
    );
    let c = body.mods[2].body.as_ref().unwrap();
    assert_eq!(c.uses.len(), 1);
    let nested: Vec<&str> = c.mods.iter().map(|m| &*m.name).collect();
    assert_eq!(nested, ["d", "f"]);
    assert_eq!(c.mods[0].body.as_ref().unwrap().structs[0].name, "E");
    assert!(body.uses.is_empty() && body.structs.is_empty());
    assert_eq!(body.decls.len(), 1);
}

#[test]
fn names_inside_item_macros_are_collected() {
    let source = "
        make_id! { pub struct TalkId; use a::B; }
        x::y::define!(Other);
        macro_rules! make { ($n:ident) => { struct Made; }; }
        fn f() { local!(Hidden); }
        fn last() {}";
    let body = body(source);
    for name in ["TalkId", "Other", "Made"] {
        assert!(body.macro_names.contains(name), "{name}");
    }
    for name in ["make_id", "define", "make", "Hidden"] {
        assert!(!body.macro_names.contains(name), "{name}");
    }
    assert!(body.uses.is_empty() && body.structs.is_empty());
    let names: Vec<&str> = body.decls.iter().map(|d| &*d.name).collect();
    assert_eq!(names, ["make", "f", "last"]);
}

#[test]
fn exported_macros_are_public_declarations() {
    let source = "
        #[macro_export]
        macro_rules! a { () => {}; }
        #[macro_export(local_inner_macros)]
        macro_rules! b { () => {} }
        macro_rules! c ( () => {} );
        fn last() {}";
    assert_eq!(
        decls(source),
        [
            ("a".to_owned(), Macro, Public),
            ("b".to_owned(), Macro, Public),
            ("c".to_owned(), Macro, Private),
            ("last".to_owned(), Value, Private),
        ]
    );
}

#[test]
fn extern_crates_keep_name_and_alias() {
    let source = "extern crate self as me; pub extern crate a; #[macro_use] extern crate b as _;";
    let externs = body(source).externs;
    let read: Vec<_> = externs
        .iter()
        .map(|e| (&*e.name, e.alias.as_deref()))
        .collect();
    assert_eq!(read, [("self", Some("me")), ("a", None), ("b", Some("_"))]);
}

#[test]
fn source_ending_after_extern_does_not_panic() {
    assert!(body("fn a() {} extern").externs.is_empty());
}
