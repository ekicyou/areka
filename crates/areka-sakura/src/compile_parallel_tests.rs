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
    for tag in [r"\x", r"\t", r"\_q", r"\__v"] {
        let (sheet, events) = capture(|| parallel(&format!(r"\![parallel]\s[1]{tag}\s[2]")));
        assert_eq!(rows(&sheet), ["0@0 s1", "0@0 s2"], "{tag}");
        assert_eq!(
            warnings(&events, "head"),
            [("raw_ignored", tag.to_string())],
            "{tag}"
        );
    }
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

/// どの `\!` も誰も拾わず、`\f` は知らないキーと答える判定（印と読み捨てる命令が渡れば控えに出る）。
struct NothingHandled;

impl StrictJudges for NothingHandled {
    fn command_handled(&self, _: &str, _: Option<&str>) -> bool {
        false
    }
    fn font(&self, _: &[String]) -> Option<DetectionPoint> {
        Some(DetectionPoint::FontUnknownKey)
    }
}

/// 表 1 つの控えの写し: 合図の位置の綴り（位置なしは `-`）と、（順番, 点, 綴り）の列。
type Notes<'a> = (Vec<&'a str>, Vec<(usize, DetectionPoint, &'a str)>);

fn notes(script: &str, trace: StrictTrace) -> Notes<'_> {
    (
        trace
            .cue_spans
            .into_iter()
            .map(|span| span.map_or("-", |span| &script[span]))
            .collect(),
        trace
            .pending
            .into_iter()
            .map(|(at, point, span)| (at, point, &script[span]))
            .collect(),
    )
}

/// 主の表の控えと、区間ごとの控え。どの表も、配られる合図の数だけ位置を持つ。
fn strict(script: &str) -> (Notes<'_>, Vec<Notes<'_>>) {
    let (talk, main, sections) = compile_strict(
        &parse_noted(script),
        &SystemVarSnapshot::default(),
        &NothingHandled,
        None,
    );
    let plain = compiled(script);
    assert_eq!(rows(&talk.sheet), rows(&plain.sheet), "{script}");
    assert_eq!(talk.sections.len(), sections.len(), "{script}");
    for (sheet, trace) in talk
        .sections
        .iter()
        .chain([&talk.sheet])
        .zip(sections.iter().chain([&main]))
    {
        let delivered = sheet
            .cues()
            .iter()
            .filter(|cue| matches!(cue.payload, CuePayload::Command(_)))
            .count();
        assert_eq!(trace.cue_spans.len(), delivered, "{script}");
    }
    (
        notes(script, main),
        sections
            .into_iter()
            .map(|trace| notes(script, trace))
            .collect(),
    )
}

#[test]
fn strict_notes_are_numbered_per_sheet() {
    use DetectionPoint::*;
    let (main, sections) = strict(
        r"\i[1]ab\![parallel,1]\i[2]\s[1]字\s[2]\![parallel,1]\![parallel,0]\i[3]cd\![parallel,1]\_w[1]\n\![parallel,0]\![parallel,0]",
    );
    assert_eq!(
        main,
        (
            vec!["-", "ab", r"\![parallel,1]", "cd", r"\![parallel,1]"],
            vec![
                (1, ReadUnknownTag, r"\i[1]"),
                (3, ReadUnknownTag, r"\i[3]"),
                (5, ParallelStrayClose, r"\![parallel,0]"),
            ]
        )
    );
    assert_eq!(
        sections,
        [
            (
                vec![r"\s[1]", r"\s[2]"],
                vec![
                    (0, ReadUnknownTag, r"\i[2]"),
                    (1, ParallelTagIgnored, "字"),
                    (2, ParallelNestedOpen, r"\![parallel,1]"),
                ]
            ),
            (vec![r"\_w[1]"], vec![(1, ParallelTagIgnored, r"\n")]),
        ]
    );
}

/// 区切りは区間の表でも数えない。
#[test]
fn strict_section_numbers_skip_the_release_barrier() {
    let command = r"\![move,--X=1,--time=100,--event=OnMoved]";
    let script = format!(r"\![parallel,1]{command}字\s[1]\![parallel,0]");
    let (_, sections) = strict(&script);
    assert_eq!(
        sections,
        [(
            vec![command, r"\s[1]"],
            vec![
                (0, DetectionPoint::CommandUnhandled, command),
                (1, DetectionPoint::ParallelTagIgnored, "字"),
            ]
        )]
    );
}

/// 始まらない区間の控えは、主の表の開く印の位置に、台本の順のまま入る。
#[test]
fn strict_notes_of_a_section_that_does_not_start_go_to_the_main_sheet() {
    use DetectionPoint::*;
    let (main, sections) = strict(r"ab\![parallel,1]字\n\![parallel,0]\i[1]cd");
    assert_eq!(
        main,
        (
            vec!["-", "ab", "cd"],
            vec![
                (2, ParallelTagIgnored, "字"),
                (2, ParallelTagIgnored, r"\n"),
                (2, ReadUnknownTag, r"\i[1]"),
            ]
        )
    );
    assert_eq!(sections, []);
    assert_eq!(
        strict(r"\![parallel,1]字"),
        ((vec![], vec![(0, ParallelTagIgnored, "字")]), vec![])
    );
}

/// 閉じる印の無い区間は、走査の終わりでも `\e` でも同じに控えを分ける。
#[test]
fn strict_notes_of_an_unclosed_section_stay_on_its_sheet() {
    for tail in ["", r"\e\n"] {
        let script = format!(r"\_a[x]ab\![parallel,1]\s[1]字{tail}");
        let (main, sections) = strict(&script);
        assert_eq!(
            main,
            (
                vec!["-", r"\_a[x]", "ab", r"\![parallel,1]", "-"],
                vec![(1, DetectionPoint::AnchorUnclosed, r"\_a[x]")]
            ),
            "{script}"
        );
        assert_eq!(
            sections,
            [(
                vec![r"\s[1]"],
                vec![(1, DetectionPoint::ParallelTagIgnored, "字")]
            )],
            "{script}"
        );
    }
}

/// 印の書き誤りは 1 件ずつ、正しい印は「知らない命令」にもならない。
#[test]
fn strict_mark_faults_leave_one_note_each() {
    use DetectionPoint::*;
    for (script, found) in [
        (r"\![parallel]", vec![ParallelMarkMisplaced]),
        (r"\![parallel,0]", vec![ParallelStrayClose]),
        (r"\![parallel,2]", vec![ParallelMarkUnreadable]),
        (r"\![parallel,1]\![parallel,1]", vec![ParallelNestedOpen]),
        (r"\![parallel,1]\s[1]\![parallel,0]", vec![]),
    ] {
        let ((_, main), _) = strict(script);
        let points: Vec<_> = main.into_iter().map(|(_, point, _)| point).collect();
        assert_eq!(points, found, "{script}");
    }
}

/// 読み捨てる命令は、読みの印や命令の腕の誤りを重ねず 1 件だけ控える。続いた字は 1 件。
#[test]
fn strict_discarded_tag_leaves_only_its_own_note() {
    use DetectionPoint::ParallelTagIgnored;
    let (main, _) = strict(
        r"\![parallel,1]あ\_u[0x3046]\n[abc]\![nosuch]\f[colour,red]\_a\_u[0]\![set,choicetimeout,abc]い",
    );
    assert_eq!(
        main.1,
        [
            (0, ParallelTagIgnored, r"あ\_u[0x3046]"),
            (0, ParallelTagIgnored, r"\n[abc]"),
            (0, ParallelTagIgnored, r"\![nosuch]"),
            (0, ParallelTagIgnored, r"\f[colour,red]"),
            (0, ParallelTagIgnored, r"\_a"),
            (0, ParallelTagIgnored, r"\_u[0]"),
            (0, ParallelTagIgnored, r"\![set,choicetimeout,abc]"),
            (0, ParallelTagIgnored, "い"),
        ]
    );
}

/// パラレルの 1 本の表は、頭の印を数えず、最初の合図が順番 0。
#[test]
fn strict_parallel_script_numbers_from_its_first_cue() {
    use DetectionPoint::*;
    let script = r"\![parallel]\![parallel,1]\s[1]字\_w[1]\i[1]\e\n";
    let (sheet, trace) = compile_parallel_strict(&parse_noted(script), &NothingHandled);
    assert_eq!(rows(&sheet), rows(&parallel(script)));
    assert_eq!(
        notes(script, trace),
        (
            vec![r"\s[1]", r"\_w[1]"],
            vec![
                (0, ParallelMarkMisplaced, r"\![parallel,1]"),
                (1, ParallelTagIgnored, "字"),
                (2, ReadUnknownTag, r"\i[1]"),
            ]
        )
    );
}
