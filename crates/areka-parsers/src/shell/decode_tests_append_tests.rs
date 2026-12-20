//! surface.append ターゲット指定の捕捉。

use super::{
    Animation, AppendTarget, Collision, CollisionBounds, CollisionName, CollisionShape, DrawMethod,
    Interval, Pattern, decode, lex,
};
use crate::shell::PatternWait;

/// 混在ターゲット（ヘッダ＋範囲＋範囲）＋ collision 捕捉。
/// `surface.append10,2100-2110,2200-2210` → [Single(10), Range{2100,2110}, Range{2200,2210}]。
/// ヘッダ数値 10 は第1要素として一様に Single で扱い、範囲は展開しない。
#[test]
fn append_mixed_targets_with_collision_are_captured() {
    let input = "\
surface.append10,2100-2110,2200-2210
{
collision0,52,38,156,80,Head
}
";
    let shell = decode(lex(input));
    assert_eq!(shell.appends.len(), 1);
    assert_eq!(
        shell.appends[0].targets,
        vec![
            AppendTarget::Single(10),
            AppendTarget::Range {
                start: 2100,
                end: 2110,
            },
            AppendTarget::Range {
                start: 2200,
                end: 2210,
            },
        ]
    );
    assert_eq!(
        shell.appends[0].collisions,
        vec![Collision {
            index: 0,
            shape: CollisionShape::Rect(CollisionBounds {
                left: 52,
                top: 38,
                right: 156,
                bottom: 80
            }),
            name: CollisionName::new("Head".to_string()),
        }]
    );
    assert!(shell.surfaces.is_empty());
}

/// 列挙なしヘッダ（単一ヘッダ数値のみ）→ targets == [Single(2200)]・animation 集約。
#[test]
fn append_header_only_captures_single_target_and_animation() {
    let input = "\
surface.append2200
{
animation0.interval,random,4
animation0.pattern0,overlay,2206,0,0,0
}
";
    let shell = decode(lex(input));
    assert_eq!(shell.appends.len(), 1);
    assert_eq!(shell.appends[0].targets, vec![AppendTarget::Single(2200)]);
    assert_eq!(
        shell.appends[0].animations,
        vec![Animation {
            options: Default::default(),
            id: 0,
            interval: Interval::Random { k: 4 },
            patterns: vec![Pattern {
                index: 0,
                method: DrawMethod::new("overlay".to_string()),
                surface_id: 2206,
                target: "2206".into(),
                wait: PatternWait::fixed(0),
                x: 0,
                y: 0,
            }],
        }]
    );
    assert!(shell.appends[0].collisions.is_empty());
}

/// 単一 ID 列挙（範囲でない）→ [Single(10), Single(2100)]。
#[test]
fn append_single_enumeration_targets() {
    let input = "surface.append10,2100\n{\n}\n";
    let shell = decode(lex(input));
    assert_eq!(shell.appends.len(), 1);
    assert_eq!(
        shell.appends[0].targets,
        vec![AppendTarget::Single(10), AppendTarget::Single(2100)]
    );
}

/// 範囲は展開しない: [Single(10), Range{2100,2110}] は記述子 2 個（個別 ID 12 個ではない）。
#[test]
fn append_range_is_not_expanded() {
    let input = "surface.append10,2100-2110\n{\n}\n";
    let shell = decode(lex(input));
    assert_eq!(shell.appends.len(), 1);
    // targets の長さは記述子数（2）であり、範囲展開後の個別 ID 数（1 + 11 = 12）ではない。
    assert_eq!(shell.appends[0].targets.len(), 2);
    assert_eq!(
        shell.appends[0].targets,
        vec![
            AppendTarget::Single(10),
            AppendTarget::Range {
                start: 2100,
                end: 2110,
            },
        ]
    );
}

/// append の animation も通常 surface と同じ集約（疎 index ＋負センチネル）で読む。
/// pattern0（surface_id 2106）＋ pattern3（surface_id -1）→ 1 個の Animation・index [0,3]・-1 保持。
#[test]
fn append_animation_reuses_sparse_and_negative_sentinel_aggregation() {
    let input = "\
surface.append2200
{
animation0.interval,random,4
animation0.pattern0,overlay,2106,0,0,0
animation0.pattern3,overlay,-1,80,0,0
}
";
    let shell = decode(lex(input));
    assert_eq!(shell.appends.len(), 1);
    assert_eq!(shell.appends[0].animations.len(), 1);
    let anim = &shell.appends[0].animations[0];
    assert_eq!(anim.id, 0);
    let indices: Vec<u32> = anim.patterns.iter().map(|p| p.index).collect();
    assert_eq!(indices, vec![0, 3]);
    assert_eq!(anim.patterns[1].surface_id, -1);
}

/// 複数 append ブロックは出現順で保持する。
#[test]
fn multiple_append_blocks_keep_appearance_order() {
    let input = "\
surface.append10,2100
{
}
surface.append2200
{
}
surface.append2110
{
}
";
    let shell = decode(lex(input));
    assert_eq!(shell.appends.len(), 3);
    assert_eq!(
        shell.appends[0].targets,
        vec![AppendTarget::Single(10), AppendTarget::Single(2100)]
    );
    assert_eq!(shell.appends[1].targets, vec![AppendTarget::Single(2200)]);
    assert_eq!(shell.appends[2].targets, vec![AppendTarget::Single(2110)]);
}

/// append の collision は通常 surface の collision と完全に同一構造（同一 Collision 型）。
#[test]
fn append_collision_uses_same_representation_as_surface() {
    let surface_input = "surface1000\n{\ncollision0,93,62,271,130,Head\n}\n";
    let append_input = "surface.append1000\n{\ncollision0,93,62,271,130,Head\n}\n";
    let surface_shell = decode(lex(surface_input));
    let append_shell = decode(lex(append_input));
    assert_eq!(
        append_shell.appends[0].collisions,
        surface_shell.surfaces[0].collisions
    );
}

/// 範囲の幅が上限 8193 を越える記述子は飛ばして `RangeTooWide`（error）を積む。
/// 記述子が残らないブレスは積まず、ほかの記述子とほかのブレスは読む。箱の転記も同じ上限で読む。
#[test]
fn range_wider_than_cap_is_skipped_and_recorded() {
    use crate::shell::{BoxDefinition, ShellIssue, parse_all};
    let input = "\
surface0-4294967295
{
element0,overlay,a.png,0,0
}
surface.append5,0-4294967295
{
collision0,1,2,3,4,Head
}
";
    let text = parse_all(input);
    assert!(text.shell.surfaces.is_empty());
    assert_eq!(text.shell.appends.len(), 1);
    assert_eq!(text.shell.appends[0].targets, vec![AppendTarget::Single(5)]);
    assert_eq!(
        text.issues,
        vec![
            ShellIssue::RangeTooWide {
                heading: "surface0-4294967295".into(),
                text: "0-4294967295".into(),
            },
            ShellIssue::RangeTooWide {
                heading: "surface.append5,0-4294967295".into(),
                text: "0-4294967295".into(),
            },
        ]
    );
    assert_eq!(text.issues[0].severity(), tracing::Level::ERROR);
    // 箱の転記も同じ記述子を飛ばす（記録は画像の側の 1 回だけ）。
    assert_eq!(text.boxes.len(), 1);
    match &text.boxes[0] {
        BoxDefinition::Append(lines) => {
            assert_eq!(lines.targets, vec![AppendTarget::Single(5)])
        }
        other => panic!("unexpected {other:?}"),
    }
}

/// 上限の境: 幅 8193（`0-8192`）は読み、幅 8194（`0-8193`）は飛ばす。番号の値にはかけない。
#[test]
fn range_width_cap_boundary() {
    use crate::shell::{ShellIssue, parse_all};
    let text = parse_all("surface0-8192\n{\n}\n");
    assert_eq!(
        text.shell.surfaces[0].targets,
        vec![AppendTarget::Range {
            start: 0,
            end: 8192
        }]
    );
    assert!(text.issues.is_empty());

    let text = parse_all("surface0-8193\n{\n}\n");
    assert!(text.shell.surfaces.is_empty());
    assert_eq!(
        text.issues,
        vec![ShellIssue::RangeTooWide {
            heading: "surface0-8193".into(),
            text: "0-8193".into(),
        }]
    );

    let text = parse_all("surface10000\n{\n}\nsurface10000-18192\n{\n}\n");
    assert_eq!(text.shell.surfaces.len(), 2);
    assert_eq!(
        text.shell.surfaces[0].targets,
        vec![AppendTarget::Single(10000)]
    );
    assert_eq!(
        text.shell.surfaces[1].targets,
        vec![AppendTarget::Range {
            start: 10000,
            end: 18192
        }]
    );
    assert!(text.issues.is_empty());
}

/// 上限はシェル全体の範囲の幅の合計にかかる（1 行に並べても、見出しを重ねても膨らまない）。
/// 除外の範囲は広げないので上限をかけない。
#[test]
fn range_width_cap_is_shell_wide() {
    use crate::shell::{ShellIssue, parse_all};
    let text = parse_all("surface0-8192,0-8192\n{\n}\n");
    assert_eq!(
        text.shell.surfaces[0].targets,
        vec![AppendTarget::Range {
            start: 0,
            end: 8192
        }]
    );
    assert_eq!(
        text.issues,
        vec![ShellIssue::RangeTooWide {
            heading: "surface0-8192,0-8192".into(),
            text: "0-8192".into(),
        }]
    );

    let text = parse_all("surface0-8192\n{\n}\nsurface8193-8193\n{\n}\n");
    assert_eq!(text.shell.surfaces.len(), 1);
    assert_eq!(
        text.issues,
        vec![ShellIssue::RangeTooWide {
            heading: "surface8193-8193".into(),
            text: "8193-8193".into(),
        }]
    );

    let text = parse_all("surface.append0,0-8192,!0-4294967295\n{\n}\n");
    assert_eq!(
        text.shell.appends[0].targets,
        vec![
            AppendTarget::Single(0),
            AppendTarget::Range {
                start: 0,
                end: 8192
            },
            AppendTarget::ExcludeRange {
                start: 0,
                end: 4294967295
            },
        ]
    );
    assert!(text.issues.is_empty());
}

#[test]
fn append_option_line_is_read_like_the_surface_brace() {
    let input = "\
descript
{
version,1
}
surface.append10
{
animation3.interval,always
animation3.option,exclusive+shared-index,(1,2)
animation4.option,exclusiv
}
";
    let crate::shell::ShellText { shell, issues, .. } = crate::shell::parse_all(input);
    let animations = &shell.appends[0].animations;
    let options = &animations[0].options;
    assert_eq!(
        options
            .exclusive
            .as_ref()
            .and_then(|e| e.targets.as_deref()),
        Some(&[1, 2][..])
    );
    assert!(options.shared_index);
    assert_eq!(animations[1].options, Default::default());
    assert!(
        matches!(
            issues.as_slice(),
            [crate::shell::ShellIssue::AnimationOption { heading, text, .. }]
                if heading == "surface.append10" && text == "animation4.option,exclusiv"
        ),
        "{issues:?}"
    );
}
