use super::Exit;
use super::test_support::{DEFAULT_LIMITS, fail, gated, ran, succeed};
use crate::lib_test_support::{Fixture, changed_files};

const LOW: &str = "version = 1\n[[limit]]\nmetric = \"hooks\"\nmax = 2\nreason = \"why\"\n";
const HIGH: &str = "version = 1\n[[limit]]\nmetric = \"hooks\"\nmax = 4\nreason = \"why\"\n";
const NOTHING: [&str; 0] = [];

/// 見本を変えずに回し、門の失敗で終わったことを確かめて、標準出力の文を返す。
#[track_caller]
fn over(fixture: &Fixture, args: &[&str]) -> String {
    let before = fixture.snapshot();
    let ran = ran(fixture.root(), args);
    assert_eq!((ran.exit, &*ran.err), (Exit::GateFailed, ""));
    assert_eq!(changed_files(&before, &fixture.snapshot()), NOTHING);
    ran.out
}

#[test]
fn an_empty_table_succeeds_and_writes_nothing() {
    let fixture = gated("version = 1\n");
    let before = fixture.snapshot();
    let out = succeed(fixture.root(), &["gate"]);
    assert_eq!(
        out,
        "gate: 0 limits, 0 over, 0 can be lowered, 0 not in source\n"
    );
    assert_eq!(changed_files(&before, &fixture.snapshot()), NOTHING);
}

#[test]
fn a_row_over_its_limit_fails_the_gate() {
    let fixture = gated(LOW);
    assert_eq!(
        over(&fixture, &["gate"]),
        "OVER   hooks max=2 now=3\n\
         gate: 1 limits, 1 over, 0 can be lowered, 0 not in source\n"
    );
}

#[test]
fn lower_and_absent_rows_do_not_fail_the_gate() {
    let absent = "[[limit]]\nmetric = \"hooks\"\ncrate = \"areka-top\"\nbundle = \"Gone\"\nmax = 1\nreason = \"why\"\n";
    let fixture = gated(&format!("{HIGH}{absent}"));
    let before = fixture.snapshot();
    assert_eq!(
        succeed(fixture.root(), &["gate"]),
        "LOWER  hooks max=4 now=3\n\
         LOWER  hooks crate=areka-top bundle=Gone max=1 now=0\n\
         ABSENT hooks crate=areka-top bundle=Gone max=1 now=0\n\
         gate: 2 limits, 0 over, 2 can be lowered, 1 not in source\n"
    );
    assert_eq!(changed_files(&before, &fixture.snapshot()), NOTHING);
}

#[test]
fn a_given_table_replaces_the_default_and_is_read_from_the_current_folder() {
    let fixture = gated(HIGH);
    fixture.write("crates/areka-top/low.toml", LOW);
    let args = ["gate", "--limits", "low.toml"];
    let given = ran(&fixture.root().join("crates/areka-top"), &args);
    assert_eq!(given.exit, Exit::GateFailed);
    // 既定の置き場は、今のフォルダによらない。
    let default = ran(&fixture.root().join("crates/areka-top"), &["gate"]);
    assert_eq!(default.exit, Exit::Success);
}

#[test]
fn faults_of_the_table_are_all_told_before_the_sources_are_read() {
    let fixture = gated(
        "version = 1\n\
         [[limit]]\nmetric = \"hooks\"\ncrate = \"gone\"\nmax = 0\nreason = \"why\"\n\
         [[limit]]\nmetric = \"dep_edge\"\ncrate = \"areka-mid\"\nto = \"areka_base\"\nkind = \"dev\"\nmax = 0\nreason = \"\"\n",
    );
    fixture.write("crates/areka-base/src/lib.rs", b"\xff");

    let before = fixture.snapshot();
    assert_eq!(
        fail(fixture.root(), &["gate"]),
        "crate-survey: error: invalid limits table crates/crate-survey/limits.toml:\n\
         limit 1 (hooks): crate `gone` is not in the workspace\n\
         limit 2 (dep_edge): crate `areka_base` is not in the workspace\n\
         limit 2 (dep_edge): `reason` is empty\n"
    );
    assert_eq!(changed_files(&before, &fixture.snapshot()), NOTHING);
}

#[test]
fn an_unreadable_table_fails() {
    let fixture = gated("");
    fixture.remove(DEFAULT_LIMITS);
    fixture.write("bytes.toml", b"\xff");
    for (args, path, reason) in [
        (
            &["gate"][..],
            DEFAULT_LIMITS,
            "cannot read: NotFound (os error 2)",
        ),
        (
            &["gate", "--limits", "bytes.toml"],
            "bytes.toml",
            "not valid UTF-8",
        ),
    ] {
        let err = fail(fixture.root(), args);
        assert_eq!(
            err,
            format!("crate-survey: error: invalid limits table {path}:\n{reason}\n")
        );
    }
}

#[test]
fn unreadable_sources_fail_without_a_verdict() {
    let fixture = gated(LOW);
    fixture.write("crates/areka-base/src/lib.rs", b"\xff");
    let err = fail(fixture.root(), &["gate"]);
    assert_eq!(
        err,
        "crate-survey: error: crates/areka-base/src/lib.rs: not valid UTF-8\n"
    );
}
