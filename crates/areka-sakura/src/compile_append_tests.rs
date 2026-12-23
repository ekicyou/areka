//! 追記 `\C`・選択肢の待ちの期限なし `\*`・引き継いだ選択肢の待ちの組み立ての檻。
//!
//! 1. 先頭の `\C` だけが、全消しの代わりに追記の合図を順番 0 に 1 つ置く。
//! 2. `\*` は合図を作らず、選択待ちの区切りの値だけを変える。
//! 3. 引き継ぎがあれば、選択肢が無くても選択待ちの区切りを最後に 1 つ置く。
//! 4. strict の組み立ても同じ合図の列を作り、追記の合図は `\C` の範囲を持つ。

use super::test_support::{assert_clear_all_prefix_and_rest, assert_cues_eq, barrier_of};
use super::*;
use crate::contract::APPEND_TAG_CARRIER;
use areka_parsers::sakura::{parse, parse_noted};
use dola::time::testing::delta_ms;

fn talk_of(script: &str, carry: Option<&ChoiceCarry>) -> CompiledTalk {
    compile_carrying(&parse(script), &SystemVarSnapshot::default(), carry)
}

fn cues_of(script: &str) -> Vec<Cue> {
    talk_of(script, None).sheet.cues().to_vec()
}

fn carry(timeout_directive: Option<TimeDelta>) -> ChoiceCarry {
    ChoiceCarry {
        timeout_directive,
        ..Default::default()
    }
}

fn is_append(cue: &Cue) -> bool {
    matches!(&cue.payload, CuePayload::Command(cmd)
        if cmd.as_command_carrier() == Some((APPEND_TAG_CARRIER, vec![])))
}

/// 先頭が追記の合図（時刻 0・長さ 0・スコープ 0）で、ほかに追記の合図も全消しも無いことを
/// 確かめ、後ろの合図を返す。
fn assert_append_prefix_and_rest<'a>(cues: &'a [Cue], script: &str) -> &'a [Cue] {
    let (head, rest) = cues.split_first().expect("合図がある");
    assert!(is_append(head), "{script}: 先頭は追記の合図: {head:?}");
    assert_eq!(head.actor, ActorKey::from("0"), "{script}");
    assert_eq!(head.start_time, TimeSpan::ZERO, "{script}");
    assert_eq!(head.duration, TimeSpan::ZERO, "{script}");
    for cue in rest {
        assert!(!is_append(cue), "{script}: 追記の合図は 1 つ");
        assert_ne!(
            cue.payload,
            CuePayload::Command(CueCommand::ClearAll),
            "{script}: 全消しは無い"
        );
    }
    rest
}

/// 選択待ちの区切りの値の列（区切りが最後に無ければ赤）。
fn choice_barrier(cues: &[Cue], script: &str) -> Option<TimeDelta> {
    let barriers = cues
        .iter()
        .filter(|c| matches!(c.payload, CuePayload::Barrier(_)))
        .count();
    assert_eq!(barriers, 1, "{script}: 区切りは 1 つ");
    match barrier_of(cues.last().unwrap()) {
        BarrierKind::WaitForChoice { timeout } => *timeout,
        other => panic!("{script}: 最後が選択待ちの区切りでない: {other:?}"),
    }
}

#[test]
fn leading_append_replaces_the_clear_all() {
    for body in ["DE", r"\1DE\s[3]", r"\w9D\n\cE", r"\![nosuch]"] {
        let script = format!(r"\C{body}\e");
        let cues = cues_of(&script);
        let plain = cues_of(&format!(r"{body}\e"));
        assert_cues_eq(
            assert_append_prefix_and_rest(&cues, &script),
            assert_clear_all_prefix_and_rest(&plain),
            &script,
        );
    }
}

/// 追記の合図が 1 つあるので、字の無い追記の台本も即座に終わる空の台本にならない。
#[test]
fn bare_append_keeps_one_cue() {
    for (script, end) in [
        (r"\C", TalkEndReason::Ended),
        (r"\C\e", TalkEndReason::Ended),
        (r"\C\-", TalkEndReason::Quit),
        (r"\C\C\e", TalkEndReason::Ended),
    ] {
        let talk = talk_of(script, None);
        assert!(assert_append_prefix_and_rest(talk.sheet.cues(), script).is_empty());
        assert_eq!(talk.end, end, "{script}");
    }
}

#[test]
fn append_past_the_head_does_nothing() {
    for (script, plain) in [
        (r"\s[0]\CFGH\e", r"\s[0]FGH\e"),
        (r"\*\CFGH\e", r"FGH\e"),
        // `\*` も字を 2 つの命令に分けるので、合図の区切れ目がそろう。
        (r"XY\CZ\e", r"XY\*Z\e"),
    ] {
        let cues = cues_of(script);
        assert_clear_all_prefix_and_rest(&cues);
        assert!(!cues.iter().any(is_append), "{script}");
        assert_cues_eq(&cues, &cues_of(plain), script);
    }
    assert!(cues_of(r"\e\C").is_empty(), r"\e の後ろは読まない");
}

/// `\C` の無い台本の頭の全消しは今までどおり（指令だけでも置き、合図が無ければ置かない）。
#[test]
fn clear_all_condition_without_append_is_unchanged() {
    for script in [
        r"\![get,property,OnX,a]\e",
        r"\![bind,a,b,1]\e",
        r"\s[1]\e",
        r"\n\e",
        r"\q[題,ID]\e",
        "あ",
    ] {
        assert!(!assert_clear_all_prefix_and_rest(&cues_of(script)).is_empty());
    }
    for script in ["", r"\e", r"\-", r"\*", r"\*\e"] {
        assert!(cues_of(script).is_empty(), "{script}");
    }
}

/// ぱすたが台詞の後に返す、窓の位置と重なりを直す台本。
#[test]
fn pasta_restack_script_keeps_the_balloon_and_every_command() {
    let script = concat!(
        r"\C\1\s[10]\![move,--X=0,--Y=0,--time=0,--base=0,--base-offset=left.top,",
        r"--move-offset=left.top,--option=ignore-sticky-window]\0\![reset,zorder]",
        r"\![set,zorder,s0,b0,s1]\![set,windowstate,!stayontop]",
        r"\![get,property,OnPastaShellScale,currentghost.scope(0).scaling,",
        r"currentghost.scope(0).currentmonitor.dpi]\e",
    );
    let cues = cues_of(script);
    let shapes: Vec<(String, String)> = assert_append_prefix_and_rest(&cues, script)
        .iter()
        .map(|c| {
            assert_eq!((c.start_time, c.duration), (TimeSpan::ZERO, TimeSpan::ZERO));
            let shape = match &c.payload {
                CuePayload::Command(CueCommand::Emote { key }) => format!("emote:{key}"),
                CuePayload::Command(cmd) => {
                    let (name, args) = cmd.as_command_carrier().expect("汎用の合図");
                    format!("{name},{}", args.join(","))
                }
                other => panic!("区切りは無い: {other:?}"),
            };
            (c.actor.as_str().to_string(), shape)
        })
        .collect();
    let want = [
        ("1", "emote:10"),
        (
            "1",
            "move,--X=0,--Y=0,--time=0,--base=0,--base-offset=left.top,--move-offset=left.top,--option=ignore-sticky-window",
        ),
        ("0", "reset,zorder"),
        ("0", "set,zorder,s0,b0,s1"),
        ("0", "set,windowstate,!stayontop"),
        (
            "0",
            "get,property,OnPastaShellScale,currentghost.scope(0).scaling,currentghost.scope(0).currentmonitor.dpi",
        ),
    ];
    assert_eq!(shapes, want.map(|(a, s)| (a.to_string(), s.to_string())));
}

#[test]
fn no_choice_timeout_sets_only_the_barrier_value() {
    let zero = Some(delta_ms(0));
    for (script, want) in [
        (r"\q[題,ID]\e", None),
        (r"\*\q[題,ID]\e", zero),
        (r"\q[題,ID]\*\e", zero),
        (r"\q[題,ID]\e\*", None),
        (r"\C\q[題,ID]\*\e", zero),
        (
            r"\*\![set,choicetimeout,1500]\q[題,ID]",
            Some(delta_ms(1500)),
        ),
        (r"\![set,choicetimeout,1500]\*\q[題,ID]", zero),
        (r"\*\q[題,ID]\![set,choicetimeout]", None),
        (r"\*\q[題,ID]\![set,choicetimeout,abc]", None),
    ] {
        assert_eq!(choice_barrier(&cues_of(script), script), want, "{script}");
    }
    let mut with = cues_of(r"あ\*\q[題,ID]\e");
    let mut without = cues_of(r"あ\q[題,ID]\e");
    with.pop();
    without.pop();
    assert_cues_eq(&with, &without, "区切りのほかの合図");
}

/// `\*` は次の台本へ残らない。
#[test]
fn no_choice_timeout_does_not_leak_into_the_next_script() {
    let first = r"\q[題,ID]\*\e";
    let next = r"\q[次,ID2]\e";
    assert_eq!(
        choice_barrier(&cues_of(first), first),
        Some(TimeDelta::ZERO)
    );
    assert_eq!(choice_barrier(&cues_of(next), next), None);
}

#[test]
fn no_choice_timeout_without_choices_changes_nothing() {
    assert_cues_eq(
        &cues_of(r"\s[0]\*あ\w9\e"),
        &cues_of(r"\s[0]あ\w9\e"),
        "選択肢の無い台本",
    );
}

/// 引き継ぎがあれば選択肢が無くても区切りを最後に置く。値は台本の指定、無ければ引き継いだ値。
#[test]
fn carry_puts_the_barrier_and_supplies_the_unwritten_value() {
    let held = Some(delta_ms(3000));
    for (script, carried, want) in [
        (r"\C\e", held, held),
        (r"\Cあ\e", held, held),
        (r"\Cあ\e", None, None),
        (r"\C\q[題,ID]\e", held, held),
        (r"\Cあ\*\e", held, Some(delta_ms(0))),
        (r"\C\![set,choicetimeout,700]\e", held, Some(delta_ms(700))),
        // 既定へ戻す指定は「書かれていない」と違い、引き継いだ値を使わない。
        (r"\C\![set,choicetimeout]\e", held, None),
        (r"\C\![set,choicetimeout,abc]\e", held, None),
    ] {
        let cues = talk_of(script, Some(&carry(carried))).sheet.cues().to_vec();
        assert_eq!(choice_barrier(&cues, script), want, "{script}");
        let last = cues.last().unwrap();
        let end = cues.iter().map(|c| c.start_time + c.duration).max();
        assert_eq!(Some(last.start_time), end, "{script}: 区切りは表示の後");
        assert_append_prefix_and_rest(&cues, script);
    }
    let script = r"\Cあ\e";
    let none = cues_of(script);
    assert!(
        none.iter()
            .all(|c| matches!(c.payload, CuePayload::Command(_))),
        "引き継ぎが無ければ区切りも無い"
    );
}

struct Accepting;

impl StrictJudges for Accepting {
    fn command_handled(&self, name: &str, _: Option<&str>) -> bool {
        name != "nosuch"
    }
    fn font(&self, _: &[String]) -> Option<DetectionPoint> {
        None
    }
}

/// strict でも同じ合図の列になり、追記の合図は `\C` の範囲を持つ順番 0、控えの順番はずれない。
#[test]
fn strict_append_keeps_cues_spans_and_order() {
    let script = r"\Cあ\*\![nosuch]\q[題,ID]\C\x";
    let held = carry(Some(delta_ms(3000)));
    for carry in [None, Some(&held)] {
        let (talk, trace, _) = compile_strict(
            &parse_noted(script),
            &SystemVarSnapshot::default(),
            &Accepting,
            carry,
        );
        assert_cues_eq(
            talk.sheet.cues(),
            talk_of(script, carry).sheet.cues(),
            script,
        );
        let spans: Vec<_> = trace
            .cue_spans
            .iter()
            .map(|s| s.clone().map(|s| &script[s]))
            .collect();
        assert_eq!(
            spans,
            [
                Some(r"\C"),
                Some("あ"),
                Some(r"\![nosuch]"),
                Some(r"\q[題,ID]")
            ]
        );
        let found: Vec<_> = trace
            .pending
            .iter()
            .map(|(at, point, span)| (*at, *point, &script[span.clone()]))
            .collect();
        assert_eq!(
            found,
            [
                (2, DetectionPoint::CommandUnhandled, r"\![nosuch]"),
                (4, DetectionPoint::ReadUnknownTag, r"\x"),
            ]
        );
    }
    // 選択肢の無い追記でも、引き継ぎの区切りは strict と同じ所に立つ。
    let (talk, trace, _) = compile_strict(
        &parse_noted(r"\Cあ\e"),
        &SystemVarSnapshot::default(),
        &Accepting,
        Some(&held),
    );
    assert_cues_eq(
        talk.sheet.cues(),
        talk_of(r"\Cあ\e", Some(&held)).sheet.cues(),
        "引き継ぎ",
    );
    assert_eq!(trace.cue_spans.len(), 2, "区切りは数えない");
}

/// どこに書いても、読み捨ての記録もほかの警告も残さない。
#[test]
fn append_and_no_choice_timeout_leave_no_record() {
    let (_, events) = log_capture_kit::capture(|| cues_of(r"\C\*あ\C\*\q[題,ID]\e"));
    assert!(events.is_empty(), "{events:?}");
}
