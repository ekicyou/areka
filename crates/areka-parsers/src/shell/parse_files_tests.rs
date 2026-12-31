//! `parse_files`（複数の文面を 1 つのシェルに読む）の単体テスト。

use std::collections::BTreeSet;
use std::sync::Arc;

use super::{
    AppendTarget, BoxDefinition, DefRef, FileIssue, KeyframeRow, KeyframeText, PointHost,
    ShellIssue, ShellText, SortOrder, parse_all, parse_files,
};

/// どの列にも 1 つ以上積む文面。番号の読めない見出しと旧書式の行で崩れも積む。
const FIRST: &str = "\
descript
{
version,1
animation-sort,ascend
collision-sort,descend
}
balloon.箱
{
size,20,10
}
surface0,confiserie:5
{
element0,overlay,a.png,0,0,--name,身
element1,balloon,箱,1,2,--name,札
element2,unknown,b.png,0,0
collision0,1,2,3,4,Head
animation0.interval,always
animation0.pattern0,overlay,100,50,0,0
animation0.name,瞬き
keyframe,hop
Keyframe,hop
point.osuwaripos.x,7
name,素
}
surface.append0,confiserie:6
{
element3,overlay,c.png,0,0,--name,足
}
sakura.surface.alias
{
笑顔,[0]
借り物,[confiserie:1]
借り/*,[confiserie:*]
}
surface.alias
{
5,[confiserie:1]
}
sakura.cursor
{
mouseup0,Head,system:hand
}
sakura.tooltips
{
Head,頭
}
keyframe.hop
{
target,offset-y
}
surfaceabc
{
}
";

/// 1 つ目と同じ番号・同じ別名の名前を含む文面。
const SECOND: &str = "\
descript
{
version,1
animation-sort,descend
}
balloon.箱
{
size,30,10
}
surface0
{
element0,overlay,d.png,0,0
collision0,5,6,7,8,Bust
}
surface1,confiserie:7
{
element0,overlay,e.png,0,0,--name,身
element1,balloon,箱,3,4,--name,札
element2,unknown,f.png,0,0
name,脇
}
surface.append0,confiserie:8
{
element3,overlay,g.png,0,0,--name,足
animation1.interval,always
animation1.pattern0,overlay,101,50,0,0
animation1.name,揺れ
keyframe,step
Keyframe,step
point.osuwaripos.y,9
}
sakura.surface.alias
{
笑顔,[1]
借り物,[confiserie:2]
貸し/*,[confiserie:*]
}
surface.alias
{
6,[confiserie:1]
}
kero.cursor
{
mouseup0,Bust,system:hand
}
kero.tooltips
{
Bust,胸
}
keyframe.step
{
target,offset-x
}
surfacexyz
{
}
";

/// 後の文面の頭に空行を足して、続けて書いた 1 つの文面と行の番号をそろえた物との組。
fn joined_and_split() -> (ShellText, ShellText<FileIssue>) {
    let padded = format!("{}{SECOND}", "\n".repeat(FIRST.lines().count()));
    (
        parse_all(&format!("{FIRST}{SECOND}")),
        parse_files([FIRST, padded.as_str()]),
    )
}

/// キーフレームに関わる行の全部（列ごと）。
fn keyframe_rows(text: &mut KeyframeText) -> [Vec<&mut Arc<KeyframeRow>>; 7] {
    let mut rows: [Vec<_>; 7] = Default::default();
    let [heads, bodies, elements, own, animations, balloons, miscased] = &mut rows;
    for brace in &mut text.braces {
        heads.push(&mut brace.head);
        bodies.extend(&mut brace.rows);
    }
    for block in text.surfaces.values_mut().chain(text.appends.values_mut()) {
        elements.extend(block.elements.iter_mut().map(|element| &mut element.row));
        own.extend(block.own.iter_mut().map(|(_, row)| row));
        animations.extend(block.animations.iter_mut().map(|line| &mut line.row));
    }
    balloons.extend(&mut text.balloon_rows);
    miscased.extend(&mut text.miscased_rows);
    rows
}

fn at(file: usize, issue: ShellIssue) -> FileIssue {
    FileIssue { file, issue }
}

fn unreadable(heading: &str, text: &str) -> ShellIssue {
    ShellIssue::UnreadableNumber {
        heading: heading.into(),
        text: text.into(),
    }
}

fn files(text: &ShellText<FileIssue>) -> Vec<usize> {
    text.issues.iter().map(|issue| issue.file).collect()
}

#[test]
fn one_text_reads_the_same_as_parse_all() {
    let input = format!("{FIRST}}}\nsurface9\n{{\n");
    let one = parse_files([input.as_str()]);
    let all = parse_all(&input);
    assert_eq!(one.shell, all.shell);
    assert_eq!(all.shell.surfaces.len(), 1);
    assert_eq!(
        one.issues,
        [
            at(0, unreadable("surfaceabc", "abc")),
            at(
                0,
                ShellIssue::StrayBrace {
                    line: FIRST.lines().count() + 1
                }
            ),
            at(
                0,
                ShellIssue::UnclosedAtEnd {
                    heading: "surface9".into(),
                    line: FIRST.lines().count() + 2
                }
            ),
        ]
    );
    let unnumbered: Vec<ShellIssue> = one.issues.into_iter().map(|issue| issue.issue).collect();
    assert_eq!(unnumbered, all.issues);
}

#[test]
fn no_text_reads_as_an_empty_shell() {
    let none = parse_files([]);
    assert_eq!(none.shell, parse_all("").shell);
    assert_eq!(none.issues, []);
}

#[test]
fn surfaces_appends_aliases_boxes_and_points_continue_in_reading_order() {
    let (joined, split) = joined_and_split();
    assert_eq!(split.shell, joined.shell);
    assert_eq!(split.boxes, joined.boxes);
    assert_eq!(split.undrawn, joined.undrawn);
    assert_eq!(split.image_elements, joined.image_elements);
    assert_eq!(split.cursor_braces, joined.cursor_braces);

    let shell = &split.shell;
    assert_eq!((shell.surfaces.len(), shell.appends.len()), (3, 2));
    assert_eq!(shell.animation_sort, Some(SortOrder::Descend));
    assert_eq!(shell.collision_sort, Some(SortOrder::Descend));
    let aliases: Vec<&str> = shell.aliases.iter().map(|a| a.key.as_str()).collect();
    assert_eq!(aliases, ["素", "笑顔", "借り物", "脇", "笑顔", "借り物"]);
    let hosts: Vec<PointHost> = (shell.definitions.iter())
        .filter_map(|def| match def {
            DefRef::OsuwariPoint { host, .. } => Some(*host),
            _ => None,
        })
        .collect();
    assert_eq!(hosts, [PointHost::Surface(0), PointHost::Append(1)]);
    assert_eq!(split.boxes.len(), 7);
    assert_eq!(split.undrawn.len(), 2);
    assert_eq!(split.cursor_braces.len(), 2);
    assert_eq!(
        split.issues,
        [
            at(0, unreadable("surfaceabc", "abc")),
            at(1, unreadable("surfacexyz", "xyz")),
            overridden(0),
        ]
    );
}

#[test]
fn tooltips_keyframes_and_lent_forms_continue_with_the_indices_of_the_shell() {
    let (joined, mut split) = joined_and_split();
    assert_eq!(split.tooltip_braces, joined.tooltip_braces);

    // 行と見出しは、文面の番号のほかは続けて書いた文面と同じ。
    for (at, column) in keyframe_rows(&mut split.keyframes).into_iter().enumerate() {
        let mut files = BTreeSet::new();
        for row in column {
            let file = usize::from(row.line > FIRST.lines().count());
            assert_eq!(row.file, file, "{row:?}");
            files.insert(row.file);
            Arc::make_mut(row).file = 0;
        }
        assert_eq!(files, BTreeSet::from([0, 1]), "列 {at}");
    }
    let overrides = split.lent.overrides.iter_mut();
    let files: Vec<usize> = overrides.map(|o| std::mem::take(&mut o.file)).collect();
    assert_eq!(files, [0, 0, 1, 1]);
    assert_eq!(split.keyframes, joined.keyframes);
    assert_eq!(split.lent, joined.lent);

    assert_eq!(split.tooltip_braces.len(), 2);
    assert_eq!(split.keyframes.braces.len(), 2);
    let keys = |blocks: &std::collections::BTreeMap<usize, _>| {
        blocks.keys().copied().collect::<Vec<usize>>()
    };
    assert_eq!(keys(&split.keyframes.surfaces), [0, 2]);
    assert_eq!(keys(&split.keyframes.appends), [0, 1]);
    let lent = &split.lent;
    let aliases: Vec<usize> = lent.aliases.iter().map(|a| a.alias).collect();
    assert_eq!(aliases, [2, 5]);
    let bulks: Vec<usize> = lent.bulks.iter().map(|b| b.alias).collect();
    assert_eq!(bulks, [3, 6]);
    let braces: Vec<DefRef> = lent.overrides.iter().map(|o| o.brace).collect();
    assert_eq!(
        braces,
        [
            DefRef::Surface(0),
            DefRef::Append(0),
            DefRef::Surface(2),
            DefRef::Append(1),
        ]
    );
    assert_eq!(lent.refused.len(), 2);
}

#[test]
fn unclosed_brace_stays_in_its_text_and_lines_count_from_each_head() {
    let first = "\
surface0
{
element0,overlay,a.png,0,0
}
surface1
{
element0,overlay,b.png,0,0
";
    let second = "\
surface2
{
element0,overlay,c.png,0,0,--name,身
}
}
surface3
{
element0,overlay,d.png,0,0
surface4
{
element0,overlay,e.png,0,0
}
";
    let text = parse_files([first, second]);
    let targets: Vec<_> = (text.shell.surfaces.iter())
        .map(|surface| surface.targets.clone())
        .collect();
    assert_eq!(
        targets,
        [0, 2, 3, 4].map(|id| vec![AppendTarget::Single(id)])
    );
    assert_eq!(
        text.issues,
        [
            at(
                0,
                ShellIssue::UnclosedAtEnd {
                    heading: "surface1".into(),
                    line: 5
                }
            ),
            at(1, ShellIssue::StrayBrace { line: 5 }),
            at(
                1,
                ShellIssue::ClosedByNextBrace {
                    heading: "surface3".into(),
                    line: 6
                }
            ),
        ]
    );
    let row = &text.keyframes.surfaces[&1].elements[0].row;
    assert_eq!((row.file, row.line), (1, 3));
}

#[test]
fn width_of_ranges_is_capped_over_all_texts() {
    let first = "surface0-5000\n{\n}\n";
    let second = "surface.append5001-9000\n{\n}\nsurface9001\n{\n}\n";
    assert_eq!(parse_all(second).issues, []);

    let text = parse_files([first, second]);
    assert_eq!(
        text.issues,
        [at(
            1,
            ShellIssue::RangeTooWide {
                heading: "surface.append5001-9000".into(),
                text: "5001-9000".into()
            }
        )]
    );
    assert_eq!(
        (text.shell.surfaces.len(), text.shell.appends.len()),
        (2, 0)
    );
    let boxes: Vec<_> = (text.boxes.iter())
        .map(|definition| match definition {
            BoxDefinition::Surface(lines) => lines.targets.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        boxes,
        [
            vec![AppendTarget::Range {
                start: 0,
                end: 5000
            }],
            vec![AppendTarget::Single(9001)],
        ]
    );
}

#[test]
fn formats_and_version_are_judged_per_text() {
    let legacy = "surface0\n{\n0interval,always\n0pattern0,100,5,overlay,0,0\n}\n";
    let rows = "surface1\n{\nanimation0.interval,always\n}\n";
    let modern = format!("descript\n{{\nversion,1\n}}\n{rows}");

    let mixed = |text: &str| {
        (parse_all(text).issues.iter()).any(|i| matches!(i, ShellIssue::MixedFormats { .. }))
    };
    assert!(mixed(&format!("{legacy}{modern}")));
    for texts in [[legacy, &modern], [&modern, legacy]] {
        let text = parse_files(texts);
        assert_eq!(text.issues, []);
        assert_eq!(text.shell.surfaces.len(), 2);
    }

    let mismatched = parse_files([rows, &modern, rows]);
    assert_eq!(files(&mismatched), [0, 2]);
    assert!(
        (mismatched.issues.iter())
            .all(|issue| matches!(issue.issue, ShellIssue::VersionMismatch { .. })),
        "{:?}",
        mismatched.issues
    );
}

#[test]
fn animation_sort_is_the_value_of_the_last_text_that_writes_it() {
    use SortOrder::{Ascend, Descend};
    let declared = |value: &str| format!("descript\n{{\nanimation-sort,{value}\n}}\n");
    let (ascend, descend, empty) = (declared("ascend"), declared("descend"), declared(""));
    let silent = "surface0\n{\n}\n";
    for (texts, expected) in [
        ([descend.as_str(), &ascend], Some(Ascend)),
        ([&ascend, &descend], Some(Descend)),
        ([&ascend, silent], Some(Ascend)),
        ([silent, &ascend], Some(Ascend)),
        ([&ascend, &empty], None),
    ] {
        assert_eq!(
            parse_files(texts).shell.animation_sort,
            expected,
            "{texts:?}"
        );
    }
}

fn overridden(file: usize) -> FileIssue {
    at(file, ShellIssue::OverriddenAnimationSort)
}

#[test]
fn each_text_whose_animation_sort_differs_from_the_last_one_is_one_issue() {
    let (ascend, descend, empty) = (
        "animation-sort,ascend\n",
        "animation-sort,descend\n",
        "animation-sort,\n",
    );
    let silent = "surface0\n{\n}\n";
    let rewritten = "animation-sort,descend\nanimation-sort,ascend\n";
    for (texts, files) in [
        (&[ascend, descend, ascend][..], &[1][..]),
        (&[ascend, silent, ascend, descend], &[0, 2]),
        (&[ascend, empty], &[0]),
        (&[empty, ascend], &[0]),
        (&[rewritten, descend], &[0]),
        (&[ascend, ascend], &[]),
        (&[empty, descend, empty], &[]),
        (&[silent, ascend, silent], &[]),
        (&[rewritten], &[]),
        (&[rewritten, ascend], &[]),
    ] {
        let expected: Vec<_> = files.iter().copied().map(overridden).collect();
        assert_eq!(
            parse_files(texts.iter().copied()).issues,
            expected,
            "{texts:?}"
        );
    }
}

#[test]
fn an_unknown_animation_sort_before_ascend_is_both_unknown_and_overridden() {
    let unknown = FileIssue {
        file: 0,
        issue: ShellIssue::UnknownAnimationSort {
            value: "sideways".into(),
        },
    };
    let text = parse_files(["animation-sort,sideways\n", "animation-sort,ascend\n"]);
    assert_eq!(text.issues, [unknown, overridden(0)]);
}

#[test]
fn an_unknown_animation_sort_is_one_issue_of_each_text_that_ends_with_it() {
    let texts = [
        "animation-sort,sideways\n",
        "surface0\n{\n}\n",
        "animation-sort,\n",
        "animation-sort,zigzag\nanimation-sort,ascend\n",
        "animation-sort,sideways\ndescript\n{\nanimation-sort,zigzag\n}\n",
        "surface1\n{\n}\n",
    ];
    let unknown = |file, value: &str| FileIssue {
        file,
        issue: ShellIssue::UnknownAnimationSort {
            value: value.into(),
        },
    };
    let text = parse_files(texts);
    assert_eq!(
        text.issues,
        [unknown(0, "sideways"), unknown(4, "zigzag"), overridden(3)]
    );
    assert_eq!(
        text.shell.animation_sort,
        Some(SortOrder::Other("zigzag".into()))
    );
}
