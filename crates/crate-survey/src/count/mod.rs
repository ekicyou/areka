//! 構成の数を種類ごとに数え、1 つの結果に集める。

pub mod deps;
pub mod entries;
pub mod hooks;
pub mod src_root;
pub mod test_trees;

use crate::error::SurveyError;
use crate::modules::ModuleTree;
use crate::report::{CrateRow, FORMAT_VERSION, ItemRow, Report, Totals};
use crate::resolve::Resolver;

/// 5 種類の数を全部数える。一覧は並べ替え済みで、`diff` は無い。
pub fn count<'t>(tree: &'t ModuleTree<'t>, resolver: &Resolver<'t>) -> Result<Report, SurveyError> {
    let deps = deps::count(tree, resolver)?;
    let entries = entries::count(tree, resolver);
    let hooks = hooks::count(tree, resolver);
    let test_trees = test_trees::count(tree, resolver);
    let src_root = src_root::count(tree);

    let crates: Vec<CrateRow> = (tree.workspace.packages.iter())
        .zip(deps.crates)
        .zip(entries.crate_reexports)
        .zip(hooks.crate_hooks)
        .zip(src_root)
        .map(|((((package, deps), reexports), hooks), src)| CrateRow {
            name: package.name.clone(),
            dep_level: deps.dep_level,
            internal_deps: deps.internal_deps,
            redundant_deps: deps.redundant_deps,
            other_deps: deps.other_deps,
            feature_links: deps.feature_links,
            reexports,
            hooks,
            src_root: src.src_root,
            prefix_groups: src.prefix_groups,
        })
        .collect();

    let sum = |number: fn(&CrateRow) -> u64| crates.iter().map(number).sum();
    let levels = crates.iter().map(|row| row.dep_level + 1);
    let non_owner = |item: &&ItemRow| item.routes_non_owner.prod + item.routes_non_owner.test > 0;
    let totals = Totals {
        crates: crates.len() as u64,
        dep_levels: levels.max().unwrap_or(0),
        internal_deps: sum(|row| row.internal_deps.len() as u64),
        redundant_deps: sum(|row| row.redundant_deps.len() as u64),
        reexports_prod: sum(|row| row.reexports.prod),
        reexports_test: sum(|row| row.reexports.test),
        reexported_items: entries.items.len() as u64,
        non_owner_route_items: entries.items.iter().filter(non_owner).count() as u64,
        undecided_uses: entries.undecided.len() as u64,
        hook_bundles: hooks.bundles.len() as u64,
        hooks: sum(|row| row.hooks),
        test_trees: test_trees.len() as u64,
        test_tree_lines: test_trees.iter().map(|tree| tree.lines).sum(),
        src_root_files_prod: sum(|row| row.src_root.prod),
        src_root_files_test: sum(|row| row.src_root.test),
    };

    let mut report = Report {
        format_version: FORMAT_VERSION,
        totals,
        crates,
        dependencies: deps.dependencies,
        reexports: entries.reexports,
        items: entries.items,
        undecided: entries.undecided,
        hook_bundles: hooks.bundles,
        test_trees,
        unlinked_files: tree.unlinked.clone(),
        diff: None,
    };
    report.sort();
    Ok(report)
}
