use super::{ClassFilter, LimitRow, LimitTable, Metric};
use crate::workspace::DepKind;

fn parse(text: &str) -> Result<LimitTable, Vec<String>> {
    super::parse(text, &["a", "b"])
}

/// 版の行の下に、行ごとの欄を `[[limit]]` として並べる。
fn table(rows: &[&str]) -> String {
    let mut text = "version = 1\n".to_owned();
    for row in rows {
        text.push_str("\n[[limit]]\n");
        text.push_str(row);
        text.push('\n');
    }
    text
}

fn faults(rows: &[&str]) -> Vec<String> {
    parse(&table(rows)).expect_err("the table is wrong")
}

fn metrics(rows: &[&str]) -> Vec<Metric> {
    let text: Vec<String> = rows
        .iter()
        .map(|row| format!("{row}\nmax = 0\nreason = \"why\""))
        .collect();
    let text: Vec<&str> = text.iter().map(String::as_str).collect();
    let parsed = parse(&table(&text)).expect("the table is right");
    parsed.rows.into_iter().map(|row| row.metric).collect()
}

fn name(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn a_table_without_rows_is_valid() {
    let parsed = parse("# nothing yet\nversion = 1\n").expect("valid");
    assert_eq!(parsed.rows, []);
}

#[test]
fn a_row_keeps_its_number_limit_and_reason() {
    let text = table(&[
        "metric = \"internal_deps\"\nmax = 7\nreason = \"日本語の理由\"",
        "metric = \"redundant_deps\"\nmax = 0\nreason = \"why\"",
    ]);
    let parsed = parse(&text).expect("valid");
    assert_eq!(
        parsed.rows[0],
        LimitRow {
            number: 1,
            metric: Metric::InternalDeps { crate_name: None },
            max: 7,
            reason: "日本語の理由".to_owned(),
        }
    );
    assert_eq!(parsed.rows[1].number, 2);
}

#[test]
fn every_metric_reads_its_keys() {
    let got = metrics(&[
        "metric = \"internal_deps\"\ncrate = \"a\"",
        "metric = \"redundant_deps\"\ncrate = \"a\"",
        "metric = \"dep_level\"\ncrate = \"a\"",
        "metric = \"dep_edge\"\ncrate = \"a\"\nto = \"b\"\nkind = \"normal\"",
        "metric = \"dep_edge\"\ncrate = \"a\"\nto = \"b\"\nkind = \"dev\"",
        "metric = \"dep_edge\"\ncrate = \"a\"\nto = \"b\"\nkind = \"build\"",
        "metric = \"dep_edge\"\ncrate = \"a\"\nto = \"b\"\nkind = \"optional\"",
        "metric = \"reexports\"\nclass = \"prod\"",
        "metric = \"reexports\"\ncrate = \"a\"\nclass = \"test\"",
        "metric = \"non_owner_routes\"\ncrate = \"a\"\nitem = \"Id\"\nclass = \"all\"",
        "metric = \"hooks\"",
        "metric = \"hooks\"\ncrate = \"a\"",
        "metric = \"hooks\"\ncrate = \"a\"\nbundle = \"Seam\"",
        "metric = \"test_tree_lines\"",
        "metric = \"test_tree_lines\"\ncrate = \"a\"\ntree = \"src/b_tests\"",
        "metric = \"src_root_files\"\ncrate = \"a\"",
    ]);
    let edge = |kind| Metric::DepEdge {
        from: "a".to_owned(),
        to: "b".to_owned(),
        kind,
    };
    let a = || "a".to_owned();
    assert_eq!(
        got,
        [
            Metric::InternalDeps {
                crate_name: name("a")
            },
            Metric::RedundantDeps {
                crate_name: name("a")
            },
            Metric::DepLevel { crate_name: a() },
            edge(DepKind::Normal),
            edge(DepKind::Dev),
            edge(DepKind::Build),
            edge(DepKind::Optional),
            Metric::Reexports {
                crate_name: None,
                class: ClassFilter::Prod
            },
            Metric::Reexports {
                crate_name: name("a"),
                class: ClassFilter::Test
            },
            Metric::NonOwnerRoutes {
                owner: a(),
                item: "Id".to_owned(),
                class: ClassFilter::All
            },
            Metric::Hooks {
                crate_name: None,
                bundle: None
            },
            Metric::Hooks {
                crate_name: name("a"),
                bundle: None
            },
            Metric::Hooks {
                crate_name: name("a"),
                bundle: name("Seam")
            },
            Metric::TestTreeLines { tree: None },
            Metric::TestTreeLines {
                tree: Some((a(), "src/b_tests".to_owned()))
            },
            Metric::SrcRootFiles { crate_name: a() },
        ]
    );
}

#[test]
fn a_blank_or_missing_reason_is_a_fault() {
    assert_eq!(
        faults(&[
            "metric = \"hooks\"\nmax = 0\nreason = \"\"",
            "metric = \"internal_deps\"\nmax = 0\nreason = \" \\t　\"",
            "metric = \"redundant_deps\"\nmax = 0",
        ]),
        [
            "limit 1 (hooks): `reason` is empty",
            "limit 2 (internal_deps): `reason` is empty",
            "limit 3 (redundant_deps): missing `reason`",
        ]
    );
}

#[test]
fn reexports_and_routes_require_class() {
    assert_eq!(
        faults(&[
            "metric = \"reexports\"\nmax = 0\nreason = \"why\"",
            "metric = \"non_owner_routes\"\ncrate = \"a\"\nitem = \"Id\"\nmax = 0\nreason = \"why\"",
        ]),
        [
            "limit 1 (reexports): missing `class`",
            "limit 2 (non_owner_routes): missing `class`",
        ]
    );
}

#[test]
fn an_unknown_metric_is_a_fault() {
    assert_eq!(
        faults(&["metric = \"hook\"\ncrate = \"a\"\nmax = 0\nreason = \"why\""]),
        ["limit 1 (hook): unknown metric"]
    );
}

#[test]
fn a_row_without_a_metric_is_a_fault() {
    assert_eq!(
        faults(&["max = 0\nreason = \"why\""]),
        ["limit 1: missing `metric`"]
    );
}

#[test]
fn an_unknown_field_is_a_fault() {
    assert_eq!(
        faults(&["metric = \"hooks\"\nmaximum = 1\nmax = 0\nreason = \"why\""]),
        ["limit 1 (hooks): unknown field `maximum`"]
    );
    assert_eq!(
        parse("version = 1\nlimits = []\n").expect_err("unknown"),
        ["unknown field `limits`"]
    );
}

#[test]
fn a_key_the_metric_does_not_use_is_a_fault() {
    assert_eq!(
        faults(&[
            "metric = \"dep_level\"\ncrate = \"a\"\nclass = \"all\"\nmax = 0\nreason = \"why\"",
            "metric = \"test_tree_lines\"\nbundle = \"S\"\nmax = 0\nreason = \"why\"",
        ]),
        [
            "limit 1 (dep_level): `class` cannot be used with this metric",
            "limit 2 (test_tree_lines): `bundle` cannot be used with this metric",
        ]
    );
}

#[test]
fn a_missing_required_key_is_a_fault() {
    assert_eq!(
        faults(&[
            "metric = \"dep_edge\"\nmax = 0\nreason = \"why\"",
            "metric = \"dep_level\"\nmax = 0\nreason = \"why\"",
            "metric = \"src_root_files\"\nmax = 0\nreason = \"why\"",
            "metric = \"hooks\"\nbundle = \"S\"\nmax = 0\nreason = \"why\"",
            "metric = \"test_tree_lines\"\ncrate = \"a\"\nmax = 0\nreason = \"why\"",
            "metric = \"test_tree_lines\"\ntree = \"src/b_tests\"\nmax = 0\nreason = \"why\"",
        ]),
        [
            "limit 1 (dep_edge): missing `crate`",
            "limit 1 (dep_edge): missing `to`",
            "limit 1 (dep_edge): missing `kind`",
            "limit 2 (dep_level): missing `crate`",
            "limit 3 (src_root_files): missing `crate`",
            "limit 4 (hooks): `bundle` requires `crate`",
            "limit 5 (test_tree_lines): `crate` and `tree` must be given together",
            "limit 6 (test_tree_lines): `crate` and `tree` must be given together",
        ]
    );
}

#[test]
fn a_value_of_the_wrong_type_or_word_is_a_fault() {
    assert_eq!(
        faults(&[
            "metric = 1\nmax = 0\nreason = \"why\"",
            "metric = \"hooks\"\ncrate = 1\nmax = -1\nreason = 2",
            "metric = \"reexports\"\nclass = \"both\"\nmax = \"3\"\nreason = \"why\"",
            "metric = \"dep_edge\"\ncrate = \"a\"\nto = \"b\"\nkind = \"test\"\nreason = \"why\"",
        ]),
        [
            "limit 1: `metric` must be a string",
            "limit 2 (hooks): `crate` must be a string",
            "limit 2 (hooks): `max` must be a non-negative integer",
            "limit 2 (hooks): `reason` must be a string",
            "limit 3 (reexports): `class` must be one of prod, test, all",
            "limit 3 (reexports): `max` must be a non-negative integer",
            "limit 4 (dep_edge): `kind` must be one of normal, dev, build, optional",
            "limit 4 (dep_edge): missing `max`",
        ]
    );
}

#[test]
fn rows_with_the_same_metric_and_keys_are_a_fault() {
    assert_eq!(
        faults(&[
            "metric = \"reexports\"\nclass = \"prod\"\nmax = 1\nreason = \"why\"",
            "metric = \"reexports\"\nclass = \"test\"\nmax = 1\nreason = \"why\"",
            "metric = \"reexports\"\nclass = \"prod\"\nmax = 2\nreason = \"other\"",
            "metric = \"reexports\"\nclass = \"prod\"\nmax = 3\nreason = \"\"",
        ]),
        [
            "limit 3 (reexports): same metric and keys as limit 1",
            "limit 4 (reexports): `reason` is empty",
            "limit 4 (reexports): same metric and keys as limit 1",
        ]
    );
}

#[test]
fn a_repeated_row_is_a_fault_even_with_a_field_it_cannot_use() {
    let plain = "metric = \"hooks\"\nmax = 0\nreason = \"why\"";
    let unknown = "metric = \"hooks\"\nmaximum = 1\nmax = 0\nreason = \"why\"";
    let unusable = "metric = \"hooks\"\nclass = \"all\"\nmax = 0\nreason = \"why\"";
    let own = |number: usize, row: &str| {
        if row == unknown {
            Some(format!("limit {number} (hooks): unknown field `maximum`"))
        } else if row == unusable {
            Some(format!(
                "limit {number} (hooks): `class` cannot be used with this metric"
            ))
        } else {
            None
        }
    };
    for (first, second) in [
        (plain, unknown),
        (unknown, plain),
        (plain, unusable),
        (unusable, plain),
        (unknown, unusable),
        (unusable, unknown),
    ] {
        let mut expected: Vec<String> = own(1, first).into_iter().chain(own(2, second)).collect();
        expected.push("limit 2 (hooks): same metric and keys as limit 1".to_owned());
        assert_eq!(faults(&[first, second]), expected);
    }
}

#[test]
fn a_row_whose_keys_are_wrong_is_not_a_repeat() {
    let plain = "metric = \"hooks\"\nmax = 0\nreason = \"why\"";
    let wrong = "metric = \"hooks\"\ncrate = 1\nmax = 0\nreason = \"why\"";
    assert_eq!(
        faults(&[plain, wrong]),
        ["limit 2 (hooks): `crate` must be a string"]
    );
}

#[test]
fn the_version_must_be_one() {
    assert_eq!(
        parse("[[limit]]\nmetric = \"nothing\"\n").expect_err("no version"),
        ["missing `version`"]
    );
    for text in ["version = 2\nextra = 1\n", "version = \"1\"\n"] {
        assert_eq!(
            parse(text).expect_err("wrong version"),
            ["`version` must be 1"]
        );
    }
}

#[test]
fn limit_must_be_an_array_of_tables() {
    for text in [
        "version = 1\nlimit = 3\n",
        "version = 1\n[limit]\nmax = 0\n",
    ] {
        assert_eq!(
            parse(text).expect_err("not an array"),
            ["`limit` must be an array of tables"]
        );
    }
    assert_eq!(
        parse("version = 1\nlimit = [1]\n").expect_err("not a table"),
        ["limit 1: must be a table"]
    );
}

#[test]
fn text_that_is_not_toml_is_one_fault_with_its_place() {
    let got = parse("version = 1\n# 理由\nreason = 理由\n").expect_err("broken");
    assert_eq!(got, ["not valid TOML at line 3, column 10"]);
}

#[test]
fn crates_outside_the_workspace_are_all_named_with_the_other_faults() {
    let got = faults(&[
        "metric = \"hooks\"\ncrate = \"a\"\nmax = 0\nreason = \"\"",
        "metric = \"dep_edge\"\ncrate = \"c\"\nto = \"d\"\nkind = \"dev\"\nmax = 0\nreason = \"why\"",
        "metric = \"dep_edge\"\ncrate = \"a\"\nto = \"A\"\nkind = \"dev\"\nmax = 0\nreason = \"why\"",
        "metric = \"test_tree_lines\"\ncrate = \"c\"\ntree = \"src/b_tests\"\nmax = 0\nreason = \"why\"",
    ]);
    assert_eq!(
        got,
        [
            "limit 1 (hooks): `reason` is empty",
            "limit 2 (dep_edge): crate `c` is not in the workspace",
            "limit 2 (dep_edge): crate `d` is not in the workspace",
            "limit 3 (dep_edge): crate `A` is not in the workspace",
            "limit 4 (test_tree_lines): crate `c` is not in the workspace",
        ]
    );
}

#[test]
fn every_metric_that_names_a_crate_checks_it() {
    for keys in [
        "metric = \"internal_deps\"",
        "metric = \"redundant_deps\"",
        "metric = \"dep_level\"",
        "metric = \"reexports\"\nclass = \"all\"",
        "metric = \"non_owner_routes\"\nitem = \"Id\"\nclass = \"all\"",
        "metric = \"hooks\"",
        "metric = \"hooks\"\nbundle = \"Seam\"",
        "metric = \"src_root_files\"",
    ] {
        let got = faults(&[&format!("{keys}\ncrate = \"c\"\nmax = 0\nreason = \"why\"")]);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].ends_with("crate `c` is not in the workspace"),
            "{got:?}"
        );
    }
}
