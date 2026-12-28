//! 引数の列 → 中継の起動か、効かせなかった物とその記録。

use super::*;
use log_capture_kit::{LineFormat, capture_lines};

fn read(args: &[&str]) -> Option<BridgeRequest> {
    let all: Vec<String> = std::iter::once("areka.exe")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    request_from(&all)
}

fn found(value_ignored: bool, options: &[&str], values: usize) -> Option<BridgeRequest> {
    Some(BridgeRequest {
        value_ignored,
        options: options.iter().map(|name| (*name).to_owned()).collect(),
        values,
    })
}

#[test]
fn other_startups_are_not_the_bridge() {
    for args in [
        &[][..],
        &["--ghost", "emo2"],
        &["--help"],
        &["--offline-dump", "x"],
        &["/mcp-bridge"],
        &["-mcp-bridge"],
        &["mcp-bridge"],
        &["--mcp-bridge2"],
        &["--mcp"],
        &["--ghost=--mcp-bridge"],
    ] {
        assert_eq!(read(args), None, "{args:?}");
    }
    assert_eq!(request_from(&[]), None);
    // 先頭は exe なので、名前が同じでも読まない。
    assert_eq!(request_from(&[BridgeCommand::ARG.to_owned()]), None);
}

#[test]
fn the_name_ignores_case_and_its_value_is_not_used() {
    for (arg, value_ignored) in [
        ("--mcp-bridge", false),
        ("--MCP-Bridge", false),
        ("--mcp-bridge=", false),
        ("--mcp-bridge=1", true),
        ("--MCP-BRIDGE=a=b", true),
    ] {
        assert_eq!(read(&[arg]), found(value_ignored, &[], 0), "{arg}");
    }
    assert_eq!(
        read(&["--mcp-bridge=1", "--mcp-bridge"]),
        found(true, &[], 0)
    );
}

#[test]
fn the_bridge_wins_wherever_it_is_written() {
    for (args, options, values) in [
        (&["--help", "--mcp-bridge"][..], &["--help"][..], 0),
        (&["--mcp-bridge", "--help"], &["--help"], 0),
        (
            &["--offline-dump", "x", "--mcp-bridge"],
            &["--offline-dump"],
            1,
        ),
        (
            &["--mcp-bridge", "--offline-dump", "x"],
            &["--offline-dump"],
            1,
        ),
        (&["--option", "--mcp-bridge"], &["--option"], 0),
    ] {
        assert_eq!(read(args), found(false, options, values), "{args:?}");
    }
}

#[test]
fn only_names_are_kept_and_the_rest_is_counted() {
    for (args, options, values) in [
        (&["--password=x"][..], &["--password"][..], 0),
        (&["--password", "x"], &["--password"], 1),
        (&["--Ghost", "あ"], &["--Ghost"], 1),
        (
            &["--ゴースト=あ"],
            &[r"--\u{30b4}\u{30fc}\u{30b9}\u{30c8}"],
            0,
        ),
        (&["/g", "-R", "/?"], &["/g", "-R", "/?"], 0),
        // 短い形の名前か、フォルダや値かを見分けられない物は数えるだけ。
        (&["/c", "/c/foo", "-secret", "-g=x", "-1", "-", ""], &[], 7),
        (&[r"C:\ゴースト\emo2", "balloon"], &[], 2),
    ] {
        let all: Vec<&str> = args.iter().copied().chain(["--mcp-bridge"]).collect();
        assert_eq!(read(&all), found(false, options, values), "{args:?}");
    }
}

#[test]
fn nothing_is_logged_when_nothing_was_ignored() {
    let request = read(&["--mcp-bridge="]).expect("中継になる");
    let ((), log) = capture_lines(LineFormat::LevelFields, || request.log());
    assert_eq!(log, [""; 0]);
}

#[test]
fn warnings_are_ascii_and_never_carry_values() {
    let request = read(&[
        "--MCP-BRIDGE=hidden1",
        "--password=hidden2",
        "--ゴースト",
        r"C:\hidden3\あ",
        "/c/hidden4",
    ])
    .expect("中継になる");
    let ((), log) = capture_lines(LineFormat::LevelFields, || request.log());

    assert_eq!(
        log,
        [
            "level=WARN message=[bridge] the value of --mcp-bridge is ignored",
            r"level=WARN message=[bridge] other arguments are ignored options=--password --\u{30b4}\u{30fc}\u{30b9}\u{30c8} values=2",
        ]
    );
}
