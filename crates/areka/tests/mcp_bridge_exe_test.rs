//! 建てた `areka.exe` を中継として起こす通しのテスト（共有の本体は areka-mcp-bridge の `common/exe_cases.rs`）。

use std::process::{Command, Stdio};

use areka_mcp::BridgeCommand;
use temp_path_kit::TempPath;

use exe_cases::{answer_lines, initialize, run};

#[path = "../../areka-mcp-bridge/tests/common/exe_cases.rs"]
mod exe_cases;

fn bridge() -> Command {
    let mut command = areka();
    command.arg(BridgeCommand::ARG);
    command
}

fn areka() -> Command {
    Command::new(env!("CARGO_BIN_EXE_areka"))
}

/// ほかの起動オプションと一緒に渡しても中継だけが動く。効かせなかった物は ASCII の警告 2 件で知らせ、
/// 控えは隣の `areka.exe`（自分）の書ける根で決め、フォルダもファイルも作らない。
#[test]
fn other_arguments_are_ignored_with_two_warnings_and_nothing_is_written() {
    let empty = TempPath::under_target("mcp-bridge-exe");
    let mut command = areka();
    command
        .args(["--offline-dump", "x", "--Ghost", "あ", "--MCP-BRIDGE=1"])
        .env(areka_mcp::PORT_ENV, "0")
        .env("AREKA_USER_ROOT", empty.child("user-root"))
        .env("LOCALAPPDATA", empty.child("local"))
        .env("TEMP", empty.child("temp"))
        .env("TMP", empty.child("temp"))
        .env_remove("AREKA_PROFILE_DIR")
        .env_remove("RUST_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let done = run(command, &initialize(1), true, Box::new(|| ()));

    let stderr = &done.stderr;
    assert_eq!(done.code, Some(0), "stderr: {stderr}");
    let answers = answer_lines(&done);
    assert_eq!(answers.len(), 1, "stdout: {}", done.stdout);
    assert_eq!(answers[0]["id"], 1, "stdout: {}", done.stdout);

    let warned: Vec<_> = stderr.lines().filter(|l| l.contains("WARN")).collect();
    let [value, others] = warned[..] else {
        panic!("not exactly two warnings: {stderr}");
    };
    assert!(
        value.contains("[bridge] the value of --mcp-bridge is ignored"),
        "{value}"
    );
    assert!(
        others.contains("[bridge] other arguments are ignored")
            && others.contains("options=--offline-dump --Ghost values=2"),
        "{others}"
    );
    assert!(value.is_ascii() && others.is_ascii(), "{warned:?}");

    let without_cache: Vec<_> = stderr
        .lines()
        .filter(|line| line.contains("running without the cache"))
        .collect();
    let [without_cache] = without_cache[..] else {
        panic!("not exactly one record of running without the cache: {stderr}");
    };
    assert!(
        without_cache.contains("INFO") && without_cache.contains("reason=\"user_root_missing\""),
        "{without_cache}"
    );

    let left: Vec<_> = std::fs::read_dir(empty.path())
        .expect("list the empty folder")
        .map(|entry| entry.expect("an entry of the empty folder").file_name())
        .collect();
    assert!(left.is_empty(), "something was written: {left:?}");
}
