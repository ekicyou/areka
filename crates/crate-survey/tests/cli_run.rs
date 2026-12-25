//! 本物の実行ファイルの終了コードと出力先、リポジトリの許す値の表の確かめ。

#[path = "../src/lib_test_support.rs"]
mod lib_test_support;

use std::path::Path;
use std::process::Command;

use crate_survey::{limits, workspace};

use lib_test_support::{Fixture, manifest};

/// `src/` の直下のファイルが 1 個在る、クレート 1 つの見本。
fn sample() -> Fixture {
    let manifest = manifest("a", "");
    Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest),
        ("crates/a/src/lib.rs", ""),
    ])
}

fn limit_of_src_root_files(max: u64) -> String {
    format!(
        "version = 1\n\n[[limit]]\nmetric = \"src_root_files\"\ncrate = \"a\"\nmax = {max}\nreason = \"sample\"\n"
    )
}

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

fn ran(current_dir: &Path, args: &[&str]) -> Ran {
    let output = Command::new(env!("CARGO_BIN_EXE_crate-survey"))
        .args(args)
        .current_dir(current_dir)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Ran {
        code: output.status.code(),
        out: text(output.stdout),
        err: text(output.stderr),
    }
}

/// 終了コードを確かめ、標準出力に何も無く、標準エラーに ASCII の理由が在ることを確かめる。
#[track_caller]
fn assert_refused(ran: Ran, code: i32) {
    assert_eq!((ran.code, &*ran.out), (Some(code), ""), "{}", ran.err);
    assert!(ran.err.starts_with("crate-survey: error: "), "{}", ran.err);
    assert!(ran.err.is_ascii(), "{}", ran.err);
}

fn gate(max: u64) -> Ran {
    let fixture = sample();
    fixture.write("limits.toml", limit_of_src_root_files(max));
    ran(fixture.root(), &["gate", "--limits", "limits.toml"])
}

#[test]
fn gate_within_limits_exits_0() {
    let ran = gate(1);
    assert_eq!((ran.code, &*ran.err), (Some(0), ""), "{}", ran.out);
    assert!(ran.out.contains("0 over"), "{}", ran.out);
}

#[test]
fn gate_over_a_limit_exits_1() {
    let ran = gate(0);
    assert_eq!((ran.code, &*ran.err), (Some(1), ""), "{}", ran.out);
    assert!(ran.out.contains("1 over"), "{}", ran.out);
}

#[test]
fn usage_error_exits_2_without_stdout() {
    let fixture = sample();
    assert_refused(ran(fixture.root(), &["gate", "--unknown"]), 2);
}

#[test]
fn measurement_or_table_error_exits_3_without_stdout() {
    let fixture = sample();
    fixture.write("limits.toml", "version = 2\n");
    assert_refused(ran(fixture.root(), &["gate", "--limits", "limits.toml"]), 3);

    fixture.write("limits.toml", limit_of_src_root_files(0));
    fixture.write("crates/a/src/lib.rs", "fn open() {\n");
    assert_refused(ran(fixture.root(), &["gate", "--limits", "limits.toml"]), 3);
    assert_refused(ran(fixture.root(), &["measure"]), 3);
}

// 表の行は実物のクレートを名指すので、見本でなくリポジトリのクレートの名前で読む。
// 門そのものは回さず、行の数と中身も見ない。
#[test]
fn repository_limits_table_is_readable() {
    let workspace = workspace::load(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let crates: Vec<&str> = workspace.packages.iter().map(|p| p.name.as_str()).collect();
    let path = workspace.root.join("crates/crate-survey/limits.toml");
    let text = std::fs::read_to_string(path).unwrap();
    if let Err(faults) = limits::parse(&text, &crates) {
        panic!("{faults:#?}");
    }
}
