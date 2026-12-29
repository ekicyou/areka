//! パラレルの印を持つ台本の診断の決定論テスト。読み捨てる命令の 1 件・正しい印の沈黙・区間の前後のスコープと、
//! 組み立て（`compile`・`compile_parallel`）が読み捨てた物との一致を固定する。

use areka_parsers::sakura::parse;
use areka_sakura::strict::{
    MSG_ANCHOR_UNCLOSED, MSG_DEFAULTED, MSG_MISSING_BALLOON, MSG_MISSING_SURFACE,
    MSG_PARALLEL_MARK_MISPLACED, MSG_PARALLEL_MARK_UNREADABLE, MSG_PARALLEL_NESTED_OPEN,
    MSG_PARALLEL_STRAY_CLOSE, MSG_PARALLEL_TAG_IGNORED, MSG_UNKNOWN_COMMAND, MSG_UNKNOWN_TAG,
};
use areka_sakura::{SystemVarSnapshot, compile, compile_parallel};
use areka_talk::is_parallel_script;

use super::tests::{check_with, ghost};
use super::*;

/// 種類・綴り・文面の並び。位置は、綴りがその位置に在ることだけを確かめる。
fn rows(script: &str) -> Vec<(Kind, String, &'static str)> {
    let chars: Vec<char> = script.chars().collect();
    check_with(script, Some(&ghost()))
        .into_iter()
        .map(|d| {
            let at: String = chars[d.start..d.end].iter().collect();
            assert_eq!(at, d.text, "{script}");
            (d.kind, d.text, d.message)
        })
        .collect()
}

#[track_caller]
fn finds(script: &str, want: &[(Kind, &str, &'static str)]) {
    let want: Vec<_> = want
        .iter()
        .map(|(kind, text, message)| (*kind, text.to_string(), *message))
        .collect();
    assert_eq!(rows(script), want, "{script}");
}

#[track_caller]
fn silent(script: &str) {
    finds(script, &[]);
}

// ---- 種類の表（`doc/ssp-mcp/areka-tools.md` ⑶）の 18〜22 行目 ----

#[test]
fn row18_tag_without_effect_in_a_flow() {
    for tag in [
        "あ",
        r"\n[half]",
        r"\-",
        r"\![actor,enter,さくら,0]",
        r"\![actor,leave,さくら]",
        r"\![actor,leave]",
        r#"\![actor,enter,"さくら,姉",0]"#,
    ] {
        finds(
            &format!(r"\![parallel,1]{tag}\![parallel,0]"),
            &[(Kind::Ignored, tag, MSG_PARALLEL_TAG_IGNORED)],
        );
    }
    silent(r"\![parallel,1]\s[0]\![parallel,0]");
}

#[test]
fn row19_mark_at_a_position_without_effect() {
    let misplaced = |mark| (Kind::Ignored, mark, MSG_PARALLEL_MARK_MISPLACED);
    finds(r"あ\![parallel]", &[misplaced(r"\![parallel]")]);
    finds(
        r"\![parallel]\![parallel,1]\s[0]\![parallel,0]\![parallel]",
        &[
            misplaced(r"\![parallel,1]"),
            misplaced(r"\![parallel,0]"),
            misplaced(r"\![parallel]"),
        ],
    );
}

#[test]
fn row20_open_mark_inside_a_section() {
    finds(
        r"\![parallel,1]\![parallel,1]\![parallel,0]",
        &[(
            Kind::UnpairedTag,
            r"\![parallel,1]",
            MSG_PARALLEL_NESTED_OPEN,
        )],
    );
}

#[test]
fn row21_close_mark_outside_a_section() {
    finds(
        r"\![parallel,0]",
        &[(
            Kind::UnpairedTag,
            r"\![parallel,0]",
            MSG_PARALLEL_STRAY_CLOSE,
        )],
    );
}

#[test]
fn row22_mark_with_an_unreadable_argument() {
    for mark in [r"\![parallel,2]", r"\![parallel,1,1]"] {
        finds(
            mark,
            &[(Kind::UnreadableArgument, mark, MSG_PARALLEL_MARK_UNREADABLE)],
        );
    }
}

// ---- 印と流れの命令 ----

#[test]
fn correct_marks_are_not_reported() {
    silent(r"\![parallel]\s[0]\_w[100]\p[1]\s[10]\e");
    silent(r"あ\![parallel,1]\s[3]\![parallel,0]い\![parallel,1]\s[0]\![parallel,0]\e");
    silent(r"あ\![parallel,1]\s[3]");
}

/// 流れで当てる命令は、主のトークの命令と同じに診る。
#[test]
fn applied_commands_keep_the_usual_diagnosis() {
    let want = [
        (Kind::MissingSurface, r"\s[99999]", MSG_MISSING_SURFACE),
        (Kind::UnreadableArgument, r"\_w[abc]", MSG_DEFAULTED),
        (Kind::UnknownTag, r"\x", MSG_UNKNOWN_TAG),
    ];
    finds(r"\![parallel]\s[99999]\_w[abc]\x", &want);
    finds(r"\![parallel,1]\s[99999]\_w[abc]\x\![parallel,0]", &want);
}

/// 単独なら別の診断が出る命令も、流れの中では読み捨ての 1 件だけになる。
#[test]
fn a_dropped_command_gets_one_point_only() {
    for tag in [
        r"\b[99]",
        r"\f[sub,1]",
        r"\f[colour,red]",
        r"\![nosuch]",
        r"\![set,choicetimeout,abc]",
        r"\n[abc]",
        r"\q[題]",
        r"\_u[0]",
        r"\_a[x]",
        r"\_a",
    ] {
        let alone = rows(tag);
        assert_eq!(alone.len(), 1, "{tag}");
        assert_ne!(alone[0].2, MSG_PARALLEL_TAG_IGNORED, "{tag}");
        let want = [(Kind::Ignored, tag, MSG_PARALLEL_TAG_IGNORED)];
        finds(&format!(r"\![parallel]{tag}"), &want);
        finds(&format!(r"\![parallel,1]{tag}\![parallel,0]"), &want);
    }
}

/// 区間の中の `\_a`・`\-` は、主のトークのアンカーの対応に数えない。
#[test]
fn dropped_anchors_do_not_pair_with_the_main_talk() {
    finds(
        r"\_a[x]あ\![parallel,1]\_a\![parallel,0]い\_a",
        &[(Kind::Ignored, r"\_a", MSG_PARALLEL_TAG_IGNORED)],
    );
    finds(
        r"\_a[x]あ\![parallel,1]\-\![parallel,0]い\_a",
        &[(Kind::Ignored, r"\-", MSG_PARALLEL_TAG_IGNORED)],
    );
    finds(
        r"\_a[x]あ\![parallel,1]\e\![parallel,0]\_a",
        &[(Kind::UnpairedTag, r"\_a[x]", MSG_ANCHOR_UNCLOSED)],
    );
}

/// 読み捨てた切り替えは切り替わらないので、後ろの絵とバルーンを診続ける。
#[test]
fn a_dropped_switch_does_not_stop_the_checks_after_it() {
    let switch = r"\![change,ghost,x]";
    finds(
        &format!(r"\![parallel,1]{switch}\s[99999]\![parallel,0]\s[99999]\b[99]"),
        &[
            (Kind::Ignored, switch, MSG_PARALLEL_TAG_IGNORED),
            (Kind::MissingSurface, r"\s[99999]", MSG_MISSING_SURFACE),
            (Kind::MissingSurface, r"\s[99999]", MSG_MISSING_SURFACE),
            (Kind::MissingBalloon, r"\b[99]", MSG_MISSING_BALLOON),
        ],
    );
}

// ---- スコープ（0 の絵は 0・3・10、1 の絵は 10・11、2 は絵を持たず診ない） ----

#[test]
fn a_section_starts_in_the_scope_of_the_main_talk() {
    silent(r"\1\![parallel,1]\s[11]\![parallel,0]");
    finds(
        r"\1\![parallel,1]\s[3]\![parallel,0]",
        &[(Kind::MissingSurface, r"\s[3]", MSG_MISSING_SURFACE)],
    );
}

#[test]
fn the_main_talk_returns_to_its_own_scope_after_a_section() {
    finds(
        r"\![parallel,1]\p[2]\s[99999]\![parallel,0]\s[11]",
        &[(Kind::MissingSurface, r"\s[11]", MSG_MISSING_SURFACE)],
    );
    silent(r"\1\![parallel,1]\0\s[3]\![parallel,0]\s[11]");
    // 前の区間のスコープは次の区間へ移らない。
    silent(r"\1\![parallel,1]\0\s[3]\![parallel,0]\![parallel,1]\s[11]\![parallel,0]\s[11]");
}

/// 読み捨てる開く印はスコープを控え直さない。
#[test]
fn a_nested_open_mark_does_not_move_the_scope_to_return_to() {
    finds(
        r"\1\![parallel,1]\0\![parallel,1]\s[3]\![parallel,0]\s[11]",
        &[(
            Kind::UnpairedTag,
            r"\![parallel,1]",
            MSG_PARALLEL_NESTED_OPEN,
        )],
    );
}

// ---- `\e` の後ろ・印の無い部分 ----

#[test]
fn commands_after_the_end_are_judged_by_the_same_reading() {
    finds(
        r"\e\![parallel,1]あ\![parallel,0]\![nosuch]\![parallel,0]",
        &[
            (Kind::Ignored, "あ", MSG_PARALLEL_TAG_IGNORED),
            (Kind::UnknownCommand, r"\![nosuch]", MSG_UNKNOWN_COMMAND),
            (
                Kind::UnpairedTag,
                r"\![parallel,0]",
                MSG_PARALLEL_STRAY_CLOSE,
            ),
        ],
    );
    // 区間の中の `\e` は区間を閉じない。
    finds(
        r"\![parallel,1]\eあ\![parallel,0]い",
        &[(Kind::Ignored, "あ", MSG_PARALLEL_TAG_IGNORED)],
    );
}

/// 誤りの無い区間を挟んでも、印の外の診断は区間の無い台本と同じ。
#[test]
fn a_clean_section_leaves_the_diagnosis_of_the_main_talk_unchanged() {
    let before = r"\1\s[3]あ\x\![nosuch]\_a[x]い\_a[y]";
    let after = r"\s[3]\b[99]\f[sub,1]\_w[abc]\n[abc]\_u[0]\![change,shell,x]\s[3]";
    let plain = rows(&format!("{before}{after}"));
    assert_eq!(plain.len(), 11, "{plain:?}");
    let section = r"\![parallel,1]\0\s[3]\![parallel,0]";
    assert_eq!(rows(&format!("{before}{section}{after}")), plain);
}

// ---- 組み立てとの一致 ----

/// 組み立てが読み捨てた物の（文面, タグの名前）。印の書き誤りの名前は空。
fn dropped_by_compile(script: &str) -> Vec<(&'static str, String)> {
    let instructions = parse(script);
    let ((), events) = log_capture_kit::capture(|| {
        if is_parallel_script(script) {
            compile_parallel(&instructions);
        } else {
            compile(&instructions, &SystemVarSnapshot::default());
        }
    });
    events
        .iter()
        .filter_map(|ev| match ev.field_str("event")? {
            "parallel_tag_discarded" => Some((
                MSG_PARALLEL_TAG_IGNORED,
                ev.field("tag").expect("タグの名前").to_string(),
            )),
            "parallel_mark_discarded" => {
                let message = match ev.field_str("reason").expect("書き誤りの種類") {
                    "misplaced" => MSG_PARALLEL_MARK_MISPLACED,
                    "nested_open" => MSG_PARALLEL_NESTED_OPEN,
                    "stray_close" => MSG_PARALLEL_STRAY_CLOSE,
                    "argument" => MSG_PARALLEL_MARK_UNREADABLE,
                    other => panic!("知らない種類: {other}"),
                };
                Some((message, String::new()))
            }
            _ => None,
        })
        .collect()
}

/// 組み立てが読み捨てる物と、`check_script` が返す読み捨ての点が、種類・順・タグとも同じ。
/// 組み立ては `\e` で止まるので、`\e` の後ろの点は件数を別に確かめる。
#[test]
fn reported_points_are_what_the_compile_step_drops() {
    // （台本, 組み立てが読み捨てる数, `\e` の後ろの点の数）。
    let cases = [
        (r"あ\s[0]\n\q[題,ID]\-", 0, 0),
        (
            r"\![parallel]\s[0]あ\n[half]い\q[題,ID]\![raise,OnX]\_w[10]",
            5,
            0,
        ),
        (
            r"\![parallel]\![parallel]\![parallel,1]\s[0]\![parallel,0]\![parallel,9]",
            4,
            0,
        ),
        (r"あ\![parallel,1]い\s[3]\f[bold,1]\![parallel,0]う\n", 2, 0),
        (
            r"\![parallel,1]\![parallel,1]あ\![parallel,0]い\![parallel,0]",
            3,
            0,
        ),
        (r"\s[0]\![parallel,1]あ\n\b[0]\s[3]い", 4, 0),
        (r"あ\![parallel,0]い", 1, 0),
        (r"あ\![parallel]い", 1, 0),
        (r"\0\![parallel]\n", 1, 0),
        (r"\![paralel,1]あ\n\![paralel,0]", 0, 0),
        (r"\![Parallel]あ", 0, 0),
        (r"\![parallel,]\![parallel,1,1]\![parallel,true]", 3, 0),
        (
            r"\![parallel,1]\n\-\*\C\c\_l[0,0]\_a[x]字\_a\![parallel,0]",
            9,
            0,
        ),
        (
            r"\![parallel,1]あ\_u[0x3042]い%username\_u[0]\![parallel,0]",
            3,
            0,
        ),
        (r"\![parallel,1]\n\eあ\![parallel,1]\![parallel,0]い", 1, 2),
        (r"あ\e\![parallel,1]\n\![parallel,0]\![parallel,0]", 0, 2),
        (r"\![parallel]\n\eあ\![parallel]", 1, 2),
        (r"\![parallel]\![actor,enter,さくら,0]\![actor,leave]", 2, 0),
    ];
    for (script, dropped, after_end) in cases {
        let want = dropped_by_compile(script);
        assert_eq!(want.len(), dropped, "{script}: {want:?}");
        let got: Vec<_> = rows(script)
            .into_iter()
            .filter(|(_, _, message)| message.contains("parallel"))
            .collect();
        assert_eq!(got.len(), dropped + after_end, "{script}: {got:?}");
        for ((message, tag), (_, text, got_message)) in want.iter().zip(&got) {
            assert_eq!(got_message, message, "{script}");
            // 字は `text` と記録され、`\!` の名前は第 1 引数までで閉じている。
            assert!(
                tag == "text" || text.starts_with(tag.trim_end_matches(']')),
                "{script}: {tag} / {text}"
            );
        }
    }
}

// ---- 作者向けの説明 ----

/// 作者向けの説明の例の表（1 列目が「台本」・2 列目が「読み捨てる所」）の台本では、書いてある所だけが
/// 診断になる。サーフェスの番号は例なので、シェルに在るかは診ない。
#[test]
fn guide_examples_drop_only_what_the_guide_says() {
    const GUIDE: &str = include_str!("../../../../doc/parallel-script.md");
    let quoted = |cell: &str| -> Vec<String> {
        let spans = cell.split('`').skip(1).step_by(2);
        spans.map(str::to_string).collect()
    };
    let mut in_table = false;
    let mut tables = 0;
    for line in GUIDE.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        match cells[..] {
            ["", "台本", "読み捨てる所", ..] => {
                in_table = true;
                tables += 1;
            }
            ["", script, dropped, ..] if in_table && !script.starts_with("---") => {
                let [script] = quoted(script).try_into().expect("例の台本は 1 つ");
                let want = quoted(dropped);
                assert_eq!(want.is_empty(), dropped == "なし", "{line}");
                let got = check_with(&script, None);
                let texts: Vec<_> = got.iter().map(|d| d.text.clone()).collect();
                assert_eq!(texts, want, "{script}");
                assert!(
                    got.iter().all(|d| d.message.contains("parallel")),
                    "{got:?}"
                );
            }
            [_, _, ..] => {}
            _ => in_table = false,
        }
    }
    assert_eq!(tables, 5, "見出しの綴りが違う表は確かめられない");
}
