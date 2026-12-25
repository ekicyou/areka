use super::render_measure;
use crate::diff::compare;
use crate::report::{DiffChange, DiffEntry, DiffMove, FORMAT_VERSION, Report, Totals};

const DETAIL: &str = "target/crate-survey/survey.json";

fn report(values: [u64; 15]) -> Report {
    let [
        crates,
        dep_levels,
        internal_deps,
        redundant_deps,
        reexports_prod,
        reexports_test,
        reexported_items,
        non_owner_route_items,
        undecided_uses,
        hook_bundles,
        hooks,
        test_trees,
        test_tree_lines,
        src_root_files_prod,
        src_root_files_test,
    ] = values;
    Report {
        format_version: FORMAT_VERSION,
        totals: Totals {
            crates,
            dep_levels,
            internal_deps,
            redundant_deps,
            reexports_prod,
            reexports_test,
            reexported_items,
            non_owner_route_items,
            undecided_uses,
            hook_bundles,
            hooks,
            test_trees,
            test_tree_lines,
            src_root_files_prod,
            src_root_files_test,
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

/// 一覧の件数は `[changed, added, removed, moved]`。
fn with_baseline(before: [u64; 15], now: [u64; 15], entries: [usize; 4]) -> Report {
    let mut after = report(now);
    let mut diff = compare(&report(before), &after);
    let [changed, added, removed, moved] = entries;
    let entry = DiffEntry {
        section: "crate".to_owned(),
        key: vec!["a".to_owned()],
    };
    diff.changed = vec![
        DiffChange {
            section: "crate".to_owned(),
            key: vec!["a".to_owned()],
            field: "hooks".to_owned(),
            before: 1,
            after: 2,
        };
        changed
    ];
    diff.added = vec![entry.clone(); added];
    diff.removed = vec![entry; removed];
    diff.moved = vec![
        DiffMove {
            section: "item".to_owned(),
            key: vec!["a".to_owned()],
            from: "b".to_owned(),
            to: "c".to_owned(),
        };
        moved
    ];
    after.diff = Some(diff);
    after
}

const NOW: [u64; 15] = [
    45, 9, 121, 70, 40, 7, 50, 30, 29, 8, 34, 4, 41480, 900, 1200,
];
const BEFORE: [u64; 15] = [
    45, 9, 124, 73, 55, 7, 65, 49, 29, 8, 34, 4, 41480, 900, 1200,
];

#[test]
fn summary_with_a_baseline_matches_the_fixed_form() {
    let text = render_measure(&with_baseline(BEFORE, NOW, [12, 3, 5, 2]), DETAIL);
    assert_eq!(
        text,
        "\
crate-survey: format 1
metric                      now   before     diff
crates                       45       45        0
dep_levels                    9        9        0
internal_deps               121      124       -3
redundant_deps               70       73       -3
reexports_prod               40       55      -15
reexports_test                7        7        0
reexported_items             50       65      -15
non_owner_route_items        30       49      -19
undecided_uses               29       29        0
hook_bundles                  8        8        0
hooks                        34       34        0
test_trees                    4        4        0
test_tree_lines           41480    41480        0
src_root_files_prod         900      900        0
src_root_files_test        1200     1200        0
diff entries: 12 changed, 3 added, 5 removed, 2 moved
detail: target/crate-survey/survey.json
"
    );
}

#[test]
fn summary_without_a_baseline_drops_the_before_and_diff_columns() {
    let text = render_measure(&report(NOW), DETAIL);
    assert_eq!(
        text,
        "\
crate-survey: format 1
metric                      now
crates                       45
dep_levels                    9
internal_deps               121
redundant_deps               70
reexports_prod               40
reexports_test                7
reexported_items             50
non_owner_route_items        30
undecided_uses               29
hook_bundles                  8
hooks                        34
test_trees                    4
test_tree_lines           41480
src_root_files_prod         900
src_root_files_test        1200
diff entries: no baseline
detail: target/crate-survey/survey.json
"
    );
}

#[test]
fn nine_digit_numbers_keep_rows_and_columns_aligned() {
    let big = [999_999_999; 15];
    let small = [100_000_000; 15];
    for (before, now) in [(big, small), (small, big)] {
        let text = render_measure(&with_baseline(before, now, [1, 1, 1, 1]), DETAIL);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 19);
        let table = &lines[1..17];
        // 欄の右端がそろい、欄どうしが空白で離れていること。
        let ends = |line: &str| -> Vec<usize> {
            let bytes = line.as_bytes();
            (1..=bytes.len())
                .filter(|&i| bytes[i - 1] != b' ' && bytes.get(i).is_none_or(|&b| b == b' '))
                .collect()
        };
        for line in table {
            assert_eq!(ends(line).len(), 4, "{line}");
            assert_eq!(ends(line)[1..], ends(table[0])[1..], "{line}");
        }
    }
    let lines = render_measure(&report(big), DETAIL);
    assert_eq!(lines.lines().count(), 19);
    let widths: Vec<usize> = lines.lines().skip(1).take(16).map(str::len).collect();
    assert_eq!(widths, vec![widths[0]; 16]);
}

#[test]
fn non_ascii_detail_path_is_escaped() {
    let text = render_measure(&report(NOW), "out/箱.json");
    assert!(text.is_ascii());
    assert!(text.ends_with("detail: out/\\u{7bb1}.json\n"));
}
