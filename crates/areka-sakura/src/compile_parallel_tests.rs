//! パラレルの区間とパラレルの 1 本の組み立ての檻。

use super::test_support::{barrier_of, compile};
use super::*;
use crate::strict::StrictJudges;
use areka_parsers::sakura::{parse, parse_noted};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

fn compiled(script: &str) -> CompiledTalk {
    compile(&parse(script))
}

fn parallel(script: &str) -> CueSheet {
    compile_parallel(&parse(script))
}

/// 合図の列を「スコープ@開始ミリ秒 中身」で書く（長さが 0 でなければ `+長さ`）。
fn rows(sheet: &CueSheet) -> Vec<String> {
    sheet.cues().iter().map(row).collect()
}

fn row(cue: &Cue) -> String {
    let what = match &cue.payload {
        CuePayload::Command(CueCommand::Text(text)) => text.clone(),
        CuePayload::Command(CueCommand::Emote { key }) => format!("s{key}"),
        CuePayload::Command(command) => match command.as_command_carrier() {
            Some((name, args)) => format!("{name}({})", args.join(",")),
            None => format!("{command:?}"),
        },
        other => format!("{other:?}"),
    };
    let start = cue.start_time.to_std().as_millis();
    match cue.duration.to_std().as_millis() {
        0 => format!("{}@{start} {what}", cue.actor),
        length => format!("{}@{start}+{length} {what}", cue.actor),
    }
}

/// 警告の `event` と、`key` の欄の値。
fn warnings<'a>(events: &'a [CapturedEvent], key: &str) -> Vec<(&'a str, String)> {
    events
        .iter()
        .filter(|event| event.level == Level::WARN)
        .map(|event| {
            (
                event.field_str("event").expect("event"),
                event
                    .field_str(key)
                    .or(event.field(key))
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect()
}

#[test]
fn section_waits_do_not_advance_the_main_time() {
    let talk =
        compiled(r"ab\p[2]\![parallel,1]\s[12]\_w[200]\s[10]\_w[200]\s[12]\![parallel,0]\0\s[5]cd");
    assert_eq!(
        rows(&talk.sheet),
        [
            "0@0 ClearAll",
            "0@0+100 ab",
            &format!("2@100 {}", naming(true)),
            "2@100 parallel(1)",
            "0@100 s5",
            "0@100+100 cd",
        ]
    );
    assert_eq!(talk.sections.len(), 1);
    assert_eq!(
        rows(&talk.sections[0]),
        [
            "2@0 s12",
            "2@0+200 Wait",
            "2@200 s10",
            "2@200+200 Wait",
            "2@400 s12"
        ]
    );
}

/// 名指しの合図の中身（印の有無つき）。
fn naming(surface_follows: bool) -> String {
    let mark = if surface_follows {
        SURFACE_FOLLOWS_MARK
    } else {
        ""
    };
    format!("{SCOPE_TAG_CARRIER}({mark})")
}

#[test]
fn sections_are_kept_in_the_order_of_their_start_cues() {
    let talk = compiled(
        r"\![parallel,1]\s[1]\![parallel,0]ab\![parallel,1]\_w[10]\![parallel,0]\1\![parallel,1]\s[3]\![parallel,0]",
    );
    assert_eq!(
        rows(&talk.sheet),
        [
            "0@0 ClearAll",
            "0@0 parallel(1)",
            "0@0+100 ab",
            "0@100 parallel(1)",
            "1@100 parallel(1)",
        ]
    );
    let sections: Vec<_> = talk.sections.iter().map(rows).collect();
    assert_eq!(sections, [["0@0 s1"], ["0@0+10 Wait"], ["1@0 s3"]]);
}

#[test]
fn section_inherits_the_scope_and_gives_it_back() {
    let talk = compiled(r"\1\![parallel,1]\s[1]\0\s[2]\p[3]\s[3]\![parallel,0]ab");
    assert_eq!(
        rows(&talk.sections[0]),
        [
            "1@0 s1",
            "0@0 s2",
            &format!("3@0 {}", naming(true)),
            "3@0 s3"
        ]
    );
    assert_eq!(
        rows(&talk.sheet),
        ["0@0 ClearAll", "1@0 parallel(1)", "1@0+100 ab"]
    );
}

#[test]
fn unclosed_section_runs_to_the_end_of_the_script() {
    let talk = compiled(r"ab\![parallel,1]\s[1]cd\s[2]");
    assert_eq!(
        rows(&talk.sheet),
        ["0@0 ClearAll", "0@0+100 ab", "0@100 parallel(1)"]
    );
    assert_eq!(rows(&talk.sections[0]), ["0@0 s1", "0@0 s2"]);
    assert_eq!(talk.end, TalkEndReason::Ended);
}

#[test]
fn end_tag_in_a_section_ends_the_whole_script() {
    let talk = compiled(r"ab\![parallel,1]\s[1]\e\s[2]\![parallel,0]cd\-");
    assert_eq!(
        rows(&talk.sheet),
        ["0@0 ClearAll", "0@0+100 ab", "0@100 parallel(1)"]
    );
    assert_eq!(rows(&talk.sections[0]), ["0@0 s1"]);
    assert_eq!(talk.end, TalkEndReason::Ended);
}

#[test]
fn section_without_cues_leaves_only_a_debug_record() {
    for body in ["", r"\0\1", "字", r"\-", r"\e"] {
        let (talk, events) = capture(|| compiled(&format!(r"\![parallel,1]{body}\![parallel,0]")));
        assert!(talk.sheet.is_empty(), "{body}");
        assert!(talk.sections.is_empty(), "{body}");
        let empty: Vec<_> = events
            .iter()
            .filter(|event| event.field_str("event") == Some("parallel_section_empty"))
            .collect();
        assert_eq!(empty.len(), 1, "{body}: {events:?}");
        assert_eq!(empty[0].level, Level::DEBUG, "{body}");
    }
}

#[test]
fn clear_all_is_put_only_on_the_main_sheet() {
    let only_section = compiled(r"\![parallel,1]\s[1]\![parallel,0]");
    assert_eq!(
        rows(&only_section.sheet),
        ["0@0 ClearAll", "0@0 parallel(1)"]
    );
    assert_eq!(rows(&only_section.sections[0]), ["0@0 s1"]);

    let append = compiled(r"\C\![parallel,1]\s[1]\![parallel,0]");
    assert_eq!(
        rows(&append.sheet),
        [
            format!("0@0 {APPEND_TAG_CARRIER}()").as_str(),
            "0@0 parallel(1)"
        ]
    );
    assert_eq!(rows(&append.sections[0]), ["0@0 s1"]);

    assert_eq!(rows(&parallel(r"\![parallel]\s[1]")), ["0@0 s1"]);
}

#[test]
fn quit_and_choice_timeouts_in_a_section_do_not_touch_the_main_talk() {
    let timeout = |script: &str| {
        let talk = compiled(script);
        assert_eq!(talk.end, TalkEndReason::Ended, "{script}");
        barrier_of(talk.sheet.cues().last().expect("cue")).clone()
    };
    let written = BarrierKind::WaitForChoice {
        timeout: Some(TimeDelta::from_millis_saturating(500)),
    };
    for inside in [r"\*", r"\![set,choicetimeout,900]", r"\-"] {
        assert_eq!(
            timeout(&format!(
                r"\![set,choicetimeout,500]\q[題,ID]\![parallel,1]\s[1]{inside}\s[2]\![parallel,0]"
            )),
            written,
            "{inside}"
        );
        assert_eq!(
            timeout(&format!(
                r"\q[題,ID]\![parallel,1]\s[1]{inside}\![parallel,0]"
            )),
            BarrierKind::WaitForChoice { timeout: None },
            "{inside}"
        );
    }
    let after = compiled(r"\![parallel,1]\s[1]\-\s[2]\![parallel,0]ab\-cd");
    assert_eq!(rows(&after.sections[0]), ["0@0 s1", "0@0 s2"]);
    assert_eq!(after.end, TalkEndReason::Quit);
    assert_eq!(after.sheet.cues().len(), 3);
}

#[test]
fn choice_in_a_section_does_not_make_the_main_talk_wait() {
    let talk = compiled(r"\![parallel,1]\s[1]\q[題,ID]\![parallel,0]ab");
    assert_eq!(
        rows(&talk.sheet),
        ["0@0 ClearAll", "0@0 parallel(1)", "0@0+100 ab"]
    );
}

#[test]
fn naming_looks_past_the_open_mark_for_a_surface() {
    let marks = |sheet: &CueSheet| -> Vec<bool> {
        rows(sheet)
            .iter()
            .filter(|row| row.contains(SCOPE_TAG_CARRIER))
            .map(|row| row.ends_with(&naming(true)))
            .collect()
    };
    for (script, main, section) in [
        (r"\p[2]\![parallel,1]\s[20]\![parallel,0]", true, None),
        (r"\p[2]\![parallel,1]字\-\s[20]\![parallel,0]", true, None),
        (
            r"\p[2]\![parallel,1]\_w[10]\s[20]\![parallel,0]",
            false,
            None,
        ),
        (
            r"\p[2]\![parallel,1]\_w[10]\![parallel,0]\s[20]",
            true,
            None,
        ),
        (r"\p[2]\![parallel,1]\s[20]\e\![parallel,0]", true, None),
        (
            r"\p[2]\![parallel,1]\_w[10]\e\![parallel,0]\s[20]",
            false,
            None,
        ),
        (
            r"\p[2]\![parallel,1]\p[3]\s[5]\![parallel,0]ab",
            false,
            Some(true),
        ),
        (
            r"\p[2]\![parallel,1]\p[3]\![parallel,0]\s[20]",
            true,
            Some(false),
        ),
    ] {
        let talk = compiled(script);
        assert_eq!(marks(&talk.sheet), [main], "{script}");
        assert_eq!(
            marks(&talk.sections[0]),
            section.into_iter().collect::<Vec<_>>(),
            "{script}"
        );
    }
    assert_eq!(marks(&parallel(r"\![parallel]\p[2]字\s[20]")), [true]);
}

#[test]
fn anchors_pair_without_the_section() {
    let (talk, events) =
        capture(|| compiled(r"\_a[x]ab\![parallel,1]\s[1]\_a[y]\_a\_a\![parallel,0]cd\_aef"));
    let kinds: Vec<_> = talk
        .sheet
        .cues()
        .iter()
        .filter(|cue| {
            matches!(
                cue.payload,
                CuePayload::Command(CueCommand::AnchorBegin { .. } | CueCommand::AnchorEnd)
            )
        })
        .map(|cue| cue.start_time.to_std().as_millis())
        .collect();
    assert_eq!(kinds, [0, 200]);
    assert_eq!(
        warnings(&events, "tag"),
        vec![("parallel_tag_discarded", r"\_a".to_string()); 3]
    );
}

#[test]
fn anchor_left_open_is_closed_on_the_main_sheet() {
    let talk = compiled(r"\1\_a[x]ab\![parallel,1]\0\s[1]\e");
    let last = talk.sheet.cues().last().expect("cue");
    assert_eq!(row(last), "1@100 AnchorEnd");
    assert_eq!(rows(&talk.sections[0]), ["0@0 s1"]);
}

#[test]
fn synchronous_move_waits_on_the_sheet_it_is_written_in() {
    let command = r"\![move,--X=1,--time=100,--event=OnMoved]";
    let barrier = |sheet: &CueSheet| {
        sheet
            .cues()
            .iter()
            .filter(|cue| cue.payload == CuePayload::Barrier(BarrierKind::WaitForRelease))
            .map(|cue| cue.start_time.to_std().as_millis())
            .collect::<Vec<_>>()
    };
    let talk = compiled(&format!(r"\![parallel,1]{command}\s[1]\![parallel,0]ab"));
    assert_eq!(barrier(&talk.sheet), [0u128; 0]);
    assert_eq!(barrier(&talk.sections[0]), [100]);
    assert_eq!(talk.sheet.cues()[2].start_time, TimeSpan::ZERO);
    assert_eq!(
        rows(&talk.sections[0]).last().map(String::as_str),
        Some("0@100 s1")
    );
    assert_eq!(
        barrier(&parallel(&format!(r"\![parallel]{command}\s[1]"))),
        [100]
    );
}

#[test]
fn parallel_script_starts_at_scope_zero_without_the_head_mark() {
    let sheet = parallel(r"\![parallel]\s[1]字\_w[300]\1\s[2]\e\s[3]");
    assert_eq!(rows(&sheet), ["0@0 s1", "0@0+300 Wait", "1@300 s2"]);
    for nothing in [
        r"\![parallel]",
        r"\![parallel]字\q[題,ID]\*",
        r"\![parallel]\e\s[1]",
    ] {
        assert!(parallel(nothing).is_empty(), "{nothing}");
    }
}

#[test]
fn applied_tag_without_a_receiver_keeps_the_existing_record() {
    let (sheet, events) = capture(|| parallel(r"\![parallel]\i[1]\![anim,1]\s[1]"));
    assert_eq!(rows(&sheet), ["0@0 anim(1)", "0@0 s1"]);
    assert_eq!(
        warnings(&events, "head"),
        [("raw_ignored", r"\i[1]".to_string())]
    );
}

#[test]
fn each_discarded_tag_leaves_one_warning_with_its_name() {
    let body = r"あい\_u[0x3046]\s[1]え%usernameお\n\c\_l[1,2]\b[2]\f[bold,1]\q[題,ID]\_a[x]\_a\-\_u[0]\C\*\![raise,OnX,1]\![*]\j[http://a/]";
    let names = [
        "text",
        "text",
        "%username",
        "text",
        r"\n",
        r"\c",
        r"\_l",
        r"\b",
        r"\f",
        r"\q",
        r"\_a",
        r"\_a",
        r"\-",
        r"\_u",
        r"\C",
        r"\*",
        r"\![raise,OnX]",
        r"\![*]",
        r"\j",
    ]
    .map(|name| ("parallel_tag_discarded", name.to_string()));
    let (talk, events) = capture(|| compiled(&format!(r"\![parallel,1]{body}\![parallel,0]")));
    assert_eq!(warnings(&events, "tag"), names);
    assert_eq!(rows(&talk.sections[0]), ["0@0 s1"]);

    let (sheet, events) = capture(|| parallel(&format!(r"\![parallel]{body}")));
    assert_eq!(warnings(&events, "tag"), names);
    assert_eq!(rows(&sheet), ["0@0 s1"]);
}

#[test]
fn neighbouring_text_instructions_are_one_run() {
    let head = parse(r"\![parallel]").remove(0);
    let text = |s: &str| Instruction::Text(s.to_string());
    let (_, events) = capture(|| compile_parallel(&[head, text("あ"), text("い")]));
    assert_eq!(warnings(&events, "tag").len(), 1);
}

#[test]
fn misplaced_marks_leave_one_warning_with_the_reason() {
    let mark = |reason: &str| ("parallel_mark_discarded", reason.to_string());
    for (script, reason, plain) in [
        (r"\![parallel]ab\s[1]", "misplaced", r"ab\s[1]"),
        (r"ab\![parallel]\s[1]", "misplaced", r"ab\s[1]"),
        (r"ab\![parallel,0]\s[1]", "stray_close", r"ab\s[1]"),
        (r"ab\![parallel,2]\s[1]", "argument", r"ab\s[1]"),
        (r"\p[2]\![parallel,0]\s[1]", "stray_close", r"\p[2]\s[1]"),
    ] {
        let (talk, events) = capture(|| compiled(script));
        assert_eq!(warnings(&events, "reason"), [mark(reason)], "{script}");
        assert_eq!(rows(&talk.sheet), rows(&compiled(plain).sheet), "{script}");
        assert!(talk.sections.is_empty(), "{script}");
    }
    let (talk, events) =
        capture(|| compiled(r"\![parallel,1]\s[1]\![parallel,1]\s[2]\![parallel,0]ab"));
    assert_eq!(warnings(&events, "reason"), [mark("nested_open")]);
    assert_eq!(talk.sections.len(), 1);
    assert_eq!(rows(&talk.sections[0]), ["0@0 s1", "0@0 s2"]);

    let (sheet, events) = capture(|| {
        parallel(r"\![parallel]\s[1]\![parallel,1]\_w[10]\![parallel,0]\![parallel]\s[2]")
    });
    assert_eq!(warnings(&events, "reason"), vec![mark("misplaced"); 3]);
    assert_eq!(rows(&sheet), ["0@0 s1", "0@0+10 Wait", "0@10 s2"]);
}

#[test]
fn right_marks_and_applied_tags_leave_no_warning() {
    for script in [
        r"\![parallel,1]\s[1]\_w[10]\![parallel,0]ab",
        r"ab\![parallel,1]\s[1]\e",
    ] {
        let (_, events) = capture(|| compiled(script));
        assert_eq!(warnings(&events, "tag"), [], "{script}");
    }
    let (_, events) = capture(|| parallel(r"\![parallel]\s[1]\_w[10]\e"));
    assert_eq!(warnings(&events, "tag"), []);
}

#[test]
fn carried_choices_wait_after_the_sections() {
    let carry = ChoiceCarry {
        timeout_directive: Some(TimeDelta::from_millis_saturating(700)),
        ..Default::default()
    };
    let talk = compile_carrying(
        &parse(r"\C\![parallel,1]\*\s[1]\_w[900]\![parallel,0]ab"),
        &SystemVarSnapshot::default(),
        Some(&carry),
    );
    assert_eq!(talk.sections.len(), 1);
    let last = talk.sheet.cues().last().expect("cue");
    assert_eq!(last.start_time.to_std().as_millis(), 100);
    assert_eq!(
        barrier_of(last),
        &BarrierKind::WaitForChoice {
            timeout: carry.timeout_directive
        }
    );
}

struct AllHandled;

impl StrictJudges for AllHandled {
    fn command_handled(&self, _: &str, _: Option<&str>) -> bool {
        true
    }
    fn font(&self, _: &[String]) -> Option<DetectionPoint> {
        None
    }
}

/// 区間の合図の数は、主の表の控えの番号に混ざらない。
#[test]
fn strict_positions_on_the_main_sheet_skip_the_section_cues() {
    let script = r"\![parallel,1]\s[1]\_w[10]\s[2]\![parallel,0]\i[9]ab";
    let (talk, trace) = compile_strict(
        &parse_noted(script),
        &SystemVarSnapshot::default(),
        &AllHandled,
        None,
    );
    let plain = compiled(script);
    assert_eq!(rows(&talk.sheet), rows(&plain.sheet));
    assert_eq!(rows(&talk.sections[0]), rows(&plain.sections[0]));
    assert_eq!(trace.cue_spans.len(), talk.sheet.cues().len());
    let positions: Vec<_> = trace.pending.iter().map(|(at, _, _)| *at).collect();
    assert_eq!(positions, [2], "全消し・区間を始める合図の次");
}

/// 主の表の合図の位置を、台本の綴りで書く（位置なしは `-`）。
fn main_spans(script: &str) -> Vec<&str> {
    let (talk, trace) = compile_strict(
        &parse_noted(script),
        &SystemVarSnapshot::default(),
        &AllHandled,
        None,
    );
    assert_eq!(trace.cue_spans.len(), talk.sheet.cues().len(), "{script}");
    trace
        .cue_spans
        .iter()
        .map(|span| span.clone().map_or("-", |span| &script[span]))
        .collect()
}

/// 区間の中の命令は、主の表の合図の位置を書き換えない。
#[test]
fn section_commands_leave_the_main_sheet_spans_alone() {
    assert_eq!(
        main_spans(r"ab\s[5]\![parallel,1]\s[1]\![parallel,0]cd"),
        ["-", "ab", r"\s[5]", r"\![parallel,0]", "cd"]
    );
    assert_eq!(
        main_spans(r"\![parallel,1]\s[1]\s[2]\s[3]\![parallel,0]ab"),
        ["-", r"\![parallel,0]", "ab"]
    );
    assert_eq!(
        main_spans(r"ab\s[5]\![parallel,1]\s[1]\e"),
        ["-", "ab", r"\s[5]", "-"]
    );
}
