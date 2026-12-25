use std::fs;
use std::path::Path;

use temp_path_kit::TempPath;

use super::test_support::{fail, succeed};
use crate::ascii::to_ascii;
use crate::lib_test_support::{Fixture, Snapshot, changed_files};
use crate::report::Report;
use crate::tangle_test_support::tangle;

const DEFAULT_OUT: &str = "target/crate-survey/survey.json";

fn detail(fixture: &Fixture, path: &str) -> Vec<u8> {
    fixture.snapshot().remove(path).unwrap()
}

fn report(json: &[u8]) -> Report {
    Report::from_json(std::str::from_utf8(json).unwrap()).unwrap()
}

/// 要約の 1 行を、空白で区切った並びにする。
fn summary_row<'a>(summary: &'a str, name: &str) -> Vec<&'a str> {
    let mut rows = summary.lines().map(|line| line.split_whitespace());
    let row = rows.find(|row| row.clone().next() == Some(name)).unwrap();
    row.skip(1).collect()
}

#[track_caller]
fn assert_only_changed(fixture: &Fixture, before: &Snapshot, paths: &[&str]) {
    assert_eq!(changed_files(before, &fixture.snapshot()), paths);
}

#[test]
fn measure_writes_only_the_detail_file_at_the_default_place() {
    let fixture = tangle();
    let before = fixture.snapshot();
    let summary = succeed(fixture.root(), &["measure"]);
    assert_only_changed(&fixture, &before, &[DEFAULT_OUT]);
    assert!(summary.ends_with(&format!(
        "diff entries: no baseline\ndetail: {DEFAULT_OUT}\n"
    )));
    assert_eq!(summary_row(&summary, "crates"), ["4"]);
    let report = report(&detail(&fixture, DEFAULT_OUT));
    assert_eq!(report.totals.hooks, 3);
    assert_eq!(report.diff, None);
}

#[test]
fn the_default_place_is_under_the_root_from_any_folder() {
    let fixture = tangle();
    let before = fixture.snapshot();
    let summary = succeed(&fixture.root().join("crates/areka-top/src"), &["measure"]);
    assert_only_changed(&fixture, &before, &[DEFAULT_OUT]);
    assert!(summary.ends_with(&format!("detail: {DEFAULT_OUT}\n")));
}

#[test]
fn given_paths_are_read_from_the_current_folder() {
    let fixture = tangle();
    let current_dir = fixture.root().join("crates").join("areka-top");
    let before = fixture.snapshot();
    let summary = succeed(&current_dir, &["measure", "--out", "out/new.json"]);
    let written = "crates/areka-top/out/new.json";
    assert_only_changed(&fixture, &before, &[written]);
    assert!(summary.ends_with(&format!("detail: {written}\n")));

    let args = [
        "measure",
        "--baseline",
        "out/new.json",
        "--out",
        "../b.json",
    ];
    let summary = succeed(&current_dir, &args);
    assert_only_changed(
        &fixture,
        &before,
        &["crates/areka-top/out/new.json", "crates/b.json"],
    );
    assert!(summary.ends_with("detail: crates/b.json\n"));
}

#[test]
fn a_place_outside_the_workspace_is_shown_as_given() {
    let fixture = tangle();
    let before = fixture.snapshot();
    let outside = TempPath::new("crate-survey-out");
    let file = outside.child("x.json");
    let given = file.to_str().unwrap();
    let summary = succeed(fixture.root(), &["measure", "--out", given]);
    assert_only_changed(&fixture, &before, &[]);
    assert!(summary.ends_with(&to_ascii(&format!("detail: {given}\n"))));
    assert_eq!(report(&fs::read(&file).unwrap()).totals.crates, 4);
}

#[test]
fn measuring_twice_gives_the_same_bytes() {
    let fixture = tangle();
    let first = succeed(fixture.root(), &["measure"]);
    let first_detail = detail(&fixture, DEFAULT_OUT);
    assert_eq!(succeed(fixture.root(), &["measure"]), first);
    assert_eq!(detail(&fixture, DEFAULT_OUT), first_detail);
    let text = String::from_utf8(first_detail).unwrap();
    assert!(!text.contains(fixture.root().file_name().unwrap().to_str().unwrap()));
}

#[test]
fn line_endings_of_the_sources_do_not_matter() {
    let fixture = tangle();
    succeed(fixture.root(), &["measure"]);
    let with_lf = detail(&fixture, DEFAULT_OUT);
    for (path, contents) in fixture.snapshot() {
        if path.ends_with(".rs") {
            let text = String::from_utf8(contents).unwrap();
            fixture.write(&path, text.replace('\n', "\r\n"));
        }
    }
    succeed(fixture.root(), &["measure"]);
    assert_eq!(detail(&fixture, DEFAULT_OUT), with_lf);
}

#[test]
fn the_baseline_may_be_the_file_that_is_replaced() {
    let fixture = tangle();
    succeed(fixture.root(), &["measure"]);
    fixture.write("crates/areka-mid/src/lib.rs", "pub use areka_base::Kind;\n");
    let args = ["measure", "--baseline", DEFAULT_OUT];
    let summary = succeed(fixture.root(), &args);
    assert_eq!(summary_row(&summary, "reexports_prod"), ["1", "2", "-1"]);
    assert_eq!(summary_row(&summary, "crates"), ["4", "4", "0"]);
    let written = report(&detail(&fixture, DEFAULT_OUT));
    assert_eq!(written.totals.reexports_prod, 1);
    let diff = written.diff.unwrap();
    let removed: Vec<_> = diff.removed.iter().map(|entry| &*entry.section).collect();
    assert!(removed.contains(&"reexport"), "{removed:?}");

    // 前のファイルに在る差は、次の差に混ざらない。
    let summary = succeed(fixture.root(), &args);
    assert!(summary.contains("diff entries: 0 changed, 0 added, 0 removed, 0 moved\n"));
}

#[test]
fn a_worse_number_is_still_a_success() {
    let fixture = tangle();
    succeed(fixture.root(), &["measure"]);
    let source = "pub use areka_base::Id;\npub use areka_mid::Kind;\n";
    fixture.write("crates/areka-tool/src/main.rs", source);
    let summary = succeed(fixture.root(), &["measure", "--baseline", DEFAULT_OUT]);
    assert_eq!(summary_row(&summary, "reexports_prod"), ["4", "2", "2"]);
}

#[test]
fn an_unusable_baseline_fails_before_the_sources_are_read() {
    let fixture = tangle();
    fixture.write("crates/areka-base/src/lib.rs", b"\xff");
    fixture.write("broken.json", "{");
    fixture.write("version.json", "{\"format_version\": 2}");
    fixture.write("bytes.json", b"\xff");
    let before = fixture.snapshot();
    for (file, reason) in [
        ("broken.json", "not valid JSON at line 1 column 1"),
        (
            "version.json",
            "format version 2 is not supported (expected 1)",
        ),
        ("bytes.json", "not valid UTF-8"),
        ("missing.json", "cannot read: NotFound (os error 2)"),
    ] {
        let err = fail(fixture.root(), &["measure", "--baseline", file]);
        assert_eq!(
            err,
            format!("crate-survey: error: cannot use baseline {file}: {reason}\n")
        );
    }
    assert_only_changed(&fixture, &before, &[]);
}

#[test]
fn unreadable_sources_are_all_named_and_nothing_is_written() {
    let fixture = tangle();
    fixture.write("crates/areka-base/src/lib.rs", b"\xff");
    fixture.write("crates/areka-mid/src/lib.rs", b"\xff");
    let before = fixture.snapshot();
    let err = fail(fixture.root(), &["measure"]);
    assert_eq!(
        err,
        "crate-survey: error: crates/areka-base/src/lib.rs: not valid UTF-8\n\
         crates/areka-mid/src/lib.rs: not valid UTF-8\n"
    );
    assert_only_changed(&fixture, &before, &[]);
}

#[test]
fn a_failed_measurement_keeps_the_previous_detail_file() {
    let fixture = tangle();
    succeed(fixture.root(), &["measure"]);
    fixture.write("crates/areka-base/src/lib.rs", "pub mod gone;\n");
    let before = fixture.snapshot();
    let err = fail(fixture.root(), &["measure", "--baseline", DEFAULT_OUT]);
    assert!(err.contains("file not found for module gone"), "{err}");
    assert_only_changed(&fixture, &before, &[]);
}

#[test]
fn an_unreadable_workspace_fails_without_writing() {
    let fixture = tangle();
    fixture.write("Cargo.toml", "[workspace");
    let before = fixture.snapshot();
    let err = fail(fixture.root(), &["measure"]);
    assert!(err.contains("cargo metadata failed"), "{err}");
    assert_only_changed(&fixture, &before, &[]);
}

#[test]
fn an_unwritable_place_fails_without_a_summary() {
    let fixture = tangle();
    let before = fixture.snapshot();
    let out = Path::new("Cargo.toml").join("x.json");
    let args = ["measure", "--out", out.to_str().unwrap()];
    let err = fail(fixture.root(), &args);
    assert!(
        err.contains("cannot write ") && err.contains("x.json"),
        "{err}"
    );
    assert_only_changed(&fixture, &before, &[]);
}
