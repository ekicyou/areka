use super::count;
use crate::report::TestTreeRow;
use crate::resolve::Resolver;
use crate::resolve::test_support::{Crate, load};

const HOST_DEPS: &str = "areka-emo = { path = \"../areka-emo\" }\n\
    log-kit = { path = \"../log-kit\" }\n";

const EMPTY: &[(&str, &str)] = &[("src/lib.rs", "")];

fn rows(crates: &[Crate<'_>]) -> Vec<TestTreeRow> {
    let loaded = load(crates);
    let tree = loaded.build().unwrap();
    count(&tree, &Resolver::new(&tree))
}

/// `areka-host` に `files` を置いた見本。ほかのクレートは中身が空。
fn host_rows(files: &[(&str, &str)]) -> Vec<TestTreeRow> {
    rows(&[
        ("areka-emo", "", EMPTY),
        ("areka-talk", "", EMPTY),
        ("log-kit", "", EMPTY),
        ("talk", "", EMPTY),
        ("areka-host", HOST_DEPS, files),
    ])
}

/// `置き場 フォルダ 持ち主 ファイル 行` の文。
fn summaries(rows: &[TestTreeRow]) -> Vec<String> {
    let line = |row: &TestTreeRow| {
        format!(
            "{} {} {} {} {}",
            row.crate_name, row.folder, row.owner, row.files, row.lines
        )
    };
    rows.iter().map(line).collect()
}

#[test]
fn a_tests_folder_of_another_crate_is_a_tree_at_any_depth() {
    let found = host_rows(&[
        ("src/lib.rs", ""),
        ("src/emo_tests.rs", "// beside the folder\n"),
        ("src/emo_tests/a.rs", "// 1\n// 2\n"),
        ("src/emo_tests/deep/b.rs", "// 1\n\n// no newline at end"),
        ("src/x/y/log_kit_tests/only/c.rs", "// 1\n"),
    ]);

    assert_eq!(
        summaries(&found),
        [
            "areka-host src/emo_tests areka-emo 2 5",
            "areka-host src/x/y/log_kit_tests log-kit 1 1",
        ]
    );
}

#[test]
fn the_crate_named_exactly_wins_over_the_prefixed_one() {
    let found = host_rows(&[("src/lib.rs", ""), ("src/talk_tests/a.rs", "")]);

    assert_eq!(summaries(&found), ["areka-host src/talk_tests talk 1 0"]);
}

#[test]
fn folders_that_break_the_name_rule_are_not_trees() {
    let found = host_rows(&[
        ("src/lib.rs", ""),
        ("src/unknown_tests/a.rs", ""),
        ("src/host_tests/a.rs", ""),
        ("src/areka_host_tests/a.rs", ""),
        ("src/_tests/a.rs", ""),
        ("src/tests/a.rs", ""),
        ("src/emo/a.rs", ""),
        ("src/emo_test/a.rs", ""),
        ("tests/emo_tests/a.rs", ""),
    ]);

    assert_eq!(summaries(&found), [""; 0]);
}

#[test]
fn a_crate_named_like_the_folder_hides_the_prefixed_one() {
    let found = rows(&[
        ("areka-talk", "", EMPTY),
        (
            "talk",
            "",
            &[("src/lib.rs", ""), ("src/talk_tests/a.rs", "")],
        ),
    ]);

    assert_eq!(summaries(&found), [""; 0]);
}

#[test]
fn a_nested_tree_takes_its_files_from_the_outer_one() {
    let found = host_rows(&[
        ("src/lib.rs", ""),
        ("src/emo_tests/a.rs", "// 1\n"),
        ("src/emo_tests/log_kit_tests/b.rs", "// 1\n// 2\n"),
        ("src/emo_tests/unknown_tests/c.rs", "// 1\n// 2\n// 3\n"),
        ("src/emo_tests/host_tests/d.rs", "// 1\n"),
        ("src/talk_tests/log_kit_tests/e.rs", "// 1\n"),
    ]);

    assert_eq!(
        summaries(&found),
        [
            "areka-host src/emo_tests areka-emo 3 5",
            "areka-host src/emo_tests/log_kit_tests log-kit 1 2",
            "areka-host src/talk_tests/log_kit_tests log-kit 1 1",
        ]
    );
}

#[test]
fn each_file_lists_the_other_workspace_crates_its_uses_start_from() {
    let found = host_rows(&[
        (
            "src/lib.rs",
            "pub struct Own; #[cfg(test)] #[path = \"emo_tests/a.rs\"] mod a;",
        ),
        (
            "src/emo_tests/a.rs",
            "use log_kit::{A, B};\nuse areka_emo::*;\nuse crate::Own;\nuse std::fmt;\n\
             mod inner { use areka_emo::C; use super::A; }\nfn f() { talk::run(); }\n",
        ),
        ("src/emo_tests/b.rs", "use crate::Own;\n"),
        ("src/emo_tests/loose.rs", "use areka_emo::C;\n"),
    ]);

    let uses: Vec<String> = (found[0].uses.iter())
        .map(|used| format!("{}: {}", used.file, used.crates.join(" ")))
        .collect();
    assert_eq!(
        uses,
        [
            "crates/areka-host/src/emo_tests/a.rs: areka-emo log-kit",
            "crates/areka-host/src/emo_tests/b.rs: ",
            "crates/areka-host/src/emo_tests/loose.rs: ",
        ]
    );
}

#[test]
fn crlf_sources_give_the_same_rows() {
    let lf = "use areka_emo::A;\n\nfn f() {}\n";
    let crlf = lf.replace('\n', "\r\n");
    let in_folder = |text| host_rows(&[("src/lib.rs", ""), ("src/emo_tests/a.rs", text)]);

    let found = in_folder(lf);

    assert_eq!(found[0].lines, 3);
    assert_eq!(in_folder(&crlf), found);
}
