//! tooltipブレスの転記（`ShellText::tooltip_braces`）の単体テスト。

use super::{TooltipBrace, parse_all};

const BEFORE: &str = "\
charset,UTF-8
descript
{
version,1
}
surface0
{
element0,overlay,surface0.png,0,0
collision0,10,20,30,40,Head
animation0.interval,always
animation0.pattern0,overlay,100,50,0,0
}
";

const AFTER: &str = "\
sakura.cursor
{
mouseup0,Head,system:hand
}
surface1
{
element0,overlay,surface1.png,0,0
}
balloon.b
{
size,20,10
}
";

const TOOLTIPS: &str = "sakura.tooltips\n{\nHead,痛い , です\nHead[a,b],文\n}\n";

fn brace(heading: &str, lines: &[&str]) -> TooltipBrace {
    TooltipBrace {
        heading: heading.to_string(),
        lines: lines.iter().map(|line| line.to_string()).collect(),
    }
}

/// `tooltips` を挟んだ文と抜いた文の、サーフェス・箱・カーソルの定義が等しいことを見て、転記を返す。
fn same_definitions(before: &str, tooltips: &str, after: &str) -> Vec<TooltipBrace> {
    let with = parse_all(&format!("{before}{tooltips}{after}"));
    let without = parse_all(&format!("{before}{after}"));
    assert_eq!(without.shell.surfaces.len(), 2);
    assert_eq!(without.boxes.len(), 3);
    assert_eq!(without.cursor_braces.len(), 1);
    assert_eq!(with.shell, without.shell);
    assert_eq!(with.boxes, without.boxes);
    assert_eq!(with.cursor_braces, without.cursor_braces);
    with.tooltip_braces
}

#[test]
fn lines_arrive_as_written() {
    let text = "\
sakura.tooltips
{
  Head,痛い , です\u{20}
Head[a,b],文
// 注
Head, 文
,

}
kero.tooltips
{
カンマなし
}
char2.tooltips
{
}
sakura.cursor
{
mouseup0,Head,a.cur
}
";
    assert_eq!(
        parse_all(text).tooltip_braces,
        [
            brace(
                "sakura.tooltips",
                &["Head,痛い , です", "Head[a,b],文", "Head, 文", ","]
            ),
            brace("kero.tooltips", &["カンマなし"]),
            brace("char2.tooltips", &[]),
        ]
    );
}

#[test]
fn a_remark_between_heading_and_brace_changes_no_definition() {
    let tooltips = TOOLTIPS.replace("tooltips\n", "tooltips\n当たり判定の説明\n");
    assert_eq!(
        same_definitions(BEFORE, &tooltips, AFTER),
        [brace(
            "sakura.tooltips",
            &["Head,痛い , です", "Head[a,b],文"]
        )]
    );
}

#[test]
fn a_brace_right_after_a_bare_surface_line_changes_no_definition() {
    assert_eq!(
        same_definitions(&format!("{BEFORE}surface5\n"), TOOLTIPS, AFTER),
        [brace(
            "sakura.tooltips",
            &["Head,痛い , です", "Head[a,b],文"]
        )]
    );
}

#[test]
fn a_missing_close_cuts_the_original_lines_at_the_next_heading() {
    let unclosed = TOOLTIPS.replace("}\n", "");
    let expected = [brace(
        "sakura.tooltips",
        &["Head,痛い , です", "Head[a,b],文"],
    )];
    assert_eq!(same_definitions(BEFORE, &unclosed, AFTER), expected);

    let next = TOOLTIPS.replace("sakura", "kero");
    assert_eq!(
        same_definitions(BEFORE, &format!("{unclosed}{next}"), AFTER),
        [
            expected[0].clone(),
            brace(
                "kero.tooltips",
                &expected[0]
                    .lines
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            )
        ]
    );
}

#[test]
fn a_well_formed_text_ending_with_the_brace_has_the_same_issues() {
    let text = format!("{BEFORE}sakura.surface.alias\n{{\n6,0,1\n}}\n{AFTER}");
    let without = parse_all(&text);
    let mut with = parse_all(&format!("{text}{TOOLTIPS}"));
    assert!(!without.issues.is_empty());
    assert_eq!(with.tooltip_braces.len(), 1);
    with.tooltip_braces.clear();
    assert_eq!(with, without);
}

#[test]
fn a_keyframe_brace_named_like_tooltips_is_not_picked() {
    for heading in ["keyframe.押す.tooltips", "Keyframe.押す.tooltips"] {
        let keyframe = format!("{heading}\n{{\ntarget,alpha\n}}\n");
        assert_eq!(
            same_definitions(BEFORE, &format!("{keyframe}{TOOLTIPS}"), AFTER),
            [brace(
                "sakura.tooltips",
                &["Head,痛い , です", "Head[a,b],文"]
            )],
            "{heading}"
        );
    }
}
