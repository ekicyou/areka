use crate::measure;
use crate::report::{CrateRow, FORMAT_VERSION, Totals};
use crate::tangle_test_support::tangle;
use crate::workspace::load;

/// 形は `名前 段 [通常の依存] [重複] 再公開 口 src/ の直下 接頭辞`。2 つ組の数は `本番+テスト`。
fn describe(row: &CrateRow) -> String {
    let prefixes: Vec<String> = (row.prefix_groups.iter())
        .map(|group| format!("{}={}", group.prefix, group.files))
        .collect();
    format!(
        "{} {} [{}] [{}] {}+{} {} {}={}+{} [{}]",
        row.name,
        row.dep_level,
        row.internal_deps.join(" "),
        row.redundant_deps.join(" "),
        row.reexports.prod,
        row.reexports.test,
        row.hooks,
        row.src_root.total,
        row.src_root.prod,
        row.src_root.test,
        prefixes.join(" "),
    )
}

#[test]
fn totals_gather_every_kind_of_number() {
    let fixture = tangle();
    let (report, _) = measure(&load(fixture.root()).unwrap()).unwrap();
    assert_eq!(report.format_version, FORMAT_VERSION);
    assert_eq!(
        report.totals,
        Totals {
            crates: 4,
            dep_levels: 3,
            internal_deps: 5,
            redundant_deps: 2,
            reexports_prod: 2,
            reexports_test: 1,
            reexported_items: 3,
            // `Id` は本番、`Kind` はテストだけが、持ち主でない `areka_mid` から引く。
            non_owner_route_items: 2,
            undecided_uses: 3,
            hook_bundles: 2,
            hooks: 3,
            test_trees: 1,
            test_tree_lines: 5,
            src_root_files_prod: 6,
            src_root_files_test: 2,
        }
    );
    assert_eq!(report.diff, None);
}

#[test]
fn crate_rows_join_the_numbers_of_the_same_crate() {
    let fixture = tangle();
    let (report, _) = measure(&load(fixture.root()).unwrap()).unwrap();
    let rows: Vec<String> = report.crates.iter().map(describe).collect();
    assert_eq!(
        rows,
        [
            "areka-base 0 [] [] 0+0 0 1=1+0 []",
            "areka-mid 1 [areka-base] [] 2+1 0 2=1+1 []",
            "areka-tool 2 [areka-base areka-mid] [areka-base] 0+0 0 1=1+0 []",
            "areka-top 2 [areka-base areka-mid] [areka-base] 0+0 3 4=3+1 [seams=2]",
        ]
    );
}

#[test]
fn lists_of_every_part_are_filled_and_sorted() {
    let fixture = tangle();
    let (report, _) = measure(&load(fixture.root()).unwrap()).unwrap();
    let edges = report.dependencies.iter();
    let edges: Vec<_> = edges.map(|row| (&*row.from, &*row.to)).collect();
    assert_eq!(
        edges,
        [
            ("areka-mid", "areka-base"),
            ("areka-tool", "areka-base"),
            ("areka-tool", "areka-mid"),
            ("areka-top", "areka-base"),
            ("areka-top", "areka-mid"),
        ]
    );
    let bundles: Vec<_> = report.hook_bundles.iter().map(|row| &*row.name).collect();
    assert_eq!(bundles, ["Query", "Seams"]);
    let folders: Vec<_> = report.test_trees.iter().map(|row| &*row.folder).collect();
    assert_eq!(folders, ["src/base_tests"]);
    assert_eq!(report.unlinked_files, ["crates/areka-top/src/orphan.rs"]);
    let mut sorted = report.clone();
    sorted.sort();
    assert_eq!(report, sorted);
}

#[test]
fn names_of_the_measured_sources_come_with_the_report() {
    let fixture = tangle();
    let (_, names) = measure(&load(fixture.root()).unwrap()).unwrap();
    assert!(names.contains("areka-top", "Seams"));
    assert!(!names.contains("areka-top", "Kind"));
}
