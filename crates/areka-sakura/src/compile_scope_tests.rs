//! `\p[n]` の名指しの台本写像の檻。

use super::test_support::{assert_clear_all_prefix_and_rest, compile};
use super::*;
use crate::contract::{SCOPE_TAG_CARRIER, SURFACE_FOLLOWS_MARK};

fn compile_script(script: &str) -> CompiledTalk {
    compile(&areka_parsers::sakura::parse(script))
}

/// 名指しのキャリアの (actor, 引数) の列。
fn scope_carriers(compiled: &CompiledTalk) -> Vec<(String, Vec<String>)> {
    compiled
        .sheet
        .cues()
        .iter()
        .filter_map(|cue| match &cue.payload {
            CuePayload::Command(cmd) => match cmd.as_command_carrier() {
                Some((name, tokens)) if name == SCOPE_TAG_CARRIER => Some((
                    cue.actor.to_string(),
                    tokens.into_iter().map(str::to_string).collect(),
                )),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn unmarked(actor: &str) -> (String, Vec<String>) {
    (actor.to_string(), vec![])
}

fn marked(actor: &str) -> (String, Vec<String>) {
    (actor.to_string(), vec![SURFACE_FOLLOWS_MARK.to_string()])
}

#[test]
fn naming_scope_two_or_later_emits_one_zero_duration_carrier() {
    let compiled = compile_script(r"\0あ\p[2]い");
    assert_eq!(scope_carriers(&compiled), vec![unmarked("2")]);
    let cues = assert_clear_all_prefix_and_rest(compiled.sheet.cues());
    assert_eq!(cues.len(), 3, "Text・名指し・Text: {cues:?}");
    assert_eq!(cues[1].duration, TimeSpan::ZERO);
    assert_eq!(cues[1].start_time, cues[0].duration, "直前の文字の終わり");
    assert_eq!(
        cues[2].start_time, cues[1].start_time,
        "名指しは時間を進めない"
    );
}

#[test]
fn naming_scope_zero_or_one_emits_no_carrier() {
    for script in [r"\0あ", r"\1あ", r"\p[1]あ", r"\p[0]あ\h\uい"] {
        assert_eq!(scope_carriers(&compile_script(script)), vec![], "{script}");
    }
}

#[test]
fn naming_does_not_change_the_other_cues_or_their_times() {
    let with = compile_script(r"\0あ\_w[100]\p[2]い\0う");
    let without = compile_script(r"\0あ\_w[100]\p[3]い\0う");
    let strip = |c: &CompiledTalk| -> Vec<(TimeSpan, TimeSpan)> {
        c.sheet
            .cues()
            .iter()
            .filter(|cue| {
                !matches!(&cue.payload, CuePayload::Command(cmd)
                    if matches!(cmd.as_command_carrier(), Some((n, _)) if n == SCOPE_TAG_CARRIER))
            })
            .map(|cue| (cue.start_time, cue.duration))
            .collect()
    };
    let plain = compile_script(r"\0あ\_w[100]い\0う");
    assert_eq!(strip(&with), strip(&plain), "名指しを除けば時刻の列は同じ");
    assert_eq!(strip(&without), strip(&plain));
}

#[test]
fn surface_before_text_or_next_naming_marks_the_carrier() {
    assert_eq!(
        scope_carriers(&compile_script(r"\p[2]\s[5]")),
        vec![marked("2")]
    );
    assert_eq!(
        scope_carriers(&compile_script(r"\p[2]\s[-1]")),
        vec![marked("2")],
        "隠す面の指令も印になる"
    );
    assert_eq!(
        scope_carriers(&compile_script(r"\p[2]\n\s[5]")),
        vec![marked("2")],
        "時間を使わない命令は越える"
    );
    assert_eq!(
        scope_carriers(&compile_script(r"\p[2]文字\s[5]")),
        vec![unmarked("2")]
    );
    assert_eq!(
        scope_carriers(&compile_script(r"\p[2]\_w[10]\s[5]")),
        vec![unmarked("2")]
    );
    assert_eq!(
        scope_carriers(&compile_script(r"\p[2]\p[3]\s[5]")),
        vec![unmarked("2"), marked("3")]
    );
    assert_eq!(
        scope_carriers(&compile_script(r"\p[2]\0\s[5]")),
        vec![unmarked("2")],
        "スコープ 0・1 への切り替えでも止まる"
    );
}
