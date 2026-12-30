//! キーフレームのブレスの転記（`ShellText::keyframes`）の単体テスト。

use crate::shell::{KeyframeText, ShellText, parse_all};

/// ブレスごとの、見出しの行と本体の行の（番号・原文）。
type Rows = Vec<(usize, String)>;

fn braces(input: &str) -> Vec<Rows> {
    parse_all(input)
        .keyframes
        .braces
        .iter()
        .map(|brace| {
            std::iter::once(&brace.head)
                .chain(&brace.rows)
                .map(|row| (row.line, row.text.to_string()))
                .collect()
        })
        .collect()
}

fn rows(rows: &[(usize, &str)]) -> Rows {
    rows.iter()
        .map(|&(line, text)| (line, text.to_string()))
        .collect()
}

#[test]
fn every_keyframe_heading_is_transcribed_in_written_order() {
    let input = "\
keyframe.hop1
{
target,offset-y
// コメント

  frame,0%,a, b.png\t
}
Keyframe.x
{
time,1s
}
surface0
{
element0,overlay,surface0.png,0,0
}
keyframe
{
time,2s
}
keyframe,hop1
{
}
KEYFRAME , hop2
{
}
sakura.tooltips
{
Head,説明
}
";
    assert_eq!(
        braces(input),
        [
            rows(&[
                (1, "keyframe.hop1"),
                (3, "target,offset-y"),
                (6, "frame,0%,a, b.png"),
            ]),
            rows(&[(8, "Keyframe.x"), (10, "time,1s")]),
            rows(&[(16, "keyframe"), (18, "time,2s")]),
            rows(&[(20, "keyframe,hop1")]),
            rows(&[(23, "KEYFRAME , hop2")]),
        ]
    );
    assert_eq!(parse_all(input).tooltip_braces[0].lines, ["Head,説明"]);
}

#[test]
fn rows_carry_the_shortened_heading_and_keep_the_full_text() {
    let long = format!("keyframe.{}", "あ".repeat(80));
    let text = parse_all(&format!("{long}\n{{\ntime,1s\n}}\n"));
    let brace = &text.keyframes.braces[0];
    let short = format!("keyframe.{}…", "あ".repeat(55));
    assert_eq!(&*brace.head.heading, short);
    assert_eq!(&*brace.rows[0].heading, short);
    assert_eq!(&*brace.head.text, long);
}

#[test]
fn a_brace_closed_by_the_next_heading_is_transcribed_and_an_unclosed_one_is_not() {
    assert_eq!(
        braces("keyframe.a\n{\ntime,1s\nkeyframe.b\n{\ntime,2s\n}\nkeyframe.c\n{\ntime,3s\n"),
        [
            rows(&[(1, "keyframe.a"), (3, "time,1s")]),
            rows(&[(4, "keyframe.b"), (6, "time,2s")]),
        ]
    );
}

#[test]
fn similar_headings_are_not_transcribed() {
    for heading in ["keyframes", "keyframe-hop1", "surface0,keyframe.hop1"] {
        assert!(braces(&format!("{heading}\n{{\ntime,1s\n}}\n")).is_empty());
    }
}

#[test]
fn keyframe_braces_leave_every_other_result_unchanged() {
    const OTHERS: [&str; 4] = [
        "surface0\n{\nelement0,overlay,surface0.png,0,0\nelement1,blend-x,a.png,0,0\n\
         collision0,10,20,30,40,Head\nanimation0.interval,always\n\
         animation0.pattern0,overlay,100,50,0,0\n}\n",
        "surface.append0\n{\nelement2,overlay,b.png,1,2\n}\n",
        "sakura.cursor\n{\nmouseup0,Head,system:hand\n}\n",
        "sakura.tooltips\n{\nHead,説明\n}\n",
    ];
    let plain = parse_all(&OTHERS.concat());
    assert_eq!(plain.keyframes, KeyframeText::default());
    for heading in ["keyframe.hop1", "Keyframe.x", "keyframe", "keyframe,hop1"] {
        let brace = format!("{heading}\n{{\ntarget,alpha\nelement0,overlay,c.png,0,0\n}}\n");
        let mixed = parse_all(&(brace.clone() + &OTHERS.join(&brace)));
        assert_eq!(mixed.keyframes.braces.len(), OTHERS.len(), "{heading}");
        assert_eq!(
            ShellText {
                keyframes: KeyframeText::default(),
                ..mixed
            },
            plain,
            "{heading}"
        );
    }
}
