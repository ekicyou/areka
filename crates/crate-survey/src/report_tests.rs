use super::*;
use crate::modules::Class;
use crate::resolve::Definition;
use crate::workspace::{DepKind, FeatureLink};

fn text(value: &str) -> String {
    value.to_owned()
}

fn texts(values: &[&str]) -> Vec<String> {
    values.iter().copied().map(text).collect()
}

fn crate_row(name: &str) -> CrateRow {
    CrateRow {
        name: text(name),
        dep_level: 1,
        internal_deps: texts(&["a", "b"]),
        redundant_deps: texts(&["a", "b"]),
        other_deps: OtherDeps {
            dev: texts(&["c", "d"]),
            build: texts(&["e", "f"]),
            optional: texts(&["g", "h"]),
        },
        feature_links: ["f", "g"]
            .map(|feature| FeatureLink {
                feature: text(feature),
                to: text("a"),
                to_feature: None,
                activates: true,
            })
            .into(),
        reexports: ClassCounts { prod: 2, test: 3 },
        hooks: 4,
        src_root: SrcRootCount {
            total: 5,
            prod: 3,
            test: 2,
        },
        prefix_groups: ["p", "q"]
            .map(|prefix| PrefixGroup {
                prefix: text(prefix),
                files: 2,
            })
            .into(),
    }
}

fn dependency_row(to: &str) -> DependencyRow {
    DependencyRow {
        from: text("x"),
        to: text(to),
        kinds: vec![DepKind::Normal, DepKind::Dev],
        redundant: false,
        files_prod: 1,
        files_test: 2,
        features: ["s", "t"]
            .map(|name| EnabledFeature {
                kind: DepKind::Dev,
                name: text(name),
            })
            .into(),
    }
}

fn reexport_row(krate: &str, file: &str, line: u32, name: &str) -> ReexportRow {
    ReexportRow {
        crate_name: text(krate),
        module: text("m"),
        name: text(name),
        exported_as: text(name),
        route: text("dep"),
        glob: false,
        owner: Some(text("dep")),
        item: Some(format!("dep::{name}")),
        definition: Some(Definition::MacroMade),
        class: Class::Prod,
        file: text(file),
        line,
    }
}

fn item_row(item: &str) -> ItemRow {
    ItemRow {
        item: text(item),
        owner: text("dep"),
        name: text("T"),
        routes_owner: ClassCounts { prod: 1, test: 0 },
        routes_non_owner: ClassCounts { prod: 0, test: 1 },
        routes: ["dep", "other::dep"]
            .map(|route| RouteRow {
                route: text(route),
                from_owner: route == "dep",
                files_prod: 1,
                files_test: 0,
            })
            .into(),
    }
}

fn undecided_row(krate: &str, file: &str, line: u32, path: &str) -> UndecidedRow {
    UndecidedRow {
        crate_name: text(krate),
        file: text(file),
        line,
        use_path: text(path),
        reason: UndecidedKind::Glob,
        class: Class::Test,
    }
}

fn hook_bundle_row(name: &str) -> HookBundleRow {
    HookBundleRow {
        crate_name: text("x"),
        module: text("m"),
        name: text(name),
        file: text("x/src/m.rs"),
        line: 7,
        hooks: texts(&["z", "0"]),
    }
}

fn test_tree_row(folder: &str) -> TestTreeRow {
    TestTreeRow {
        crate_name: text("x"),
        folder: text(folder),
        owner: text("dep"),
        files: 2,
        lines: 30,
        uses: ["a.rs", "b.rs"]
            .map(|file| TestTreeFile {
                file: text(file),
                crates: texts(&["dep", "other"]),
            })
            .into(),
    }
}

/// 整えた並びで組んだ見本。
fn sample() -> Report {
    Report {
        format_version: FORMAT_VERSION,
        totals: Totals {
            crates: 1,
            dep_levels: 2,
            internal_deps: 3,
            redundant_deps: 4,
            reexports_prod: 5,
            reexports_test: 6,
            reexported_items: 7,
            non_owner_route_items: 8,
            undecided_uses: 9,
            hook_bundles: 10,
            hooks: 11,
            test_trees: 12,
            test_tree_lines: 13,
            src_root_files_prod: 14,
            src_root_files_test: 15,
        },
        crates: vec![crate_row("a"), crate_row("b")],
        dependencies: vec![dependency_row("a"), dependency_row("b")],
        reexports: vec![
            reexport_row("z", "a.rs", 2, "B"),
            reexport_row("y", "a.rs", 10, "A"),
            reexport_row("x", "a.rs", 10, "B"),
            reexport_row("w", "b.rs", 1, "A"),
        ],
        items: vec![item_row("dep::A"), item_row("dep::B")],
        // 後の 2 行は鍵が同じで、残りの欄の `crate` で順が決まる。
        undecided: vec![
            undecided_row("z", "a.rs", 2, "b::*"),
            undecided_row("y", "a.rs", 10, "a::*"),
            undecided_row("w", "b.rs", 1, "a::*"),
            undecided_row("x", "b.rs", 1, "a::*"),
        ],
        hook_bundles: vec![hook_bundle_row("A"), hook_bundle_row("B")],
        test_trees: vec![test_tree_row("src/a_tests"), test_tree_row("src/b_tests")],
        unlinked_files: texts(&["x/src/a.rs", "x/src/b.rs"]),
        diff: None,
    }
}

fn shuffled() -> Report {
    let mut report = sample();
    report.crates.reverse();
    for row in &mut report.crates {
        row.internal_deps.reverse();
        row.redundant_deps.reverse();
        row.other_deps.dev.reverse();
        row.other_deps.build.reverse();
        row.other_deps.optional.reverse();
        row.feature_links.reverse();
        row.prefix_groups.reverse();
    }
    report.dependencies.reverse();
    for row in &mut report.dependencies {
        row.kinds.reverse();
        row.features.reverse();
    }
    report.reexports.reverse();
    report.items.reverse();
    for row in &mut report.items {
        row.routes.reverse();
    }
    report.undecided.reverse();
    report.hook_bundles.reverse();
    report.test_trees.reverse();
    for row in &mut report.test_trees {
        row.uses.reverse();
        for file in &mut row.uses {
            file.crates.reverse();
        }
    }
    report.unlinked_files.reverse();
    report
}

fn with_diff() -> Report {
    let mut report = sample();
    let entry = |name: &str| DiffEntry {
        section: text("crate"),
        key: texts(&[name]),
    };
    report.diff = Some(Diff {
        totals: vec![DiffTotal {
            name: text("hooks"),
            before: 34,
            after: 33,
            change: -1,
        }],
        changed: vec![DiffChange {
            section: text("crate"),
            key: texts(&["a"]),
            field: text("hooks"),
            before: 2,
            after: 1,
        }],
        added: vec![entry("b")],
        removed: vec![entry("c")],
        moved: vec![DiffMove {
            section: text("hook_bundle"),
            key: texts(&["a", "S"]),
            from: text("old"),
            to: text("new::place"),
        }],
    });
    report
}

#[test]
fn shuffled_input_gives_the_same_bytes() {
    let mut report = shuffled();
    assert_ne!(report, sample());
    report.sort();
    assert_eq!(report.to_json(), sample().to_json());
}

#[test]
fn hooks_of_a_bundle_keep_the_written_order() {
    let mut report = sample();
    report.sort();
    assert_eq!(report.hook_bundles[0].hooks, texts(&["z", "0"]));
}

#[test]
fn written_report_reads_back_equal() {
    for report in [sample(), with_diff()] {
        assert_eq!(Report::from_json(&report.to_json()).unwrap(), report);
    }
}

#[test]
fn json_is_indented_by_two_and_ends_with_one_newline() {
    let json = sample().to_json();
    assert!(json.starts_with("{\n  \"format_version\": 1,\n  \"totals\": {\n    \"crates\": 1,"));
    assert!(json.ends_with("}\n") && !json.ends_with("\n\n"));
    assert!(!json.contains('\r'));
    assert!(!json.contains("\"diff\""));
}

/// 字下げと改行を除いた形。
fn compact<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

#[test]
fn columns_have_the_table_names_and_order() {
    let report = sample();
    assert_eq!(
        compact(&report.crates[0]),
        concat!(
            r#"{"name":"a","dep_level":1,"internal_deps":["a","b"],"redundant_deps":["a","b"],"#,
            r#""other_deps":{"dev":["c","d"],"build":["e","f"],"optional":["g","h"]},"#,
            r#""feature_links":[{"feature":"f","to":"a","to_feature":null,"activates":true},"#,
            r#"{"feature":"g","to":"a","to_feature":null,"activates":true}],"#,
            r#""reexports":{"prod":2,"test":3},"hooks":4,"#,
            r#""src_root":{"total":5,"prod":3,"test":2},"#,
            r#""prefix_groups":[{"prefix":"p","files":2},{"prefix":"q","files":2}]}"#,
        )
    );
    assert_eq!(
        compact(&report.dependencies[0]),
        concat!(
            r#"{"from":"x","to":"a","kinds":["normal","dev"],"redundant":false,"#,
            r#""files_prod":1,"files_test":2,"#,
            r#""features":[{"kind":"dev","name":"s"},{"kind":"dev","name":"t"}]}"#,
        )
    );
    assert_eq!(
        compact(&report.reexports[0]),
        concat!(
            r#"{"crate":"z","module":"m","name":"B","exported_as":"B","route":"dep","#,
            r#""glob":false,"owner":"dep","item":"dep::B","definition":"macro_made","#,
            r#""class":"prod","file":"a.rs","line":2}"#,
        )
    );
    assert_eq!(
        compact(&report.items[0]),
        concat!(
            r#"{"item":"dep::A","owner":"dep","name":"T","#,
            r#""routes_owner":{"prod":1,"test":0},"routes_non_owner":{"prod":0,"test":1},"#,
            r#""routes":[{"route":"dep","from_owner":true,"files_prod":1,"files_test":0},"#,
            r#"{"route":"other::dep","from_owner":false,"files_prod":1,"files_test":0}]}"#,
        )
    );
    assert_eq!(
        compact(&report.undecided[0]),
        r#"{"crate":"z","file":"a.rs","line":2,"use":"b::*","reason":"glob","class":"test"}"#
    );
    assert_eq!(
        compact(&report.hook_bundles[0]),
        r#"{"crate":"x","module":"m","name":"A","file":"x/src/m.rs","line":7,"hooks":["z","0"]}"#
    );
    assert_eq!(
        compact(&report.test_trees[0]),
        concat!(
            r#"{"crate":"x","folder":"src/a_tests","owner":"dep","files":2,"lines":30,"#,
            r#""uses":[{"file":"a.rs","crates":["dep","other"]},"#,
            r#"{"file":"b.rs","crates":["dep","other"]}]}"#,
        )
    );
    assert_eq!(
        compact(&with_diff().diff),
        concat!(
            r#"{"totals":[{"name":"hooks","before":34,"after":33,"change":-1}],"#,
            r#""changed":[{"section":"crate","key":["a"],"field":"hooks","before":2,"after":1}],"#,
            r#""added":[{"section":"crate","key":["b"]}],"#,
            r#""removed":[{"section":"crate","key":["c"]}],"#,
            r#""moved":[{"section":"hook_bundle","key":["a","S"],"from":"old","to":"new::place"}]}"#,
        )
    );
    let unresolved = [UndecidedKind::Unresolved];
    assert_eq!(compact(&unresolved), r#"["unresolved"]"#);
}

#[test]
fn top_level_columns_follow_the_table() {
    let json = with_diff().to_json();
    let keys: Vec<&str> = json
        .lines()
        .filter_map(|line| line.strip_prefix("  \"")?.split_once('"'))
        .map(|(key, _)| key)
        .collect();
    assert_eq!(
        keys,
        [
            "format_version",
            "totals",
            "crates",
            "dependencies",
            "reexports",
            "items",
            "undecided",
            "hook_bundles",
            "test_trees",
            "unlinked_files",
            "diff",
        ]
    );
}

#[test]
fn totals_are_listed_and_written_in_the_summary_order() {
    let totals = sample().totals;
    let entries = totals.entries();
    assert_eq!(
        entries,
        [
            ("crates", 1),
            ("dep_levels", 2),
            ("internal_deps", 3),
            ("redundant_deps", 4),
            ("reexports_prod", 5),
            ("reexports_test", 6),
            ("reexported_items", 7),
            ("non_owner_route_items", 8),
            ("undecided_uses", 9),
            ("hook_bundles", 10),
            ("hooks", 11),
            ("test_trees", 12),
            ("test_tree_lines", 13),
            ("src_root_files_prod", 14),
            ("src_root_files_test", 15),
        ]
    );
    let written: Vec<String> = entries
        .iter()
        .map(|(name, value)| format!("\"{name}\":{value}"))
        .collect();
    assert_eq!(compact(&totals), format!("{{{}}}", written.join(",")));
}
