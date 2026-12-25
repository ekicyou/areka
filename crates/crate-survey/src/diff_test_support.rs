//! 比べる結果を手で組む部品と、差を 1 件 1 行で書く部品。

use super::compare;
use crate::modules::Class;
use crate::report::{
    ClassCounts, CrateRow, DependencyRow, FORMAT_VERSION, HookBundleRow, ItemRow, OtherDeps,
    ReexportRow, Report, RouteRow, SrcRootCount, TestTreeRow, Totals,
};
use crate::workspace::DepKind;

pub(super) fn empty() -> Report {
    Report {
        format_version: FORMAT_VERSION,
        totals: Totals {
            crates: 0,
            dep_levels: 0,
            internal_deps: 0,
            redundant_deps: 0,
            reexports_prod: 0,
            reexports_test: 0,
            reexported_items: 0,
            non_owner_route_items: 0,
            undecided_uses: 0,
            hook_bundles: 0,
            hooks: 0,
            test_trees: 0,
            test_tree_lines: 0,
            src_root_files_prod: 0,
            src_root_files_test: 0,
        },
        crates: Vec::new(),
        dependencies: Vec::new(),
        reexports: Vec::new(),
        items: Vec::new(),
        undecided: Vec::new(),
        hook_bundles: Vec::new(),
        test_trees: Vec::new(),
        unlinked_files: Vec::new(),
        diff: None,
    }
}

pub(super) fn crate_row(name: &str) -> CrateRow {
    CrateRow {
        name: name.to_owned(),
        dep_level: 0,
        internal_deps: Vec::new(),
        redundant_deps: Vec::new(),
        other_deps: OtherDeps {
            dev: Vec::new(),
            build: Vec::new(),
            optional: Vec::new(),
        },
        feature_links: Vec::new(),
        reexports: ClassCounts { prod: 0, test: 0 },
        hooks: 0,
        src_root: SrcRootCount {
            total: 0,
            prod: 0,
            test: 0,
        },
        prefix_groups: Vec::new(),
    }
}

pub(super) fn dependency(from: &str, to: &str, kinds: &[DepKind]) -> DependencyRow {
    DependencyRow {
        from: from.to_owned(),
        to: to.to_owned(),
        kinds: kinds.to_vec(),
        redundant: false,
        files_prod: 0,
        files_test: 0,
        features: Vec::new(),
    }
}

/// `last` は `use` の最後の名前。`*` なら全部の再公開。
pub(super) fn reexport(krate: &str, module: &str, route: &str, last: &str) -> ReexportRow {
    ReexportRow {
        crate_name: krate.to_owned(),
        module: module.to_owned(),
        name: last.to_owned(),
        exported_as: last.to_owned(),
        route: route.to_owned(),
        glob: last == "*",
        owner: None,
        item: None,
        definition: None,
        class: Class::Prod,
        file: format!("{krate}/src/{module}.rs"),
        line: 1,
    }
}

/// `routes` は、道・持ち主から始まるか・本番のファイル・テストのファイル。
pub(super) fn item(
    owner: &str,
    module: &str,
    name: &str,
    routes: &[(&str, bool, u64, u64)],
) -> ItemRow {
    let path = [owner, module, name];
    let path: Vec<&str> = path.into_iter().filter(|part| !part.is_empty()).collect();
    let used = |from_owner: bool| {
        let own = routes.iter().filter(|route| route.1 == from_owner);
        ClassCounts {
            prod: own.clone().filter(|route| route.2 > 0).count() as u64,
            test: own.filter(|route| route.3 > 0).count() as u64,
        }
    };
    ItemRow {
        item: path.join("::"),
        owner: owner.to_owned(),
        name: name.to_owned(),
        routes_owner: used(true),
        routes_non_owner: used(false),
        routes: (routes.iter())
            .map(|&(route, from_owner, files_prod, files_test)| RouteRow {
                route: route.to_owned(),
                from_owner,
                files_prod,
                files_test,
            })
            .collect(),
    }
}

pub(super) fn hook_bundle(krate: &str, module: &str, name: &str, hooks: &[&str]) -> HookBundleRow {
    HookBundleRow {
        crate_name: krate.to_owned(),
        module: module.to_owned(),
        name: name.to_owned(),
        file: format!("{krate}/src/{module}.rs"),
        line: 1,
        hooks: hooks.iter().map(|&hook| hook.to_owned()).collect(),
    }
}

pub(super) fn test_tree(krate: &str, folder: &str, files: u64, lines: u64) -> TestTreeRow {
    TestTreeRow {
        crate_name: krate.to_owned(),
        folder: folder.to_owned(),
        owner: "owner".to_owned(),
        files,
        lines,
        uses: Vec::new(),
    }
}

/// 要約の数を除く差を、変わった・増えた・無くなった・移ったの順に 1 件 1 行で書く。
pub(super) fn lines(before: &Report, after: &Report) -> Vec<String> {
    let diff = compare(before, after);
    let mut lines = Vec::new();
    for row in &diff.changed {
        let key = row.key.join(" ");
        lines.push(format!(
            "{} {key} | {} {} -> {}",
            row.section, row.field, row.before, row.after
        ));
    }
    for (mark, rows) in [("+", &diff.added), ("-", &diff.removed)] {
        for row in rows {
            lines.push(format!("{mark} {} {}", row.section, row.key.join(" ")));
        }
    }
    for row in &diff.moved {
        let key = row.key.join(" ");
        lines.push(format!(
            "> {} {key} | '{}' -> '{}'",
            row.section, row.from, row.to
        ));
    }
    lines
}
