use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::test_support::{gated, ran};
use super::{Exit, run, shown_path};
use crate::lib_test_support::{Fixture, changed_files};

#[track_caller]
fn assert_usage_error(args: &[&str], reason: &str) {
    let fixture = Fixture::new(&[]);
    let before = fixture.snapshot();
    let ran = ran(fixture.root(), args);
    assert_eq!((ran.exit, &*ran.out), (Exit::Usage, ""));
    let first = ran.err.lines().next().unwrap();
    assert_eq!(first, format!("crate-survey: error: {reason}"));
    assert!(ran.err.contains("usage: crate-survey measure"));
    assert!(ran.err.is_ascii());
    let none: [&str; 0] = [];
    assert_eq!(changed_files(&before, &fixture.snapshot()), none);
}

#[test]
fn exit_codes_are_fixed() {
    assert_eq!(Exit::Success as u8, 0);
    assert_eq!(Exit::GateFailed as u8, 1);
    assert_eq!(Exit::Usage as u8, 2);
    assert_eq!(Exit::Failed as u8, 3);
}

#[test]
fn help_goes_to_standard_output() {
    let ran = ran(Path::new("not used"), &["--help"]);
    assert_eq!((ran.exit, &*ran.err), (Exit::Success, ""));
    assert!(ran.out.starts_with("usage: crate-survey measure"));
    assert!(ran.out.contains("crate-survey gate [--limits <path>]"));
    assert!(ran.out.is_ascii());
}

#[test]
fn a_missing_or_unknown_subcommand_is_a_usage_error() {
    assert_usage_error(&[], "no subcommand");
    assert_usage_error(&["count"], "unknown subcommand: count");
    assert_usage_error(&["--out", "x.json"], "unknown subcommand: --out");
    assert_usage_error(&["計測"], r"unknown subcommand: \u{8a08}\u{6e2c}");
}

#[test]
fn unknown_arguments_are_usage_errors() {
    assert_usage_error(&["measure", "--fast"], "unknown argument: --fast");
    assert_usage_error(&["measure", "x.json"], "unknown argument: x.json");
    assert_usage_error(
        &["measure", "--out", "x.json", "y.json"],
        "unknown argument: y.json",
    );
    assert_usage_error(&["gate", "--out", "x.json"], "unknown argument: --out");
    assert_usage_error(&["gate", "x.toml"], "unknown argument: x.toml");
    assert_usage_error(
        &["measure", "--limits", "x.toml"],
        "unknown argument: --limits",
    );
    assert_usage_error(&["--help", "measure", "gate"], "unknown argument: measure");
}

#[test]
fn an_argument_without_a_value_is_a_usage_error() {
    assert_usage_error(&["measure", "--out"], "--out needs a value");
    assert_usage_error(&["measure", "--baseline"], "--baseline needs a value");
    assert_usage_error(&["measure", "--out", ""], "--out needs a value");
    assert_usage_error(&["gate", "--limits"], "--limits needs a value");
    assert_usage_error(
        &["measure", "--out", "--baseline", "x.json"],
        "--out needs a value",
    );
}

#[test]
fn a_repeated_argument_is_a_usage_error() {
    assert_usage_error(
        &["measure", "--out", "a.json", "--out", "a.json"],
        "--out is given twice",
    );
    assert_usage_error(
        &[
            "measure",
            "--baseline",
            "a.json",
            "--out",
            "b.json",
            "--baseline",
            "c.json",
        ],
        "--baseline is given twice",
    );
    assert_usage_error(
        &["gate", "--limits", "a.toml", "--limits", "a.toml"],
        "--limits is given twice",
    );
}

/// 書くか流すかの、どちらかで失敗する出力先。
struct Closed {
    accepts_writes: bool,
}

impl Write for Closed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.accepts_writes {
            Ok(bytes.len())
        } else {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn unwritable_standard_output_is_a_failure() {
    let fixture = gated("version = 1\n");
    for accepts_writes in [false, true] {
        for args in ["--help", "measure", "gate"] {
            let mut err = Vec::new();
            let mut out = Closed { accepts_writes };
            let exit = run(&[args.into()], fixture.root(), &mut out, &mut err);
            assert_eq!(exit, Exit::Failed);
            assert_eq!(
                String::from_utf8(err).unwrap(),
                "crate-survey: error: cannot write to standard output: BrokenPipe\n"
            );
        }
    }
}

#[test]
fn unwritable_standard_error_does_not_change_the_exit() {
    let mut closed = Closed {
        accepts_writes: false,
    };
    let exit = run(&[], Path::new("not used"), &mut Vec::new(), &mut closed);
    assert_eq!(exit, Exit::Usage);
}

#[test]
fn paths_inside_the_workspace_are_shown_from_the_root() {
    let root = Path::new("work");
    let current_dir = root.join("crates").join("a");
    let shown = |given: PathBuf| shown_path(root, &current_dir.join(&given), &given);
    assert_eq!(shown(Path::new("x").join("y.json")), "crates/a/x/y.json");
    assert_eq!(shown(Path::new("..").join("x.json")), "crates/x.json");
    assert_eq!(shown(Path::new(".").join("x.json")), "crates/a/x.json");
    let outside: PathBuf = ["..", "..", "..", "x.json"].iter().collect();
    assert_eq!(shown(outside.clone()), outside.display().to_string());
}
