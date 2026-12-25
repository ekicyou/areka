use super::render_gate;
use crate::gate::{RowResult, Verdict};
use crate::limits::{LimitRow, LimitTable, parse};

const CRATES: [&str; 2] = ["areka", "areka-talk"];

fn table(rows: &[(&str, u64)]) -> LimitTable {
    let mut text = "version = 1\n".to_owned();
    for (keys, max) in rows {
        text += &format!("[[limit]]\n{keys}\nmax = {max}\nreason = \"理由\"\n");
    }
    parse(&text, &CRATES).unwrap()
}

fn result(row: &LimitRow, now: u64, in_source: bool) -> RowResult<'_> {
    let verdict = match now.cmp(&row.max) {
        std::cmp::Ordering::Greater => Verdict::Over,
        std::cmp::Ordering::Less => Verdict::Lower,
        std::cmp::Ordering::Equal => Verdict::Met,
    };
    RowResult {
        row,
        now,
        verdict,
        in_source,
    }
}

#[test]
fn over_comes_first_then_lower_then_absent_in_table_order() {
    let table = table(&[
        (
            "metric = \"non_owner_routes\"\ncrate = \"areka-talk\"\nitem = \"TalkID\"\nclass = \"all\"",
            0,
        ),
        ("metric = \"redundant_deps\"\ncrate = \"areka\"", 16),
        (
            "metric = \"hooks\"\ncrate = \"areka\"\nbundle = \"Seams\"",
            12,
        ),
        (
            "metric = \"hooks\"\ncrate = \"areka\"\nbundle = \"Gone\"",
            4,
        ),
        ("metric = \"internal_deps\"", 5),
        ("metric = \"src_root_files\"\ncrate = \"areka\"", 7),
    ]);
    let now = [
        (0, false),
        (12, true),
        (13, true),
        (0, false),
        (5, true),
        (8, true),
    ];
    let results: Vec<_> = (table.rows.iter().zip(now))
        .map(|(row, (now, in_source))| result(row, now, in_source))
        .collect();
    assert_eq!(
        render_gate(&results),
        "\
OVER   hooks crate=areka bundle=Seams max=12 now=13
OVER   src_root_files crate=areka max=7 now=8
LOWER  redundant_deps crate=areka max=16 now=12
LOWER  hooks crate=areka bundle=Gone max=4 now=0
ABSENT non_owner_routes crate=areka-talk item=TalkID class=all max=0 now=0
ABSENT hooks crate=areka bundle=Gone max=4 now=0
gate: 6 limits, 2 over, 2 can be lowered, 2 not in source
"
    );
}

#[test]
fn every_metric_shows_its_keys() {
    let table = table(&[
        ("metric = \"dep_level\"\ncrate = \"areka\"", 0),
        (
            "metric = \"dep_edge\"\nkind = \"optional\"\nto = \"areka-talk\"\ncrate = \"areka\"",
            0,
        ),
        ("metric = \"reexports\"\nclass = \"prod\"", 0),
        (
            "metric = \"reexports\"\ncrate = \"areka\"\nclass = \"test\"",
            0,
        ),
        ("metric = \"test_tree_lines\"", 0),
        (
            "metric = \"test_tree_lines\"\ncrate = \"areka\"\ntree = \"src/talk_tests\"",
            0,
        ),
    ]);
    let results: Vec<_> = table.rows.iter().map(|row| result(row, 1, true)).collect();
    assert_eq!(
        render_gate(&results),
        "\
OVER   dep_level crate=areka max=0 now=1
OVER   dep_edge crate=areka to=areka-talk kind=optional max=0 now=1
OVER   reexports class=prod max=0 now=1
OVER   reexports crate=areka class=test max=0 now=1
OVER   test_tree_lines max=0 now=1
OVER   test_tree_lines crate=areka tree=src/talk_tests max=0 now=1
gate: 6 limits, 6 over, 0 can be lowered, 0 not in source
"
    );
}

#[test]
fn a_table_without_rows_shows_only_the_counts() {
    assert_eq!(
        render_gate(&[]),
        "gate: 0 limits, 0 over, 0 can be lowered, 0 not in source\n"
    );
}

#[test]
fn names_are_shown_in_ascii() {
    let table = table(&[("metric = \"hooks\"\ncrate = \"areka\"\nbundle = \"口\"", 0)]);
    let text = render_gate(&[result(&table.rows[0], 0, false)]);
    assert!(text.starts_with("ABSENT hooks crate=areka bundle=\\u{53e3} max=0 now=0\n"));
}
