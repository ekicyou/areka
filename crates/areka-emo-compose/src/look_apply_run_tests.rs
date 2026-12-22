//! 項が並ぶ対象（平らに並ぶ入れ子・まとまり・サーフェス全体）と親子に値を当てた計画の檻。

use super::super::STEPS;
use super::crop::{crop, cut, sheet};
use super::*;
use crate::draw_plan::Mix;
use crate::normalized::Transform;
use crate::origin::{OriginId, OriginKind};

/// アニメーション 2 が土台を面 8 に替え、アニメーション 1 の絵を挟んで後のコマも描く。
const PARTED: &str = "element0,overlay,a.png,0,0\n\
    animation1.interval,bind\nanimation1.pattern0,overlay,5,0,6,1\n\
    animation2.interval,bind\nanimation2.pattern0,base,8,0,0,0\n\
    animation2.pattern1,overlay,5,0,30,7\n";

/// アニメーション 1 が、普通の重ね（面 5・8）・`reduce`（面 6）・`replace`（面 5）・`asis`（面 6）を続けて描く。
const MIXED: &str = "element0,overlay,a.png,0,0\nanimation1.interval,bind\n\
    animation1.pattern0,overlay,5,0,3,1\nanimation1.pattern1,overlay,8,0,2,2\n\
    animation1.pattern2,reduce,6,0,4,5\nanimation1.pattern3,replace,5,0,9,8\n\
    animation1.pattern4,asis,6,0,1,7\n";

/// アニメーション 1 が、普通の重ね・差し込んだアニメーション 2（普通・`reduce`・普通）・普通の重ねを描く。
const INSERTED: &str = "element0,overlay,a.png,0,0\n\
    animation1.interval,bind\nanimation1.pattern0,overlay,5,0,2,1\n\
    animation1.pattern1,insert,2\nanimation1.pattern2,overlay,5,0,7,3\n\
    animation2.interval,bind\nanimation2.pattern0,overlay,5,0,1,1\n\
    animation2.pattern1,reduce,5,0,4,4\nanimation2.pattern2,overlay,5,0,9,2\n";

/// 平らに並ぶ入れ子・`asis` の入れ子（2 つ目は黒の塗りだけ）・平らに並ぶ 1 枚・`reduce` の絵。
const NESTED: &str = "element0,overlay,8,3,4\nelement1,asis,6,20,1\nelement2,asis,11,5,5\n\
    element3,overlay,5,2,2\nelement4,reduce,b.png,1,2\n";

pub(super) fn animation(id: u32) -> [PathStep; 1] {
    [PathStep::Animation(id)]
}

fn bound(body: &str) -> Scene {
    scene(body, &[1, 2], &PatternState::default())
}

/// 変形を外した項（変形は [`assert_put`] で比べる）。
fn bare(item: &PlanItem) -> PlanItem {
    let mut item = item.clone();
    if let PlanItem::Image { transform, .. } | PlanItem::GroupBegin { transform, .. } = &mut item {
        transform.turn = None;
    }
    item
}

#[track_caller]
pub(super) fn assert_bare(items: &[PlanItem], expected: &[PlanItem]) {
    assert_eq!(items.iter().map(bare).collect::<Vec<_>>(), expected);
}

/// 包みの開き（変形を除く）。
pub(super) fn wrap(x: i64, y: i64, opacity: f32, crop: Option<Crop>) -> PlanItem {
    PlanItem::GroupBegin {
        fit: None,
        transform: Transform::translate(x, y),
        opacity,
        mix: Mix::SOURCE_OVER,
        range: None,
        crop,
    }
}

/// 項を、左上が (x, y) の包みの中の座標へ移したもの。
pub(super) fn within(item: &PlanItem, (x, y): (i64, i64)) -> PlanItem {
    let mut item = item.clone();
    match &mut item {
        PlanItem::Image {
            transform, range, ..
        }
        | PlanItem::GroupBegin {
            transform, range, ..
        } => {
            let (tx, ty) = transform.offset();
            *transform = Transform::translate(tx - x, ty - y);
            if let Some(range) = range {
                (range.x, range.y) = (range.x - x, range.y - y);
            }
        }
        PlanItem::Fill { rect } => (rect.x, rect.y) = (rect.x - x, rect.y - y),
        PlanItem::GroupEnd => {}
    }
    item
}

fn is_identity_turn(item: &PlanItem) -> bool {
    *item == bare(item)
}

/// 半回転し、薄くし、切り抜く値。
fn everything() -> Look {
    Look {
        rotate: 180.0,
        opacity: 0.5,
        ..cut(1.0, -2.0, 6.5, 30.0)
    }
}

/// 平らに並んだ入れ子は、置いた面の外形の左上から 1 枚に包まれ、値は包みに 1 度だけ載る。
#[test]
fn flat_part_is_wrapped_as_one_sheet_at_its_outline() {
    let s = still(NESTED);
    let plain = &s.plan.items;
    let (w, h) = s.size(&[element(0)]).expect("描いている");
    assert_eq!((w, h), (18, 25));
    for look in [everything(), turned(180.0), faded(0.5), faded(0.0)] {
        let (items, issues) = s.apply(&[(&[element(0)], look)]);
        assert_eq!(issues, []);
        let mut expected = vec![
            wrap(3, 4, look.opacity, look.crop),
            within(&plain[0], (3, 4)),
            within(&plain[1], (3, 4)),
            PlanItem::GroupEnd,
        ];
        expected.extend_from_slice(&plain[2..]);
        assert_bare(&items, &expected);
        if look.rotate != 0.0 {
            assert_put(&items[0], &[((0.0, 0.0), (21.0, 29.0))]);
        }
        assert!(items[1..].iter().all(is_identity_turn));
    }
}

/// `asis` の入れ子は、黒の塗りも中身のまとめも同じ 1 枚に包まれる。塗りだけの物も同じ。
#[test]
fn asis_part_is_wrapped_with_its_black_fill() {
    let s = still(NESTED);
    let plain = &s.plan.items;
    let look = everything();
    let (items, issues) = s.apply(&[(&[element(1)], look), (&[element(2)], look)]);
    assert_eq!(issues, []);
    let mut expected = plain[..2].to_vec();
    expected.push(wrap(20, 1, 0.5, look.crop));
    expected.extend([within(&plain[2], (20, 1)), within(&plain[3], (20, 1))]);
    expected.extend_from_slice(&plain[4..7]);
    expected.extend([PlanItem::GroupEnd, wrap(5, 5, 0.5, look.crop)]);
    expected.extend([within(&plain[7], (5, 5)), within(&plain[8], (5, 5))]);
    expected.extend([PlanItem::GroupEnd, PlanItem::GroupEnd]);
    expected.extend_from_slice(&plain[10..]);
    assert_bare(&items, &expected);
    assert_put(&items[2], &[((0.0, 0.0), (29.0, 10.0))]);
    assert_put(&items[9], &[((0.0, 0.0), (12.0, 8.0))]);
}

/// 範囲が空の `asis` の入れ子は黒の塗りごと消え、普通の重ねの入れ子は透明な 1 枚になる。
#[test]
fn empty_part_leaves_no_black_behind() {
    let s = still(NESTED);
    let plain = &s.plan.items;
    let flat = Look {
        opacity: 0.5,
        ..cut(3.0, 1.0, 3.0, 4.0)
    };
    for look in [scaled(0.0, 1.0), flat] {
        let (items, issues) = s.apply(&[
            (&[element(0)], look),
            (&[element(1)], look),
            (&[element(2)], look),
        ]);
        assert_eq!(issues, []);
        let mut expected = vec![
            wrap(3, 4, 0.0, None),
            within(&plain[0], (3, 4)),
            within(&plain[1], (3, 4)),
            PlanItem::GroupEnd,
        ];
        expected.extend_from_slice(&plain[10..]);
        assert_eq!(items, expected);
    }
}

/// 平らに並んだ 1 枚だけの入れ子の切り抜きは、置いた面の座標で効くよう包みに載る。
#[test]
fn crop_of_a_lone_flat_part_counts_from_the_part() {
    let s = still(NESTED);
    let plain = &s.plan.items;
    let look = everything();
    let inner = [element(3), placed(5), element(0)];
    let (items, _) = s.apply(&[(&[element(3)], look), (&inner, faded(0.25))]);
    let picture = |opacity| {
        let mut item = within(&plain[10], (2, 2));
        if let PlanItem::Image { opacity: o, .. } = &mut item {
            *o = opacity;
        }
        item
    };
    let mut expected = plain[..10].to_vec();
    expected.extend([
        wrap(2, 2, 0.5, look.crop),
        picture(0.25),
        PlanItem::GroupEnd,
        plain[11].clone(),
    ]);
    assert_bare(&items, &expected);
    assert_put(&items[10], &[((0.0, 0.0), (10.0, 7.0))]);

    // 空の切り抜きは包まず、絵を透明な 1 枚にする。
    let (items, _) = s.apply(&[(&[element(3)], cut(3.0, 0.0, 2.0, 4.0))]);
    assert_eq!(items.len(), plain.len());
    assert_blank(&items[10], &plain[10]);
}

/// 間に別の絵を挟んだまとまりは続きごとに包まれ、どちらも同じ中心で動き、上下の順は変わらない。
#[test]
fn parted_animation_is_wrapped_run_by_run_around_one_center() {
    let s = bound(PARTED);
    let plain = &s.plan.items;
    assert_eq!(plain.len(), 4, "面 8 の 2 枚・別の絵・後のコマ");
    // 今描いている絵を囲む矩形は (1, 2) から (38, 25) まで。
    assert_eq!(s.size(&animation(2)), Some((37, 23)));
    for look in [everything(), turned(180.0), faded(0.5)] {
        let (items, issues) = s.apply(&[(&animation(2), look)]);
        assert_eq!(issues, []);
        let open = wrap(1, 2, look.opacity, look.crop);
        assert_bare(
            &items,
            &[
                open.clone(),
                within(&plain[0], (1, 2)),
                within(&plain[1], (1, 2)),
                PlanItem::GroupEnd,
                plain[2].clone(),
                open,
                within(&plain[3], (1, 2)),
                PlanItem::GroupEnd,
            ],
        );
        assert_eq!(items[0], items[5]);
        if look.rotate != 0.0 {
            assert_put(&items[0], &[((0.0, 0.0), (38.0, 25.0))]);
        }
    }
}

/// 描く物が残らなかった包みは残さない。
#[test]
fn a_sheet_left_without_pictures_is_not_emitted() {
    let s = still(
        "element0,overlay,a.png,0,0\nelement1,overlay,15,3,2\n}\nsurface15\n{\nelement0,asis,6,1,4\n",
    );
    let (items, _) = s.apply(&[
        (&[element(1)], turned(30.0)),
        (&[element(1), placed(15), element(0)], scaled(0.0, 1.0)),
    ]);
    assert_eq!(items, s.plan.items[..1]);
}

/// 変形だけのまとまりは、続けて並ぶ普通の重ねだけを包み、`reduce` と `replace` は同じ層で 1 つずつ同じ行列で動く。
#[test]
fn transform_only_animation_leaves_other_mixes_on_their_layer() {
    let s = bound(MIXED);
    let plain = &s.plan.items;
    assert_eq!(plain.len(), 16);
    let (w, h) = s.size(&animation(1)).expect("描いている");
    // 左上は `asis` の塗りの左端 1 と、面 5 の絵の上端 4。
    let at = (1, 4);
    let (items, issues) = s.apply(&[(&animation(1), turned(180.0))]);
    assert_eq!(issues, []);
    let open = wrap(1, 4, 1.0, None);
    let mut expected = vec![plain[0].clone(), open.clone()];
    expected.extend(plain[1..4].iter().map(|item| within(item, at)));
    expected.push(PlanItem::GroupEnd);
    expected.extend_from_slice(&plain[4..11]);
    expected.push(open);
    expected.extend(plain[11..13].iter().map(|item| within(item, at)));
    expected.extend_from_slice(&plain[13..]);
    expected.push(PlanItem::GroupEnd);
    assert_bare(&items, &expected);
    let end = (1.0 + w as f32, 4.0 + h as f32);
    let turned_back = |x: f32, y: f32| (1.0 + end.0 - x, 4.0 + end.1 - y);
    assert_eq!(items[1], items[13]);
    assert_put(&items[1], &[((0.0, 0.0), end)]);
    assert_put(&items[6], &[((0.0, 0.0), turned_back(4.0, 5.0))]);
    assert_put(&items[10], &[((0.0, 0.0), turned_back(9.0, 8.0))]);
}

/// 薄いか切り抜いたまとまりは、`reduce` も `replace` も同じ 1 枚に入れる（透過度 0 も）。
#[test]
fn faded_or_cropped_animation_takes_every_mix_into_one_sheet() {
    let s = bound(MIXED);
    let plain = &s.plan.items;
    for look in [
        everything(),
        faded(0.5),
        faded(0.0),
        cut(0.0, 1.0, 9.0, 9.0),
    ] {
        let (items, _) = s.apply(&[(&animation(1), look)]);
        let mut expected = vec![plain[0].clone(), wrap(1, 4, look.opacity, look.crop)];
        let mut depth = 0;
        for item in &plain[1..] {
            let outer = depth == 0;
            match item {
                PlanItem::GroupBegin { .. } => depth += 1,
                PlanItem::GroupEnd => depth -= 1,
                _ => {}
            }
            expected.push(if outer {
                within(item, (1, 4))
            } else {
                item.clone()
            });
        }
        expected.push(PlanItem::GroupEnd);
        assert_bare(&items, &expected);
    }
}

/// 倍率 0 のまとまり: 普通の重ねは透明な 1 枚、`reduce` は透明なまま重ね、`replace` は中身ごと出さない。
#[test]
fn empty_animation_follows_the_rule_of_each_mix() {
    let s = bound(MIXED);
    let plain = &s.plan.items;
    let (items, issues) = s.apply(&[(&animation(1), scaled(1.0, 0.0))]);
    assert_eq!(issues, []);
    assert_eq!(items.len(), plain.len() - 3 + 4);
    assert_eq!(items[1], wrap(1, 4, 0.0, None));
    assert_blank(&items[6], &plain[4]);
    assert_eq!(items[7..10], plain[5..8]);
    assert_eq!(items[10], wrap(1, 4, 0.0, None));
}

/// 差し込まれたアニメーションの絵もまとまりに入り、差し込んだ側と差し込まれた側の値は子から先に掛かる。
#[test]
fn inserted_animation_moves_with_its_host() {
    let s = bound(INSERTED);
    let plain = &s.plan.items;
    assert_eq!(plain.len(), 8);
    let bare_open = |x, y, look: Look| wrap(x, y, look.opacity, look.crop);
    // 差し込んだ側は (3, 4) から、差し込まれた側も (3, 4) から（`reduce` の絵は (6, 7)）。
    let host = Look {
        translate: (5.0, 0.0),
        ..scaled(2.0, 1.0)
    };
    let (items, _) = s.apply(&[(&animation(1), host)]);
    assert_bare(
        &items,
        &[
            plain[0].clone(),
            bare_open(3, 4, host),
            within(&plain[1], (3, 4)),
            within(&plain[2], (3, 4)),
            PlanItem::GroupEnd,
            plain[3].clone(),
            plain[4].clone(),
            plain[5].clone(),
            bare_open(3, 4, host),
            within(&plain[6], (3, 4)),
            within(&plain[7], (3, 4)),
            PlanItem::GroupEnd,
        ],
    );

    // 両方が変形だけなら、`reduce` は子の行列の後に親の行列を受けて同じ層に残る。
    let guest = turned(90.0);
    let (items, _) = s.apply(&[(&animation(1), host), (&animation(2), guest)]);
    assert_bare(
        &items,
        &[
            plain[0].clone(),
            bare_open(3, 4, host),
            within(&plain[1], (3, 4)),
            bare_open(0, 0, guest),
            within(&plain[2], (3, 4)),
            PlanItem::GroupEnd,
            PlanItem::GroupEnd,
            plain[3].clone(),
            plain[4].clone(),
            plain[5].clone(),
            bare_open(3, 4, host),
            bare_open(0, 0, guest),
            within(&plain[6], (3, 4)),
            PlanItem::GroupEnd,
            within(&plain[7], (3, 4)),
            PlanItem::GroupEnd,
        ],
    );
    // どちらの範囲も (3, 4) から (17, 9) まで。
    // 子: 中心 (10, 6.5) で 90 度 → (4, 4) は (12.5, 0.5)。親: 中心 x = 10 で 2 倍 → 15、ずれ 5。
    assert_eq!(s.size(&animation(1)), Some((14, 5)));
    assert_eq!(s.size(&animation(2)), Some((14, 5)));
    assert_put(&items[7], &[((0.0, 0.0), (20.0, 0.5))]);
}

/// 薄い子のまとまりは `reduce` を含めて 1 枚のまま、変形だけの親の包みに 1 続きで入る。
#[test]
fn solid_child_is_one_plain_picture_for_its_moving_parent() {
    let s = bound(INSERTED);
    let plain = &s.plan.items;
    let (items, _) = s.apply(&[(&animation(1), turned(180.0)), (&animation(2), faded(0.5))]);
    assert_bare(
        &items,
        &[
            plain[0].clone(),
            wrap(3, 4, 1.0, None),
            within(&plain[1], (3, 4)),
            wrap(0, 0, 0.5, None),
            within(&plain[2], (3, 4)),
            within(&plain[3], (3, 4)),
            plain[4].clone(),
            plain[5].clone(),
            within(&plain[6], (3, 4)),
            PlanItem::GroupEnd,
            within(&plain[7], (3, 4)),
            PlanItem::GroupEnd,
        ],
    );
    assert!(!is_identity_turn(&items[1]));
    assert!(items[2..].iter().all(is_identity_turn));

    // 薄い子が `reduce` から始まっても、親の包みは切れない。
    let led_by_reduce = bound(
        "element0,overlay,a.png,0,0\n\
         animation1.interval,bind\nanimation1.pattern0,overlay,5,0,2,1\n\
         animation1.pattern1,insert,2\n\
         animation2.interval,bind\nanimation2.pattern0,reduce,5,0,4,4\n",
    );
    let (items, _) =
        led_by_reduce.apply(&[(&animation(1), turned(180.0)), (&animation(2), faded(0.5))]);
    let plain_led = &led_by_reduce.plan.items;
    assert_bare(
        &items,
        &[
            plain_led[0].clone(),
            wrap(4, 4, 1.0, None),
            within(&plain_led[1], (4, 4)),
            wrap(2, 3, 0.5, None),
            within(&plain_led[2], (6, 7)),
            plain_led[3].clone(),
            PlanItem::GroupEnd,
            PlanItem::GroupEnd,
            PlanItem::GroupEnd,
        ],
    );

    // 親が薄ければ、変形だけの子の `reduce` は親の 1 枚の中で効き、子の行列だけを受ける。
    let (items, _) = s.apply(&[
        (
            &animation(1),
            Look {
                rotate: 90.0,
                ..faded(0.5)
            },
        ),
        (&animation(2), turned(180.0)),
    ]);
    let ends = items.iter().rposition(|item| *item == PlanItem::GroupEnd);
    assert_eq!(ends, Some(items.len() - 1), "親は 1 枚");
    let reduce = items.iter().position(
        |item| matches!(item, PlanItem::GroupBegin { mix, .. } if *mix != Mix::SOURCE_OVER),
    );
    let reduce = &items[reduce.expect("`reduce` が在る")];
    assert_eq!(bare(reduce), within(&plain[3], (3, 4)));
    // 子の範囲 (3, 4)〜(17, 9) の半回転: 親の 1 枚の中の (1, 0) は (13, 5)。
    assert_put(reduce, &[((0.0, 0.0), (13.0, 5.0))]);
}

/// サーフェスの全体は、変形だけでも `reduce` ごと 1 枚に包まれ、外形は変わらない。
#[test]
fn whole_surface_is_one_sheet_at_its_outline() {
    let s =
        still("element0,overlay,a.png,-3,2\nelement1,reduce,b.png,1,2\nelement2,overlay,5,2,2\n");
    let plain = &s.plan.items;
    let extent = s.plan.extent;
    let (mut out, mut issues) = (empty_plan(), Vec::new());
    apply_looks(
        &s.plan,
        &s.atlas,
        &Looks::from([(path(&[]), turned(180.0))]),
        &mut out,
        &mut LookScratch::default(),
        &mut issues,
    );
    assert_eq!((out.extent, issues), (extent, vec![]));
    let mut expected = vec![wrap(0, 0, 1.0, None)];
    expected.extend_from_slice(plain);
    expected.push(PlanItem::GroupEnd);
    assert_bare(&out.items, &expected);
    let corner = (extent.w as f32, extent.h as f32);
    assert_put(&out.items[0], &[((0.0, 0.0), corner)]);

    // 部品として置いた面の全体は、置いた行とは別の包みになり、置いた行の値はその 1 枚に続けて掛かる。
    let (part, row) = ([element(2), placed(5)], [element(2)]);
    let look = Look {
        opacity: 0.5,
        ..turned(180.0)
    };
    let (items, _) = s.apply(&[(&part, look), (&row, look)]);
    assert_bare(
        &items[2..],
        &[
            wrap(2, 2, 0.25, None),
            within(&plain[2], (2, 2)),
            PlanItem::GroupEnd,
        ],
    );
    assert_put(&items[2], &[((3.0, 1.0), (5.0, 3.0))]);
}

/// 置いた面の値が在れば、置いた行の切り抜きは面の値を掛けた後の 1 枚に効く（`asis` の 1 まとめの物も）。
#[test]
fn crop_of_the_row_applies_after_the_value_of_its_part() {
    let rowless = "element0,overlay,a.png,0,0\nelement1,asis,13,7,8\n}\nsurface13\n{\n\
        animation1.interval,always\nanimation1.pattern0,reduce,6,0,2,1\n";
    for (body, id) in [
        ("element0,overlay,a.png,0,0\nelement1,overlay,5,7,8\n", 5),
        (rowless, 13),
    ] {
        let s = still(body);
        let look = cut(1.0, 0.0, 4.0, 3.0);
        let (part, row) = ([element(1), placed(id)], [element(1)]);
        let (items, _) = s.apply(&[(&part, turned(90.0)), (&row, look)]);
        let mut expected = vec![
            s.plan.items[0].clone(),
            wrap(7, 8, 1.0, look.crop),
            wrap(0, 0, 1.0, None),
            within(&s.plan.items[1], (7, 8)),
        ];
        expected.extend_from_slice(&s.plan.items[2..]);
        expected.extend([PlanItem::GroupEnd, PlanItem::GroupEnd]);
        assert_bare(&items, &expected);
        assert!(is_identity_turn(&items[1]) && !is_identity_turn(&items[2]));
    }
}

/// 包んだ中の `replace` は、範囲も包みの座標へ移る。
#[test]
fn replaced_range_is_counted_from_the_sheet() {
    let s = bound(MIXED);
    let (items, _) = s.apply(&[(&animation(1), faded(0.5))]);
    let ranges: Vec<_> = items
        .iter()
        .filter_map(|item| match item {
            PlanItem::GroupBegin { range, .. } => *range,
            _ => None,
        })
        .collect();
    let (x, y, w, h) = (8, 4, 8, 5);
    assert_eq!(ranges, [IRect { x, y, w, h }]);
}

/// 包んだ中の絵 1 枚の切り抜きは、包みの座標へ移した絵を包む。
#[test]
fn cropped_picture_inside_a_sheet_sits_in_the_sheet_coordinates() {
    let s = still(NESTED);
    let look = cut(1.0, 2.0, 4.0, 5.0);
    let inner = [element(0), placed(8), element(0)];
    let (items, _) = s.apply(&[(&[element(0)], faded(0.5)), (&inner, look)]);
    let moved = within(&s.plan.items[0], (3, 4));
    assert_eq!(items[1], sheet(&moved, crop(1.0, 2.0, 4.0, 5.0), None));
    assert_eq!(items[4], within(&s.plan.items[1], (3, 4)));
}

/// 有限でない値とつぶれた値は、続きがいくつに分かれても対象につき 1 度だけ返す。
#[test]
fn issues_come_once_per_target() {
    let s = bound(PARTED);
    let broken = Look {
        skew: (90.0, 0.0),
        rotate: f32::NAN,
        ..Look::default()
    };
    let target = path(&animation(2));
    let (items, issues) = s.apply(&[(&animation(2), broken)]);
    let field = LookField::Rotate;
    assert_eq!(
        issues,
        [
            LookIssue::NotFinite {
                path: target.clone(),
                field
            },
            LookIssue::Collapsed { path: target },
        ]
    );
    assert_eq!((&items[0], &items[5]), (&wrap(1, 2, 0.0, None), &items[0]));

    // どちらも有限でも、親子を掛けた答えが有限の数に収まらない。
    let s = scene(
        "element0,overlay,a.png,0,0\n\
         animation1.interval,bind\nanimation1.pattern0,reduce,5,0,2,1\n\
         animation1.pattern1,insert,2\nanimation1.pattern2,insert,3\n\
         animation2.interval,bind\nanimation2.pattern0,reduce,5,0,1,1\n\
         animation2.pattern1,reduce,5,0,4,4\n\
         animation3.interval,bind\nanimation3.pattern0,reduce,5,0,7,3\n",
        &[1, 2, 3],
        &PatternState::default(),
    );
    let huge = scaled(1e30, 1e30);
    let (items, issues) = s.apply(&[
        (&animation(1), huge),
        (&animation(2), huge),
        (&animation(3), huge),
    ]);
    let path = path(&animation(1));
    assert_eq!(issues, [LookIssue::Collapsed { path }]);
    let plain = &s.plan.items;
    assert_eq!((items.len(), plain.len()), (13, 13));
    assert!(!is_identity_turn(&items[1]));
    for i in [4, 7, 10] {
        assert_blank(&items[i], &plain[i]);
    }
}

/// 値の行列・中の座標の写し。点は `(x, y)` → `(a x + c y + e, b x + d y + f)`。
pub(super) type Map = [f64; 6];

fn chain([a, b, c, d, e, f]: Map, [p, q, r, s, t, u]: Map) -> Map {
    [
        a * p + b * r,
        a * q + b * s,
        c * p + d * r,
        c * q + d * s,
        e * p + f * r + t,
        e * q + f * s + u,
    ]
}

fn shift((x, y): (i64, i64)) -> Map {
    [1.0, 0.0, 0.0, 1.0, x as f64, y as f64]
}

fn affine(m: crate::look::Affine) -> Map {
    [m.m11, m.m12, m.m21, m.m22, m.dx, m.dy].map(f64::from)
}

/// 項の列を描いた通りにたどり、絵と塗りごとの（根への写し, 不透明度の積）を順に答える。
pub(super) fn drawn(items: &[PlanItem]) -> Vec<(Map, f64)> {
    let (mut stack, mut all) = (vec![(shift((0, 0)), 1.0)], Vec::new());
    for item in items {
        let &(outer, faded) = stack.last().expect("対の閉じ");
        match item {
            PlanItem::Image {
                fit,
                transform,
                opacity,
                ..
            }
            | PlanItem::GroupBegin {
                fit,
                transform,
                opacity,
                ..
            } => {
                let fit = fit.map_or(shift((0, 0)), |fit| affine(fit.matrix()));
                let turn = transform.turn.map_or(shift((0, 0)), affine);
                let map = chain(chain(chain(fit, turn), shift(transform.offset())), outer);
                let entry = (map, faded * f64::from(*opacity));
                match item {
                    PlanItem::Image { .. } => all.push(entry),
                    _ => stack.push(entry),
                }
            }
            PlanItem::Fill { rect } => all.push((chain(shift((rect.x, rect.y)), outer), faded)),
            PlanItem::GroupEnd => drop(stack.pop()),
        }
    }
    assert_eq!(stack.len(), 1);
    all
}

/// 値ごとに 1 枚ずつ、出どころを根へたどって掛けた答え（項の列の形に頼らない）。
pub(super) fn reference(s: &Scene, looks: &Looks) -> Vec<(Map, f64)> {
    let mut scratch = LookScratch::default();
    scratch.measure(&s.plan, &s.atlas);
    let values: Vec<_> = (0..s.plan.origins.len() as u32)
        .map(|i| {
            let [x, y, right, bottom] = scratch.targets[i as usize].range?;
            let look = looks.get(&s.plan.path_of(OriginId(i)))?;
            let size = ((right - x) as u32, (bottom - y) as u32);
            let turn = affine(look.matrix(size).expect("つぶれない値"));
            let back = chain(shift((-x, -y)), turn);
            Some((chain(back, shift((x, y))), f64::from(look.opacity)))
        })
        .collect();
    let (mut groups, mut all): (Vec<usize>, _) = (Vec::new(), Vec::new());
    for (i, item) in s.plan.items.iter().enumerate() {
        match item {
            PlanItem::GroupBegin { .. } => groups.push(i),
            PlanItem::GroupEnd => drop(groups.pop()),
            _ => {
                let (mut map, mut faded) = (shift((0, 0)), 1.0);
                for (k, &at) in [i].iter().chain(groups.iter().rev()).enumerate() {
                    if let PlanItem::Image { fit, opacity, .. }
                    | PlanItem::GroupBegin { fit, opacity, .. } = &s.plan.items[at]
                    {
                        if k > 0 {
                            let (x, y) = scratch.places[at];
                            map = chain(map, shift((-x, -y)));
                        }
                        map = chain(map, fit.map_or(shift((0, 0)), |f| affine(f.matrix())));
                        faded *= f64::from(*opacity);
                    }
                    map = chain(map, shift(scratch.places[at]));
                    let outer = groups.len().checked_sub(k + 1).map(|g| groups[g]);
                    let end = outer.map(|g| s.plan.item_origins[g]);
                    let mut next = Some(s.plan.item_origins[at]);
                    while let Some(id) = next.filter(|_| next != end) {
                        if let Some((turn, opacity)) = values[id.0 as usize] {
                            (map, faded) = (chain(map, turn), faded * opacity);
                        }
                        next = s.plan.origins[id.0 as usize].parent;
                    }
                }
                all.push((map, faded));
            }
        }
    }
    all
}

/// 対象の全部に違う値を当てても、1 つおきに外しても、アニメーションだけに当てても、絵ごとの場所と濃さは、出どころを根へたどって 1 つずつ掛けた
/// 答えと同じで、絵の並びは変わらない。
#[test]
fn every_picture_lands_where_its_ancestors_put_it() {
    let boxed = "element0,overlay,a.png,1,0\nelement1,overlay,12,20,30,--scaling,-36,30,--alpha,51\n\
        element2,overlay,10,3,1\nelement3,replace,8,7,4,--scaling,50%,200%\n\
        animation1.interval,bind\nanimation1.pattern0,asis,9,0,3,3\n\
        animation1.pattern1,reduce,8,0,2,6\nanimation1.pattern2,overlay,14,0,-4,2\n\
        animation2.interval,bind,background\nanimation2.pattern0,overlay,10,0,2,9\n\
        }\nsurface14\n{\nelement0,overlay,b.png,2,1\nelement1,reduce,a.png,1,3\n\
        animation5.interval,always\nanimation5.pattern0,reduce,5,0,3,2\n\
        animation6.interval,always\nanimation6.pattern0,overlay,8,0,1,7\n";
    for body in [PARTED, MIXED, INSERTED, NESTED, boxed] {
        let s = bound(body);
        let targets: Vec<_> = s.plan.pictures().collect();
        assert!(targets.len() > 5);
        for (step, only_turn) in [
            (0, true),
            (1, true),
            (1, false),
            (2, true),
            (2, false),
            (3, true),
        ] {
            let looks: Looks = targets
                .iter()
                .enumerate()
                .filter(|(i, path)| match step {
                    0 => matches!(path.steps.last(), Some(PathStep::Animation(_))),
                    _ => i % step == 0,
                })
                .map(|(i, path)| {
                    let k = i as f32;
                    let look = Look {
                        translate: (k, 3.0 - k),
                        scale: (1.0 + 0.1 * (k % 3.0), 0.9),
                        rotate: 20.0 + 7.0 * k,
                        opacity: if only_turn || i % 2 == 0 { 1.0 } else { 0.8 },
                        ..Look::default()
                    };
                    (path.clone(), look)
                })
                .collect();
            let (mut out, mut issues) = (empty_plan(), Vec::new());
            let mut scratch = LookScratch::default();
            apply_looks(
                &s.plan,
                &s.atlas,
                &looks,
                &mut out,
                &mut scratch,
                &mut issues,
            );
            assert_eq!(issues, []);
            let pictures = |items: &[PlanItem]| -> Vec<_> {
                let picture = |item: &PlanItem| match item {
                    PlanItem::Image { element, mix, .. } => Some((*element, *mix)),
                    _ => None,
                };
                items.iter().filter_map(picture).collect()
            };
            assert_eq!(pictures(&out.items), pictures(&s.plan.items));
            let (got, want) = (drawn(&out.items), reference(&s, &looks));
            assert_eq!(got.len(), want.len());
            for (i, ((got, faded), (want, opacity))) in got.iter().zip(&want).enumerate() {
                let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-2);
                assert!(near, "{i}: {got:?} != {want:?}");
                assert!((faded - opacity).abs() < 1e-5, "{i}: {faded} != {opacity}");
            }
        }
    }
}

/// 差し込みと入れ子が深くても、親をたどる回数は、出どころ・項・足した包みの数に比例する。
#[test]
fn deep_targets_are_walked_once_not_once_per_item() {
    const DEPTH: u32 = 300;
    const MANY: usize = 900;
    let steps_of = |s: &Scene, looks: &Looks| {
        let (mut out, mut issues) = (empty_plan(), Vec::new());
        let mut scratch = LookScratch::default();
        STEPS.set(0);
        apply_looks(
            &s.plan,
            &s.atlas,
            looks,
            &mut out,
            &mut scratch,
            &mut issues,
        );
        assert_eq!(issues, []);
        (STEPS.get(), out.items)
    };

    // 絵は外形の左の外に置く（画素の上限で切られない）。
    // 差し込みの鎖の先に、同じ層に並ぶ `reduce` の絵。
    let mut body = String::from("element0,overlay,a.png,0,0\n");
    for i in 1..DEPTH {
        body += &format!(
            "animation{i}.interval,bind\nanimation{i}.pattern0,insert,{}\n",
            i + 1
        );
    }
    body += &format!("animation{DEPTH}.interval,bind\n");
    for k in 0..MANY {
        body += &format!(
            "animation{DEPTH}.pattern{k},reduce,5,0,-{},1\n",
            100 + k % 7
        );
    }
    let binds: Vec<_> = (1..=DEPTH).collect();
    let s = scene(&body, &binds, &PatternState::default());
    let look = Look {
        translate: (1.0, 0.0),
        ..Look::default()
    };
    let looks: Looks = binds.iter().map(|&i| (path(&animation(i)), look)).collect();
    let (steps, items) = steps_of(&s, &looks);
    assert_eq!(items.len(), 1 + 3 * MANY, "包まない");
    let x = s.plan.items[1].clone();
    let PlanItem::GroupBegin { transform, .. } = x else {
        panic!("`reduce` のまとめのはず: {x:?}");
    };
    let moved = (transform.offset().0 as f32 + DEPTH as f32, 1.0);
    assert_put(&items[1], &[((0.0, 0.0), moved)]);
    assert!(steps <= DEPTH as usize + 3 * MANY, "{steps}");

    // 平らに並ぶ入れ子の鎖の先に、普通の重ねの絵。
    let mut body = String::from("element0,overlay,100,1,1\n");
    for i in 100..100 + DEPTH {
        let next = i + 1;
        body += &format!("}}\nsurface{i}\n{{\nelement0,overlay,{next},0,0\n");
    }
    body += &format!("}}\nsurface{}\n{{\n", 100 + DEPTH);
    for k in 0..MANY {
        let x = if k == 0 { 0 } else { -100 - k as i64 % 7 };
        body += &format!("element{k},overlay,a.png,{x},1\n");
    }
    let s = still(&body);
    let mut steps = vec![element(0)];
    let mut looks = Looks::new();
    for i in 100..=100 + DEPTH {
        looks.insert(path(&steps), look);
        steps.push(placed(i));
        looks.insert(path(&steps), look);
        steps.push(element(0));
    }
    let (steps, items) = steps_of(&s, &looks);
    assert_eq!(items.len(), MANY + 2 * looks.len());
    assert!(steps <= looks.len() + 2 * MANY, "{steps}");
}

/// 包みを積んでも、入れ物は温まれば増えない。
#[test]
fn wrapping_reuses_its_buffers() {
    let s = bound(INSERTED);
    let looks: Looks = s.plan.pictures().map(|path| (path, turned(30.0))).collect();
    let (mut out, mut scratch) = (empty_plan(), LookScratch::default());
    let mut run = || {
        let mut issues = Vec::new();
        apply_looks(
            &s.plan,
            &s.atlas,
            &looks,
            &mut out,
            &mut scratch,
            &mut issues,
        );
        let caps = [
            out.items.capacity(),
            scratch.layers.capacity(),
            scratch.joints.capacity(),
            scratch.later.capacity(),
            scratch.held.capacity(),
            scratch.climb.capacity(),
        ];
        (out.items.clone(), caps)
    };
    let warm = run();
    assert!(warm.1.iter().all(|&cap| cap > 0));
    for _ in 0..3 {
        assert_eq!(run(), warm);
    }
}

/// まとめの出どころは、いつも中の項の出どころの親か自分（包みを探す道が、まとめの外へ出ない前提）。
#[test]
fn group_origin_is_above_every_item_inside() {
    for body in [PARTED, MIXED, INSERTED, NESTED] {
        let s = bound(body);
        let mut groups = Vec::new();
        for (item, &origin) in s.plan.items.iter().zip(&s.plan.item_origins) {
            if let Some(&group) = groups.last() {
                let mut up = std::iter::successors(Some(origin), |id: &OriginId| {
                    s.plan.origins[id.0 as usize].parent
                });
                assert!(up.any(|id| id == group), "{item:?}");
            }
            match item {
                PlanItem::GroupBegin { .. } => groups.push(origin),
                PlanItem::GroupEnd => drop(groups.pop()),
                _ => {}
            }
        }
        assert!(matches!(s.plan.origins[0].kind, OriginKind::Surface { .. }));
    }
}
