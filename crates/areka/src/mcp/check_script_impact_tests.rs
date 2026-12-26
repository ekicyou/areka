//! 段の行の決定論テスト。位置・順・返さない範囲と、本番の仕事が組み立てる本文を固定する。

use std::collections::BTreeMap;
use std::time::Duration;

use areka_mcp::ToolOutcome;
use areka_mcp::tools::outcome;
use areka_parsers::sakura::{Instruction, parse_noted};
use areka_seriko::SkinFacts;

use super::*;
use crate::mcp::check_script::job;

/// （段, 開始, 終了, 綴り）の並び。
fn rows(script: &str) -> Vec<(&'static str, usize, usize, String)> {
    impact_lines(script, &parse_noted(script))
        .into_iter()
        .map(|l| (l.impact, l.start, l.end, l.text))
        .collect()
}

fn row(
    impact: &'static str,
    start: usize,
    end: usize,
    text: &str,
) -> (&'static str, usize, usize, String) {
    (impact, start, end, text.to_owned())
}

/// 本番の仕事が返す結果（ID を 1 つも持たないシェルとバルーンを装着した扱い）。
fn answer(script: &str) -> ToolOutcome {
    let facts = SkinFacts::new(BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    job(script.to_owned(), Some(facts))(Duration::ZERO)
}

#[test]
fn positions_count_characters_after_japanese_text() {
    assert_eq!(
        rows(r"😀こんにちは\![open,file,メモ.txt]さようなら"),
        [row("high", 6, 26, r"\![open,file,メモ.txt]")]
    );
}

#[test]
fn lines_keep_the_order_of_the_script() {
    assert_eq!(
        rows(r"\![updatebymyself]あ\![open,file,a]\![updatebymyself]"),
        [
            row("medium", 0, 18, r"\![updatebymyself]"),
            row("high", 19, 34, r"\![open,file,a]"),
            row("medium", 34, 52, r"\![updatebymyself]"),
        ]
    );
}

#[test]
fn tags_after_the_end_and_quit_tags_are_listed() {
    assert_eq!(
        rows(r"\e\![open,file,a]\-\![updatebymyself]"),
        [
            row("high", 2, 17, r"\![open,file,a]"),
            row("medium", 19, 37, r"\![updatebymyself]"),
        ]
    );
}

#[test]
fn an_unimplemented_tag_answers_the_three_lines() {
    assert_eq!(
        answer(r"\![execute,ping,localhost]"),
        outcome::ok(concat!(
            "1 diagnostics\n",
            r#"{"end":26,"kind":"unknown_command","message":"no part of areka handles this \\! command; playback ignores it","start":0,"text":"\\![execute,ping,localhost]"}"#,
            "\n",
            r#"{"end":26,"impact":"high","start":0,"text":"\\![execute,ping,localhost]"}"#,
        ))
    );
}

/// 引数の無い `\j` は知らないタグとして読み捨てるが、段は綴りで決まるので両方の行が並ぶ。
#[test]
fn a_jump_without_an_argument_has_both_lines() {
    assert_eq!(
        answer(r"\j"),
        outcome::ok(concat!(
            "1 diagnostics\n",
            r#"{"end":2,"kind":"unknown_tag","message":"areka does not know this tag; playback drops it","start":0,"text":"\\j"}"#,
            "\n",
            r#"{"end":2,"impact":"high","start":0,"text":"\\j"}"#,
        ))
    );
}

/// 引数の無い `\![open,file]` は再生で何もしないが、今の診断は引数を診ないので段の行だけが返る。
#[test]
fn open_file_without_an_argument_is_listed() {
    assert_eq!(
        answer(r"\![open,file]"),
        outcome::ok(concat!(
            "0 diagnostics\n",
            r#"{"end":13,"impact":"high","start":0,"text":"\\![open,file]"}"#,
        ))
    );
}

#[test]
fn a_tag_dropped_in_a_parallel_flow_has_both_lines() {
    assert_eq!(
        answer(r"\![parallel,1]\![open,file,a.txt]\![parallel,0]"),
        outcome::ok(concat!(
            "1 diagnostics\n",
            r#"{"end":33,"kind":"ignored","message":"this tag has no effect in a parallel flow; playback drops it","start":14,"text":"\\![open,file,a.txt]"}"#,
            "\n",
            r#"{"end":33,"impact":"high","start":14,"text":"\\![open,file,a.txt]"}"#,
        ))
    );
}

#[test]
fn a_script_inside_a_choice_is_not_listed() {
    let script = r#"\q[開く,"script:\![open,file,a.txt]"]"#;
    let reads = parse_noted(script);
    // 選択肢として読めていないと、0 件が素通りになる。
    assert!(
        matches!(&reads[..], [r] if matches!(r.instruction, Instruction::Choice(_))),
        "{reads:?}"
    );
    assert_eq!(rows(script), []);
}

#[test]
fn low_and_untiered_tags_leave_the_body_unchanged() {
    assert_eq!(
        answer(r"\0\s[-1]こんにちは\w9\![change,ghost,a]\![open]\zz\e"),
        outcome::ok(concat!(
            "2 diagnostics\n",
            r#"{"end":42,"kind":"unknown_command","message":"no part of areka handles this \\! command; playback ignores it","start":34,"text":"\\![open]"}"#,
            "\n",
            r#"{"end":44,"kind":"unknown_tag","message":"areka does not know this tag; playback drops it","start":42,"text":"\\z"}"#,
        ))
    );
}
