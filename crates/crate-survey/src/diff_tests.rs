use super::compare;
use super::test_support::*;
use crate::modules::Class;
use crate::report::Report;
use crate::workspace::DepKind;

/// どの区分にも 1 行ずつ在る形。
fn full() -> Report {
    Report {
        crates: vec![crate_row("app")],
        dependencies: vec![dependency("app", "talk", &[DepKind::Normal, DepKind::Dev])],
        reexports: vec![
            reexport("app", "ids", "talk", "TalkId"),
            reexport("app", "ids", "talk::path", "*"),
        ],
        items: vec![item("talk", "", "TalkId", &[("app::ids", false, 2, 1)])],
        hook_bundles: vec![hook_bundle("app", "seam", "Seam", &["a", "b"])],
        test_trees: vec![test_tree("app", "src/talk_tests", 2, 30)],
        ..empty()
    }
}

#[test]
fn totals_list_every_number_in_the_summary_order() {
    let mut before = empty();
    before.totals.hooks = 34;
    before.totals.crates = 45;
    let mut after = before.clone();
    after.totals.hooks = 33;
    after.totals.test_tree_lines = 7;

    let diff = compare(&before, &after);
    let names: Vec<&str> = diff.totals.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, after.totals.entries().map(|(name, _)| name));
    let numbers = |name: &str| {
        let row = diff.totals.iter().find(|row| row.name == name).unwrap();
        (row.before, row.after, row.change)
    };
    assert_eq!(numbers("crates"), (45, 45, 0));
    assert_eq!(numbers("hooks"), (34, 33, -1));
    assert_eq!(numbers("test_tree_lines"), (0, 7, 7));
}

#[test]
fn equal_reports_have_no_entries() {
    assert_eq!(lines(&full(), &full()), [""; 0]);
}

#[test]
fn a_shifted_line_or_a_renamed_file_is_not_a_difference() {
    let mut after = full();
    for row in &mut after.reexports {
        row.line += 10;
        row.file = "app/src/ids/mod.rs".to_owned();
    }
    for row in &mut after.hook_bundles {
        row.line += 10;
        row.file = "app/src/seam/mod.rs".to_owned();
    }
    assert_eq!(lines(&full(), &after), [""; 0]);
}

#[test]
fn every_section_appears_as_added_or_removed_in_the_table_order() {
    let rows = [
        "crate app",
        "dependency app talk dev",
        "dependency app talk normal",
        "reexport app ids TalkId prod",
        "reexport app ids talk::path::* prod",
        "item talk::TalkId",
        "route talk::TalkId app::ids",
        "hook_bundle app seam Seam",
        "test_tree app src/talk_tests",
    ];
    assert_eq!(lines(&empty(), &full()), rows.map(|row| format!("+ {row}")));
    assert_eq!(lines(&full(), &empty()), rows.map(|row| format!("- {row}")));
}

#[test]
fn every_number_of_every_section_is_compared() {
    let mut after = full();
    let row = &mut after.crates[0];
    row.dep_level = 1;
    row.internal_deps = vec!["talk".to_owned(), "util".to_owned()];
    row.redundant_deps = vec!["talk".to_owned()];
    row.reexports.prod = 3;
    row.reexports.test = 4;
    row.hooks = 5;
    row.src_root.total = 13;
    row.src_root.prod = 6;
    row.src_root.test = 7;
    let row = &mut after.dependencies[0];
    row.redundant = true;
    row.files_prod = 8;
    row.files_test = 9;
    let row = &mut after.items[0];
    row.routes_owner.prod = 10;
    row.routes_owner.test = 11;
    row.routes_non_owner.prod = 12;
    row.routes_non_owner.test = 13;
    row.routes[0].files_prod = 14;
    row.routes[0].files_test = 15;
    after.hook_bundles[0].hooks.pop();
    after.test_trees[0].files = 16;
    after.test_trees[0].lines = 17;

    assert_eq!(
        lines(&full(), &after),
        [
            "crate app | dep_level 0 -> 1",
            "crate app | internal_deps 0 -> 2",
            "crate app | redundant_deps 0 -> 1",
            "crate app | reexports_prod 0 -> 3",
            "crate app | reexports_test 0 -> 4",
            "crate app | hooks 0 -> 5",
            "crate app | src_root_total 0 -> 13",
            "crate app | src_root_prod 0 -> 6",
            "crate app | src_root_test 0 -> 7",
            "dependency app talk dev | files_prod 0 -> 8",
            "dependency app talk dev | files_test 0 -> 9",
            "dependency app talk normal | redundant 0 -> 1",
            "dependency app talk normal | files_prod 0 -> 8",
            "dependency app talk normal | files_test 0 -> 9",
            "item talk::TalkId | routes_owner_prod 0 -> 10",
            "item talk::TalkId | routes_owner_test 0 -> 11",
            "item talk::TalkId | routes_non_owner_prod 1 -> 12",
            "item talk::TalkId | routes_non_owner_test 1 -> 13",
            "route talk::TalkId app::ids | files_prod 2 -> 14",
            "route talk::TalkId app::ids | files_test 1 -> 15",
            "hook_bundle app seam Seam | hooks 2 -> 1",
            "test_tree app src/talk_tests | files 2 -> 16",
            "test_tree app src/talk_tests | lines 30 -> 17",
        ]
    );
}

#[test]
fn a_dependency_that_only_changes_its_kind_is_added_and_removed() {
    let with = |kind| Report {
        dependencies: vec![dependency("app", "talk", &[kind])],
        ..empty()
    };
    assert_eq!(
        lines(&with(DepKind::Normal), &with(DepKind::Dev)),
        ["+ dependency app talk dev", "- dependency app talk normal",]
    );
}

#[test]
fn rows_with_the_same_key_add_up() {
    let mut before = full();
    before.reexports.push(before.reexports[0].clone());
    before.hook_bundles.push(before.hook_bundles[0].clone());
    let mut other_start = before.items[0].routes[0].clone();
    other_start.from_owner = true;
    before.items[0].routes.push(other_start);
    assert_eq!(
        lines(&before, &full()),
        [
            "reexport app ids TalkId prod | count 2 -> 1",
            "route talk::TalkId app::ids | files_prod 4 -> 2",
            "route talk::TalkId app::ids | files_test 2 -> 1",
            "hook_bundle app seam Seam | hooks 4 -> 2",
        ]
    );
}

#[test]
fn a_reexport_that_changes_its_class_is_added_and_removed() {
    let mut after = full();
    after.reexports[0].class = Class::Test;
    assert_eq!(
        lines(&full(), &after),
        [
            "+ reexport app ids TalkId test",
            "- reexport app ids TalkId prod",
        ]
    );
}
