//! 見本のクレートの `use` をたどった結果を、1 件 1 行の文にする部品。

use super::{Definition, ItemId, Resolver, Start, Target};
use crate::lib_test_support::manifest;
use crate::modules::test_support::Loaded;
use crate::modules::{ModuleId, ModuleTree};

/// 見本のクレート 1 つ。名前、依存の表の文、クレートのフォルダからのファイル。
pub type Crate<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

pub fn load(crates: &[Crate<'_>]) -> Loaded {
    let mut files: Vec<(String, String)> = Vec::new();
    for (name, deps, sources) in crates {
        let folder = format!("crates/{name}");
        let deps = format!("[dependencies]\n{deps}");
        files.push((format!("{folder}/Cargo.toml"), manifest(name, &deps)));
        for (path, text) in *sources {
            files.push((format!("{folder}/{path}"), text.to_string()));
        }
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (&**p, &**t)).collect();
    Loaded::new(&files)
}

/// 最後のクレートの `use` を書いた順に並べる。形は `[先頭] 道 -> 着いた物`。
pub fn uses_of_last(crates: &[Crate<'_>]) -> Vec<String> {
    let loaded = load(crates);
    let tree = loaded.build().unwrap();
    let resolver = Resolver::new(&tree);
    let last = crates.last().unwrap().0;
    let in_last = |&id: &ModuleId| package(&tree, id) == last;
    let ids = (0..tree.modules.len()).filter(in_last);
    ids.flat_map(|id| {
        let uses = &tree.bodies[tree.modules[id].body].content.uses;
        uses.iter().map(move |item| (id, item))
    })
    .map(|(id, item)| {
        let found = resolver.resolve_use(id, item);
        let start = match found.start {
            Start::OwnPackage => "own".to_owned(),
            Start::OtherPackage(name) => name,
            Start::OutsideWorkspace => "outside".to_owned(),
        };
        let route = found.route.join("::");
        format!("[{start}] {route} -> {}", target(&found.target))
    })
    .collect()
}

#[track_caller]
pub fn assert_uses(crates: &[Crate<'_>], expected: &[&str]) {
    assert_eq!(uses_of_last(crates), expected);
}

/// `クレート::道` のモジュール。
pub fn module(tree: &ModuleTree<'_>, path: &str) -> ModuleId {
    let found = tree.modules.iter().enumerate().find(|(id, module)| {
        let mut names = vec![package(tree, *id)];
        names.extend(module.path.iter().map(String::as_str));
        names.join("::") == path
    });
    found.unwrap().0
}

fn package<'t>(tree: &'t ModuleTree<'_>, id: ModuleId) -> &'t str {
    &tree.workspace.packages[tree.modules[id].package].name
}

fn target(target: &Target) -> String {
    match target {
        Target::Item { id, definition } => item(id, *definition),
        Target::Associated(id) => format!("inside {}", name(id)),
        Target::Undecided => "undecided".to_owned(),
    }
}

pub fn item(id: &ItemId, definition: Definition) -> String {
    let kind = match definition {
        Definition::Declared => "item",
        Definition::Module => "module",
        Definition::Crate => "crate",
        Definition::MacroMade => "made",
        Definition::NotFound => "missing",
        Definition::External => "external",
    };
    format!("{kind} {}", name(id))
}

fn name(id: &ItemId) -> String {
    let mut names = vec![id.owner.as_str()];
    names.extend(id.module.iter().map(String::as_str));
    names.push(&id.name);
    names.join("::")
}
