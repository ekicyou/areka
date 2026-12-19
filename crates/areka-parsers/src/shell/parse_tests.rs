//! parse の単体テスト。
//!
//! 公開 facade `parse`（lexer→decode 結線）の契約を検証する:
//! - 空入力で空 `Shell`。
//! - 同一入力 → 同一出力の純粋・決定的。
//! - facade 結線（surface/element/collision/animation・append・alias が
//!   `parse()` 経由で期待モデルへ写像される）。
//! - subset 外/不正断片でもパニックせず部分認識を返す。

use super::model::{
    Animation, AppendTarget, Collision, CollisionBounds, CollisionName, CollisionShape, DefRef,
    DrawMethod, Element, ElementOptions, ElementPath, Interval, Pattern, Shell, Surface,
    SurfaceAlias, SurfaceAppend,
};
use super::{ShellIssue, parse, parse_all};
use crate::shell::PatternWait;

/// 空白・ヘッダのみの入力も空 `Shell` を返す（寛容スキップ）。
#[test]
fn header_only_input_yields_empty_shell() {
    let shell = parse("charset,UTF-8\ndescript\n{\n}\n");
    assert_eq!(shell.surfaces, vec![]);
    assert_eq!(shell.appends, vec![]);
    assert_eq!(shell.aliases, vec![]);
}

/// 同一の非自明入力を2回パースすると等価な `Shell` を返す（純粋・決定的）。
#[test]
fn parse_is_deterministic() {
    let input = "\
surface0
{
element0,overlay,body.png,10,20
collision0,1,2,3,4,Head
animation0.interval,bind
animation0.pattern0,overlay,100,50,0,0
}

surface.append0
{
collision0,5,6,7,8,Bust
}

kero.surface.alias
{
smile,[0,1,2]
}
";
    let a = parse(input);
    let b = parse(input);
    assert_eq!(a, b);
}

/// facade 結線: surface（element/collision/animation）・append・alias が
/// `parse()` 経由で期待モデルへ写像される（lex→decode 結線の証明）。
#[test]
fn facade_wires_lex_and_decode() {
    let input = "\
surface0
{
element0,overlay,body.png,10,20
collision0,1,2,3,4,Head
animation0.interval,bind
animation0.pattern0,overlay,100,50,0,0
}

surface.append0
{
collision0,5,6,7,8,Bust
}

kero.surface.alias
{
smile,[0,1,2]
}
";
    let shell = parse(input);

    let expected = Shell {
        surfaces: vec![Surface {
            targets: vec![AppendTarget::Single(0)],
            elements: vec![Element {
                layer: 0,
                path: ElementPath::new("body.png".to_string()),
                x: 10,
                y: 20,
                method: DrawMethod::new("overlay".to_string()),
                options: ElementOptions::new(String::new()),
            }],
            collisions: vec![Collision {
                index: 0,
                shape: CollisionShape::Rect(CollisionBounds {
                    left: 1,
                    top: 2,
                    right: 3,
                    bottom: 4,
                }),
                name: CollisionName::new("Head".to_string()),
            }],
            animations: vec![Animation {
                options: Default::default(),
                id: 0,
                interval: Interval::Bind,
                patterns: vec![Pattern {
                    index: 0,
                    // overlay 行の method は原文のまま（field[1]＝"overlay"）。
                    method: DrawMethod::new("overlay".to_string()),
                    surface_id: 100,
                    target: "100".into(),
                    wait: PatternWait::fixed(50),
                    x: 0,
                    y: 0,
                }],
            }],
        }],
        appends: vec![SurfaceAppend {
            targets: vec![AppendTarget::Single(0)],
            elements: vec![],
            collisions: vec![Collision {
                index: 0,
                shape: CollisionShape::Rect(CollisionBounds {
                    left: 5,
                    top: 6,
                    right: 7,
                    bottom: 8,
                }),
                name: CollisionName::new("Bust".to_string()),
            }],
            animations: vec![],
        }],
        aliases: vec![SurfaceAlias {
            key: super::model::AliasKey::new("smile".to_string()),
            ids: vec![0, 1, 2],
            owner: super::model::AliasOwner::Character(1),
        }],
        animation_sort: None,
        collision_sort: None,
        // 登場順ストリーム: surface0 → surface.append0 → kero.surface.alias。
        definitions: vec![DefRef::Surface(0), DefRef::Append(0), DefRef::Alias(0)],
    };

    assert_eq!(shell, expected);
}

/// subset 外/不正断片を含む入力でもパニックせず、認識可能部分は保持する
/// （局所吸収・全域継続・部分認識）。
#[test]
fn malformed_fragment_does_not_panic_and_keeps_partial() {
    // 壊れた行を含むが、正常な surface と element は認識される。
    let input = "\
surface0
{
element0,overlay,body.png,10,20
this_is_a_garbage_line_without_meaning
}
";
    let shell = parse(input);
    assert_eq!(shell.surfaces.len(), 1);
    assert_eq!(shell.surfaces[0].targets, [AppendTarget::Single(0)]);
    assert_eq!(shell.surfaces[0].elements.len(), 1);
    assert_eq!(shell.surfaces[0].elements[0].path.as_str(), "body.png");
}

/// 終わりで閉じていないブレスは中身を今どおり落とし（Shell・箱・描けない行のどれにも入らない）、
/// `parse_all` が見出しと行の番号を `UnclosedAtEnd` として返す。前のブレスは読む。
#[test]
fn parse_all_reports_unclosed_final_brace() {
    let input = "\
surface0
{
element0,overlay,a.png,0,0
}
surface9
{
element0,overlay,x.png,0,0
element1,replace,y.png,0,0
";
    let text = parse_all(input);
    assert_eq!(text.shell.surfaces.len(), 1);
    assert_eq!(text.boxes.len(), 1);
    assert!(text.undrawn.is_empty());
    assert_eq!(
        text.issues,
        vec![ShellIssue::UnclosedAtEnd {
            heading: "surface9".to_string(),
            line: 5,
        }]
    );
    assert_eq!(text.shell, parse(input));
}

/// 崩れの文は崩れの出たファイルの名前を差し込め、名前を渡さない文は `surfaces.txt` を名指す。
#[test]
fn issue_message_names_the_file_it_came_from() {
    let issue = ShellIssue::UnclosedAtEnd {
        heading: "sakura.surface.alias".into(),
        line: 3,
    };
    assert_eq!(
        issue.message_in("alias.txt"),
        "shell: alias.txt の 3 行目のブレス `sakura.surface.alias` が終わりまで閉じていないので中身を読まない"
    );
    assert_eq!(issue.message(), issue.message_in("surfaces.txt"));
    assert!(issue.message().contains("surfaces.txt"));
}
