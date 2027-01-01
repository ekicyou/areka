//! `anchor.*`（アンカーの 3 状態の印）の読み取りの単体テスト。

use super::model::{BalloonAnchor, BalloonCursor, CursorColor};
use super::parse::{parse, parse_str};
use super::parse_tests::map;

/// 影を除く 31 キー。色の値は並び順の番号。
fn all_keys() -> Vec<(&'static str, &'static str)> {
    vec![
        ("anchor.style", "square"),
        ("anchor.brush.color.r", "1"),
        ("anchor.brush.color.g", "2"),
        ("anchor.brush.color.b", "3"),
        ("anchor.pen.color.r", "4"),
        ("anchor.pen.color.g", "5"),
        ("anchor.pen.color.b", "6"),
        ("anchor.font.color.r", "7"),
        ("anchor.font.color.g", "8"),
        ("anchor.font.color.b", "9"),
        ("anchor.blendmethod", "notmaskpen"),
        ("anchor.notselect.style", "underline"),
        ("anchor.notselect.brush.color.r", "11"),
        ("anchor.notselect.brush.color.g", "12"),
        ("anchor.notselect.brush.color.b", "13"),
        ("anchor.notselect.pen.color.r", "14"),
        ("anchor.notselect.pen.color.g", "15"),
        ("anchor.notselect.pen.color.b", "16"),
        ("anchor.notselect.font.color.r", "17"),
        ("anchor.notselect.font.color.g", "18"),
        ("anchor.notselect.font.color.b", "19"),
        ("anchor.visited.style", "none"),
        ("anchor.visited.brush.color.r", "21"),
        ("anchor.visited.brush.color.g", "22"),
        ("anchor.visited.brush.color.b", "23"),
        ("anchor.visited.pen.color.r", "24"),
        ("anchor.visited.pen.color.g", "25"),
        ("anchor.visited.pen.color.b", "26"),
        ("anchor.visited.font.color.r", "27"),
        ("anchor.visited.font.color.g", "28"),
        ("anchor.visited.font.color.b", "29"),
    ]
}

fn rgb(first: u8) -> CursorColor {
    CursorColor::new(Some(first), Some(first + 1), Some(first + 2))
}

fn marker(style: &str, first: u8, blendmethod: Option<&str>) -> BalloonCursor {
    BalloonCursor::new(
        Some(style.to_owned()),
        rgb(first),
        rgb(first + 3),
        rgb(first + 6),
        blendmethod.map(str::to_owned),
    )
}

#[test]
fn all_31_anchor_keys_are_read_into_their_own_slots() {
    let keys = all_keys();
    assert_eq!(keys.len(), 31);

    let got = parse(&map(&keys), None);

    assert_eq!(
        got.anchor(),
        &BalloonAnchor {
            selected: marker("square", 1, Some("notmaskpen")),
            not_selected: marker("underline", 11, None),
            visited: marker("none", 21, None),
        }
    );
    // 選択肢の印と普通の文字の色へは混ざらない。
    assert_eq!(got.cursor(), &BalloonCursor::default());
    assert_eq!(got.font().color().r(), None);
    assert!(got.key_issues().is_empty());
}

#[test]
fn image_layer_overrides_anchor_keys_one_by_one() {
    let image = map(&[
        ("anchor.style", "underline"),
        ("anchor.notselect.pen.color.g", "200"),
        ("anchor.visited.font.color.b", "201"),
    ]);

    let got = parse(&map(&all_keys()), Some(&image));

    assert_eq!(got.anchor().selected.style(), Some("underline"));
    assert_eq!(
        got.anchor().not_selected.pen_color(),
        CursorColor::new(Some(14), Some(200), Some(16))
    );
    assert_eq!(
        got.anchor().visited.font_color(),
        CursorColor::new(Some(27), Some(28), Some(201))
    );
    assert_eq!(got.anchor().selected.blendmethod(), Some("notmaskpen"));
}

#[test]
fn balloon_without_anchor_keys_leaves_every_item_unwritten() {
    let got = parse_str("cursor.style,square\nfont.color.r,1\n", None);

    assert_eq!(got.anchor(), &BalloonAnchor::default());
}

#[test]
fn unreadable_anchor_color_is_unwritten_and_recorded() {
    let got = parse_str("anchor.visited.brush.color.r,red\n", None);

    assert_eq!(got.anchor(), &BalloonAnchor::default());
    assert_eq!(got.key_issues().len(), 1);
    assert_eq!(got.key_issues()[0].key, "anchor.visited.brush.color.r");
}
