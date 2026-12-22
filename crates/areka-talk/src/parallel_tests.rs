//! 先頭の印の判定（[`is_parallel_script`]）と流れの識別（[`FlowId`]）の検証テスト。

use super::*;

#[test]
fn script_starting_with_the_bare_mark_is_parallel() {
    for script in [
        r"\![parallel]",
        r"\![parallel]\0\s[5]\_w[300]\s[0]",
        r"\![parallel] ",
        "\\![parallel]\r\n\\s[5]",
        r"\![parallel]\![parallel,1]",
        r"\![parallel]あ",
    ] {
        assert!(is_parallel_script(script), "{script:?}");
    }
}

#[test]
fn anything_else_is_not_parallel() {
    for script in [
        "",
        r"\0\![parallel]",
        r"\h\![parallel]",
        r" \![parallel]",
        "\u{3000}\\![parallel]",
        "\t\\![parallel]",
        "\n\\![parallel]",
        "\r\n\\![parallel]",
        "\u{feff}\\![parallel]",
        r"\n\![parallel]",
        r"あ\![parallel]",
        r"\![parallel,1]",
        r"\![parallel,0]",
        r"\![parallel,]",
        r"\![Parallel]",
        r"\![PARALLEL]",
        r"\![ parallel]",
        r"\![parallel ]",
        r"\! [parallel]",
        r"\![para llel]",
        r#"\!["parallel"]"#,
        r"\![parallelx]",
        r"\![parallel",
        r"\[parallel]",
        r"![parallel]",
    ] {
        assert!(!is_parallel_script(script), "{script:?}");
    }
}

#[test]
fn only_the_main_flow_has_a_main_talk() {
    let talk = TalkId(7);
    assert_eq!(FlowId::Main(talk).main_talk(), Some(talk));
    assert_eq!(FlowId::Main(talk).parallel(), None);
    for id in [
        ParallelId::Script(talk),
        ParallelId::Section { talk, index: 1 },
    ] {
        assert_eq!(FlowId::Parallel(id).main_talk(), None);
        assert_eq!(FlowId::Parallel(id).parallel(), Some(id));
    }
}
