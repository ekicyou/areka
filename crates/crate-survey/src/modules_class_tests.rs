use super::Class::{Prod, Test};
use super::test_support::Loaded;
use super::{Class, ModuleTree};
use crate::lib_test_support::manifest;

fn classes(tree: &ModuleTree<'_>) -> Vec<(String, Class)> {
    let files = tree.files.iter();
    files.map(|f| (f.source.path.clone(), f.class)).collect()
}

#[track_caller]
fn assert_classes(files: &[(&str, &str)], expected: &[(&str, Class)]) {
    let loaded = Loaded::single(files);
    let expected: Vec<(String, Class)> = expected
        .iter()
        .map(|&(path, class)| (format!("crates/a/{path}"), class))
        .collect();
    assert_eq!(classes(&loaded.build().unwrap()), expected);
}

/// 数える中身の `構造体の名前 = クレート::道` の並び。
fn counted_structs(tree: &ModuleTree<'_>) -> Vec<String> {
    let mut structs = Vec::new();
    for (home, body) in tree.counted() {
        let module = &tree.modules[home];
        let package = &tree.workspace.packages[module.package].name;
        for item in &body.content.structs {
            let path = module.path.join("::");
            structs.push(format!("{} = {package}::{path}", item.name));
        }
    }
    structs.sort();
    structs
}

#[test]
fn a_condition_makes_the_file_and_everything_below_it_test() {
    assert_classes(
        &[
            (
                "src/lib.rs",
                "mod prod; #[cfg(test)] mod tests; mod inside;
                 #[cfg(feature = \"test-support\")] pub mod support;
                 #[cfg(any(test, windows))] mod maybe;
                 #[cfg(test)] mod wrap { mod wrapped; }",
            ),
            ("src/inside.rs", "#![cfg(test)]\nmod below;"),
            ("src/inside/below.rs", ""),
            ("src/maybe.rs", ""),
            (
                "src/prod.rs",
                "#[cfg(test)] #[path = \"prod_tests.rs\"] mod tests;",
            ),
            ("src/prod_tests.rs", ""),
            ("src/support.rs", ""),
            ("src/tests.rs", "mod below;"),
            ("src/tests/below.rs", ""),
            ("src/wrap/wrapped.rs", ""),
        ],
        &[
            ("src/inside.rs", Test),
            ("src/inside/below.rs", Test),
            ("src/lib.rs", Prod),
            ("src/maybe.rs", Prod),
            ("src/prod.rs", Prod),
            ("src/prod_tests.rs", Test),
            ("src/support.rs", Test),
            ("src/tests.rs", Test),
            ("src/tests/below.rs", Test),
            ("src/wrap/wrapped.rs", Test),
        ],
    );
}

#[test]
fn a_file_reached_both_ways_is_production() {
    assert_classes(
        &[
            (
                "src/lib.rs",
                "#[cfg(test)] mod x; #[cfg(windows)] mod x;
                 #[cfg(test)] #[path = \"y.rs\"] mod first; #[path = \"y.rs\"] mod second;
                 #[cfg(test)] mod main_too;",
            ),
            ("src/main.rs", "mod main_too;"),
            ("src/main_too.rs", ""),
            ("src/x.rs", "mod below;"),
            ("src/x/below.rs", ""),
            ("src/y.rs", ""),
        ],
        &[
            ("src/lib.rs", Prod),
            ("src/main.rs", Prod),
            ("src/main_too.rs", Prod),
            ("src/x.rs", Prod),
            ("src/x/below.rs", Prod),
            ("src/y.rs", Prod),
        ],
    );
}

#[test]
fn test_folders_and_their_trees_are_test() {
    assert_classes(
        &[
            ("benches/b.rs", ""),
            ("build.rs", ""),
            (
                "examples/e.rs",
                "#[path = \"../src/only_example.rs\"] mod x;",
            ),
            (
                "src/lib.rs",
                "#[path = \"../tests/common/mod.rs\"] mod common; mod tests { mod inner; }",
            ),
            ("src/only_example.rs", ""),
            ("src/tests/inner.rs", ""),
            ("tests/common/mod.rs", ""),
            ("tests/t.rs", "mod common;"),
        ],
        &[
            ("benches/b.rs", Test),
            ("build.rs", Prod),
            ("examples/e.rs", Test),
            ("src/lib.rs", Prod),
            ("src/only_example.rs", Test),
            ("src/tests/inner.rs", Prod),
            ("tests/common/mod.rs", Test),
            ("tests/t.rs", Test),
        ],
    );
}

#[test]
fn a_file_outside_every_tree_is_listed_and_not_counted() {
    let loaded = Loaded::single(&[
        ("src/lib.rs", "struct A;"),
        ("src/lost.rs", "struct B; mod found { struct C; }"),
        ("tests/data/lost.rs", "struct D;"),
    ]);
    let tree = loaded.build().unwrap();
    let lost = ["crates/a/src/lost.rs", "crates/a/tests/data/lost.rs"];
    assert_eq!(tree.unlinked, lost);
    let files: Vec<Class> = tree.files.iter().map(|f| f.class).collect();
    assert_eq!(files, [Prod, Prod, Test]);
    assert_eq!(counted_structs(&tree), ["A = a::"]);
}

#[test]
fn a_shared_file_is_counted_once_at_its_first_place() {
    let (a, b) = (manifest("a", ""), manifest("b", ""));
    let shared = "struct Shared; mod inner { struct Inner; }";
    let loaded = Loaded::new(&[
        ("crates/a/Cargo.toml", &a),
        (
            "crates/a/src/lib.rs",
            "#[cfg(test)] #[path = \"../../b/src/both.rs\"] mod both; mod z; mod y;",
        ),
        (
            "crates/a/src/y.rs",
            "#[path = \"../../b/src/deep.rs\"] mod deep;",
        ),
        (
            "crates/a/src/z.rs",
            "#[path = \"../../b/src/deep.rs\"] mod deep;",
        ),
        (
            "crates/a/tests/t.rs",
            "#[path = \"../../b/src/tested.rs\"] mod tested;",
        ),
        ("crates/b/Cargo.toml", &b),
        (
            "crates/b/src/lib.rs",
            "mod both; mod deep; #[cfg(test)] mod tested;",
        ),
        ("crates/b/src/both.rs", shared),
        ("crates/b/src/deep.rs", "struct Deep;"),
        ("crates/b/src/tested.rs", "struct Tested;"),
    ]);
    let tree = loaded.build().unwrap();
    assert_eq!(
        counted_structs(&tree),
        [
            "Deep = a::y::deep",
            "Inner = b::both::inner",
            "Shared = b::both",
            "Tested = b::tested",
        ]
    );
}

#[test]
fn the_class_of_an_item_comes_from_its_file_and_its_condition() {
    let loaded = Loaded::single(&[
        (
            "src/lib.rs",
            "struct A; #[cfg(test)] struct B; #[cfg(test)] mod tests { struct C; }",
        ),
        ("tests/t.rs", "struct D;"),
    ]);
    let tree = loaded.build().unwrap();
    let mut classes: Vec<(&str, Class)> = Vec::new();
    for (_, body) in tree.counted() {
        for item in &body.content.structs {
            classes.push((&item.name, tree.class_of(body, item.test)));
        }
    }
    classes.sort();
    assert_eq!(
        classes,
        [("A", Prod), ("B", Test), ("C", Test), ("D", Test)]
    );
}

#[test]
fn crate_names_are_read_even_in_a_file_borrowed_from_another_crate() {
    let (a, b) = (
        manifest("a", "[dependencies]\nc-d = { path = \"../c\" }\n"),
        manifest("b", ""),
    );
    let c = manifest("c-d", "");
    let loaded = Loaded::new(&[
        ("crates/a/Cargo.toml", &a),
        (
            "crates/a/src/lib.rs",
            "#[path = \"../../b/src/lent.rs\"] mod lent;",
        ),
        ("crates/b/Cargo.toml", &b),
        ("crates/b/src/lib.rs", ""),
        ("crates/b/src/lent.rs", "use c_d::X;"),
        ("crates/c/Cargo.toml", &c),
        ("crates/c/src/lib.rs", ""),
    ]);
    let tree = loaded.build().unwrap();
    let heads = tree.bodies.iter().flat_map(|b| &b.content.heads);
    let heads: Vec<&str> = heads.map(|head| head.name.as_str()).collect();
    assert_eq!(heads, ["c_d"]);
}
