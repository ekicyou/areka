use super::{Module, ModuleTree, build};
use crate::error::SurveyError;
use crate::lib_test_support::{Fixture, manifest};
use crate::source::files::{Sources, read};
use crate::source::items::Vis;
use crate::workspace::{Workspace, load};

pub(super) struct Loaded {
    workspace: Workspace,
    sources: Sources,
}

impl Loaded {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let fixture = Fixture::new(files);
        let workspace = load(fixture.root()).unwrap();
        let sources = read(&workspace).unwrap();
        Self { workspace, sources }
    }

    /// クレート `a` 1 つの見本。パスは `a` のフォルダから書く。
    pub fn single(files: &[(&str, &str)]) -> Self {
        let manifest = manifest("a", "");
        let paths: Vec<String> = files.iter().map(|(p, _)| format!("crates/a/{p}")).collect();
        let mut all = vec![("crates/a/Cargo.toml", manifest.as_str())];
        all.extend(paths.iter().zip(files).map(|(p, (_, text))| (&**p, *text)));
        Self::new(&all)
    }

    pub fn build(&self) -> Result<ModuleTree<'_>, SurveyError> {
        build(&self.workspace, &self.sources)
    }
}

/// `クレート ターゲット 道 = ファイル` の並び。
fn places(tree: &ModuleTree<'_>) -> Vec<String> {
    let place = |module: &Module| {
        let package = &tree.workspace.packages[module.package];
        let target = &package.targets[module.target].name;
        let path = module.path.join("::");
        let file = &tree.files[tree.bodies[module.body].file].source.path;
        format!("{} {target} {path} = {file}", package.name)
    };
    let mut places: Vec<String> = tree.modules.iter().map(place).collect();
    places.sort();
    places
}

/// 根のファイルが `src/lib.rs` だけの木の、根のほかの `道 = ファイル` の並び。
#[track_caller]
fn assert_modules(files: &[(&str, &str)], expected: &[&str]) {
    let loaded = Loaded::single(files);
    let tree = loaded.build().unwrap();
    let places = places(&tree);
    let short: Vec<String> = places
        .iter()
        .map(|p| p.replace("crates/a/", "").replacen("a a ", "", 1))
        .filter(|p| p != " = src/lib.rs")
        .collect();
    assert_eq!(short, expected);
    assert_eq!(tree.unlinked, [""; 0]);
}

/// 根からの名前で引いた最初のモジュール。
fn find<'t>(tree: &'t ModuleTree<'_>, path: &[&str]) -> &'t Module {
    tree.modules.iter().find(|m| m.path == path).unwrap()
}

#[test]
fn files_are_found_beside_the_module_that_declares_them() {
    assert_modules(
        &[
            ("src/lib.rs", "mod x; mod y; mod r#type;"),
            ("src/x.rs", "mod inner;"),
            ("src/x/inner.rs", "mod deep;"),
            ("src/x/inner/deep/mod.rs", "mod last;"),
            ("src/x/inner/deep/last.rs", ""),
            ("src/y/mod.rs", "mod inner;"),
            ("src/y/inner.rs", ""),
            ("src/type.rs", ""),
        ],
        &[
            "type = src/type.rs",
            "x = src/x.rs",
            "x::inner = src/x/inner.rs",
            "x::inner::deep = src/x/inner/deep/mod.rs",
            "x::inner::deep::last = src/x/inner/deep/last.rs",
            "y = src/y/mod.rs",
            "y::inner = src/y/inner.rs",
        ],
    );
}

#[test]
fn a_path_starts_from_the_folder_of_its_file() {
    assert_modules(
        &[
            (
                "src/lib.rs",
                r#"mod x; #[path = "far/away.rs"] mod near; #[path = "far\\child.rs"] mod back;"#,
            ),
            (
                "src/x.rs",
                "#[path = \"x_tests.rs\"] mod tests; #[path = \"./far/../up.rs\"] mod up;",
            ),
            ("src/x_tests.rs", ""),
            ("src/up.rs", ""),
            ("src/far/away.rs", "mod child; mod folder;"),
            ("src/far/child.rs", ""),
            ("src/far/folder/mod.rs", ""),
        ],
        &[
            "back = src/far/child.rs",
            "near = src/far/away.rs",
            "near::child = src/far/child.rs",
            "near::folder = src/far/folder/mod.rs",
            "x = src/x.rs",
            "x::tests = src/x_tests.rs",
            "x::up = src/up.rs",
        ],
    );
}

#[test]
fn inline_modules_add_their_names_to_the_folder() {
    assert_modules(
        &[
            (
                "src/lib.rs",
                "mod x; mod p { mod q { mod r; #[path = \"s_file.rs\"] mod s; } }
                 #[path = \"moved\"] mod t { mod u; }",
            ),
            ("src/p/q/r.rs", ""),
            ("src/p/q/s_file.rs", ""),
            ("src/moved/u.rs", ""),
            (
                "src/x.rs",
                "mod p { mod q; #[path = \"r_file.rs\"] mod r; }",
            ),
            ("src/x/p/q.rs", ""),
            ("src/x/p/r_file.rs", ""),
        ],
        &[
            "p = src/lib.rs",
            "p::q = src/lib.rs",
            "p::q::r = src/p/q/r.rs",
            "p::q::s = src/p/q/s_file.rs",
            "t = src/lib.rs",
            "t::u = src/moved/u.rs",
            "x = src/x.rs",
            "x::p = src/x.rs",
            "x::p::q = src/x/p/q.rs",
            "x::p::r = src/x/p/r_file.rs",
        ],
    );
}

#[test]
fn every_target_has_its_own_tree() {
    let loaded = Loaded::single(&[
        ("src/lib.rs", "mod shared;"),
        ("src/main.rs", "mod shared;"),
        ("src/shared.rs", ""),
        ("src/bin/other.rs", ""),
        ("tests/t/main.rs", "mod common;"),
        ("tests/t/common.rs", ""),
        ("examples/e.rs", ""),
        ("benches/b.rs", ""),
        ("build.rs", ""),
    ]);
    let tree = loaded.build().unwrap();
    assert_eq!(
        places(&tree),
        [
            "a a  = crates/a/src/lib.rs",
            "a a  = crates/a/src/main.rs",
            "a a shared = crates/a/src/shared.rs",
            "a a shared = crates/a/src/shared.rs",
            "a b  = crates/a/benches/b.rs",
            "a build-script-build  = crates/a/build.rs",
            "a e  = crates/a/examples/e.rs",
            "a other  = crates/a/src/bin/other.rs",
            "a t  = crates/a/tests/t/main.rs",
            "a t common = crates/a/tests/t/common.rs",
        ]
    );
}

#[test]
fn parents_and_children_point_at_each_other() {
    let loaded = Loaded::single(&[
        ("src/lib.rs", "pub mod x { pub(crate) mod y; mod z {} }"),
        ("src/x/y.rs", "struct InY;"),
    ]);
    let tree = loaded.build().unwrap();
    for (id, module) in tree.modules.iter().enumerate() {
        for &child in &module.children {
            assert_eq!(tree.modules[child].parent, Some(id));
        }
        match module.parent {
            Some(parent) => assert!(tree.modules[parent].children.contains(&id)),
            None => assert!(module.path.is_empty()),
        }
    }
    let x = find(&tree, &["x"]);
    assert_eq!((x.vis, x.children.len()), (Vis::Public, 2));
    let y = find(&tree, &["x", "y"]);
    assert_eq!(y.vis, Vis::Restricted);
    assert_eq!(tree.bodies[y.body].content.structs[0].name, "InY");
}

#[test]
fn one_file_declared_twice_is_one_module_with_the_wider_visibility() {
    let loaded = Loaded::single(&[
        (
            "src/lib.rs",
            "#[cfg(not(feature = \"open\"))] mod x;
             #[cfg(feature = \"open\")] pub mod x;
             pub(crate) mod y;
             mod y;",
        ),
        ("src/x.rs", ""),
        ("src/y.rs", ""),
    ]);
    let tree = loaded.build().unwrap();
    assert_eq!(tree.modules.len(), 3);
    assert_eq!(find(&tree, &["x"]).vis, Vis::Public);
    assert_eq!(find(&tree, &["y"]).vis, Vis::Restricted);
}

#[test]
fn different_files_of_one_name_are_all_kept_with_production_first() {
    let loaded = Loaded::single(&[
        (
            "src/lib.rs",
            "#[path = \"inner.rs\"] mod x;
             #[cfg(test)] #[path = \"fake.rs\"] mod x;
             #[cfg(windows)] #[path = \"win.rs\"] mod x;
             #[cfg(not(windows))] #[path = \"other.rs\"] mod x;
             #[cfg(target_os = \"none\")] mod x {}",
        ),
        ("src/inner.rs", "#![cfg(test)]"),
        ("src/fake.rs", ""),
        ("src/win.rs", ""),
        ("src/other.rs", ""),
    ]);
    let tree = loaded.build().unwrap();
    let files: Vec<&str> = find(&tree, &[])
        .children
        .iter()
        .map(|&child| {
            assert_eq!(tree.modules[child].path, ["x"]);
            let body = &tree.bodies[tree.modules[child].body];
            tree.files[body.file].source.path.as_str()
        })
        .collect();
    assert_eq!(
        files,
        [
            "crates/a/src/win.rs",
            "crates/a/src/other.rs",
            "crates/a/src/lib.rs",
            "crates/a/src/inner.rs",
            "crates/a/src/fake.rs",
        ]
    );
}

#[test]
fn a_file_that_includes_itself_ends_the_branch() {
    assert_modules(
        &[
            ("src/lib.rs", "mod x;"),
            ("src/x.rs", "mod p { #[path = \"../../y.rs\"] mod y; }"),
            ("src/y.rs", "#[path = \"x.rs\"] mod x;"),
        ],
        &[
            "x = src/x.rs",
            "x::p = src/x.rs",
            "x::p::y = src/y.rs",
            "x::p::y::x = src/x.rs",
        ],
    );
}

#[test]
fn an_exported_macro_is_declared_at_the_root() {
    let loaded = Loaded::single(&[
        ("src/lib.rs", "#[cfg(test)] mod t; mod x { mod y; }"),
        (
            "src/x/y.rs",
            "#[macro_export] macro_rules! open { () => {}; }
             macro_rules! closed { () => {}; }",
        ),
        (
            "src/t.rs",
            "#[macro_export] macro_rules! tested { () => {}; }",
        ),
    ]);
    let tree = loaded.build().unwrap();
    let decls = |path: &[&str]| -> Vec<(&str, Vis, bool)> {
        let decls = tree.bodies[find(&tree, path).body].content.decls.iter();
        decls.map(|d| (&*d.name, d.vis, d.test)).collect()
    };
    let mut root = decls(&[]);
    root.sort_by_key(|decl| decl.0);
    assert_eq!(
        root,
        [("open", Vis::Public, false), ("tested", Vis::Public, true)]
    );
    assert_eq!(decls(&["x", "y"]), [("closed", Vis::Private, false)]);
}

#[test]
fn names_are_indexed_by_crate() {
    let b_manifest = manifest("b-c", "");
    let a_manifest = manifest("a", "");
    let loaded = Loaded::new(&[
        ("crates/a/Cargo.toml", &a_manifest),
        (
            "crates/a/src/lib.rs",
            "pub mod folder { pub struct Deep { field: u8 } }
             type Alias = u8;
             make! { pub struct Made; }
             // InComment
             fn f() { let in_body = \"InString\"; }
             use other::Used;
             #[cfg(test)] mod tests { enum OnlyInTests {} }",
        ),
        ("crates/a/tests/t.rs", "struct InTree;"),
        ("crates/a/src/unlinked.rs", "struct Unlinked;"),
        ("crates/b-c/Cargo.toml", &b_manifest),
        ("crates/b-c/src/lib.rs", "struct InB;"),
    ]);
    let names = loaded.build().unwrap().name_index();
    for name in [
        "folder",
        "Deep",
        "Alias",
        "Made",
        "f",
        "OnlyInTests",
        "InTree",
    ] {
        assert!(names.contains("a", name), "{name}");
    }
    for name in [
        "InComment",
        "InString",
        "in_body",
        "field",
        "Used",
        "Unlinked",
        "InB",
    ] {
        assert!(!names.contains("a", name), "{name}");
    }
    assert!(names.contains("b-c", "InB"));
    assert!(!names.contains("b_c", "InB"));
}
