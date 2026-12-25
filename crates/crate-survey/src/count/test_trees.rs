//! 持ち主でないクレートにあるテストの木を数える。

use std::collections::{BTreeMap, BTreeSet};

use crate::io::relative_path;
use crate::modules::ModuleTree;
use crate::report::{TestTreeFile, TestTreeRow};
use crate::resolve::{Resolver, Start};
use crate::workspace::Package;

/// テストの木ごとの行。自分のファイルを持たない木は出ない。
pub fn count<'t>(tree: &'t ModuleTree<'t>, resolver: &Resolver<'t>) -> Vec<TestTreeRow> {
    let workspace = tree.workspace;
    let named = named_crates(tree, resolver);
    let mut rows: BTreeMap<(usize, String), TestTreeRow> = BTreeMap::new();
    for (index, file) in tree.files.iter().enumerate() {
        let source = file.source;
        let package = &workspace.packages[source.package];
        let inside = relative_path(&package.dir, &workspace.root.join(&source.path));
        let Some(inside) = inside else {
            continue;
        };
        let Some((folder, owner)) = innermost_tree(&workspace.packages, source.package, &inside)
        else {
            continue;
        };
        let row = rows
            .entry((source.package, folder.to_owned()))
            .or_insert_with(|| TestTreeRow {
                crate_name: package.name.clone(),
                folder: folder.to_owned(),
                owner: owner.to_owned(),
                files: 0,
                lines: 0,
                uses: Vec::new(),
            });
        row.files += 1;
        row.lines += source.text.lines().count() as u64;
        let crates = named.get(&index).into_iter().flatten();
        row.uses.push(TestTreeFile {
            file: source.path.clone(),
            crates: crates.cloned().collect(),
        });
    }
    rows.into_values().collect()
}

/// ファイルごとの、`use` の先頭が指す別のクレート。
fn named_crates<'t>(
    tree: &'t ModuleTree<'t>,
    resolver: &Resolver<'t>,
) -> BTreeMap<usize, BTreeSet<String>> {
    let mut named: BTreeMap<_, BTreeSet<String>> = BTreeMap::new();
    for (module, body) in tree.counted() {
        for item in &body.content.uses {
            if let Start::OtherPackage(name) = resolver.resolve_use(module, item).start {
                named.entry(body.file).or_default().insert(name);
            }
        }
    }
    named
}

/// クレートのフォルダからのパス `inside` を含む、いちばん内側の木のフォルダと持ち主。
fn innermost_tree<'a>(
    packages: &'a [Package],
    host: usize,
    inside: &'a str,
) -> Option<(&'a str, &'a str)> {
    if !inside.starts_with("src/") {
        return None;
    }
    let mut folder = inside.rsplit_once('/')?.0;
    while let Some((above, name)) = folder.rsplit_once('/') {
        if let Some(owner) = owner_of(packages, name)
            && owner != host
        {
            return Some((folder, &packages[owner].name));
        }
        folder = above;
    }
    None
}

/// `<名>_tests` という名前のフォルダが指すクレートの番号。
fn owner_of(packages: &[Package], folder: &str) -> Option<usize> {
    let name = folder
        .strip_suffix("_tests")
        .filter(|name| !name.is_empty())?;
    let same = |package: &str, wanted: &str| package.replace('_', "-") == wanted.replace('_', "-");
    let named = |wanted: &str| packages.iter().position(|p| same(&p.name, wanted));
    named(name).or_else(|| named(&format!("areka-{name}")))
}

#[cfg(test)]
#[path = "test_trees_tests.rs"]
mod tests;
