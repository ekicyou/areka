//! 切り抜きを当てた計画の項の列の檻。

use areka_emo_atlas::{AnimatedImage, AnimationFrame, AnimationInfo, ElementId, LoopCount};
use areka_parsers::shell::parse;

use super::*;
use crate::draw_plan::Mix;
use crate::fit::Fit;
use crate::nesting::ElementKind;
use crate::normalized::Transform;
use crate::plan_test_support::{bake_surfaces, bound_world, solid};

/// 静止画と 3 コマの `anim.png`（8×6）を、書いた `--clipping` ごと焼く。`pick` は動く絵のコマ。
fn baked(body: &str, pick: usize) -> Scene {
    let base = Path::new("shell");
    let mut dec = MemoryDecoder::default();
    for &(rel, w, h) in STILLS {
        dec.insert_unmultiplied(base.join(rel), solid(w, h, 9));
    }
    insert_stills(&mut dec, base, STILLS.iter().copied());
    let film = AnimatedImage {
        frames: (0..3u8)
            .map(|i| AnimationFrame {
                image: solid(8, 6, 10 + i),
                delay_ms: 50,
            })
            .collect(),
        loop_count: LoopCount::Infinite,
    };
    let path = base.join("anim.png");
    dec.insert_animated_unmultiplied(&path, Err("not used".into()), Ok(film.clone()));
    let info = AnimationInfo {
        width: 8,
        height: 6,
        frame_count: 3,
    };
    dec.insert_animated(&path, info, Err("not used".into()), Ok(film));
    let shell = parse(&format!(
        "charset,UTF-8\nsurface0\n{{\n{body}}}\n{}",
        PARTS.replace("element0,overlay,t.png,0,0\n", "")
    ));
    let baked = bake_surfaces(&shell.surfaces, base, &dec);
    // 入れ子の面の番号も絵の名前として探すので、その分の失敗だけが残る。
    let errors = format!("{:?}", baked.errors);
    assert!(!errors.contains(".png"), "{errors}");
    let world = bound_world(&shell, &[], &baked.table);
    let mut pattern = PatternState::default();
    for row in &world.surface(0).expect("面 0").elements {
        if let ElementKind::Film(film) = row.kind {
            pattern.set_film(film, world.film_sheet(film).expect("コマの表").frames[pick]);
        }
    }
    let atlas = baked.table;
    let plan = plan_of(&world, &atlas, 0, &BindSet::default(), &pattern).expect("計画を組める");
    Scene { plan, atlas }
}

pub(super) fn crop(left: f32, top: f32, right: f32, bottom: f32) -> Crop {
    Crop {
        left,
        top,
        right,
        bottom,
    }
}

pub(super) fn cut(left: f32, top: f32, right: f32, bottom: f32) -> Look {
    Look {
        crop: Some(crop(left, top, right, bottom)),
        ..Look::default()
    }
}

/// 項 `plain` の値を持ち、切り抜きと範囲だけを替えたまとめの開き。
pub(super) fn sheet(plain: &PlanItem, look: Crop, area: Option<IRect>) -> PlanItem {
    let (PlanItem::Image {
        fit,
        transform,
        opacity,
        mix,
        ..
    }
    | PlanItem::GroupBegin {
        fit,
        transform,
        opacity,
        mix,
        ..
    }) = *plain
    else {
        panic!("置き方を持つ項のはず: {plain:?}");
    };
    PlanItem::GroupBegin {
        fit,
        transform,
        opacity,
        mix,
        range: area,
        crop: Some(look),
    }
}

/// まとめの中に置く原寸の絵。
fn inside(element: ElementId, x: i64, y: i64) -> PlanItem {
    PlanItem::Image {
        element,
        fit: None,
        transform: Transform::translate(x, y),
        opacity: 1.0,
        mix: Mix::SOURCE_OVER,
        range: None,
    }
}

fn picture(s: &Scene, rel: &str) -> ElementId {
    s.atlas.resolve(SetId(0), rel).expect(rel)
}

/// 静的な値と後から当てた値は包んだ 1 枚に 1 度だけ載り、中心は切り抜く前の絵の真ん中のまま。
#[test]
fn cropped_picture_becomes_one_sheet_carrying_every_value_once() {
    let s = baked(
        "element0,overlay,a.png,0,0\n\
         element1,reduce,b.png,3,5,--scaling,-200%,300%,--alpha,51\n\
         element2,overlay,c.png,1,1\n",
        0,
    );
    let look = Look {
        translate: (7.0, -3.0),
        rotate: 90.0,
        opacity: 0.5,
        ..scaled(2.0, 1.0)
    };
    let cropped = Look {
        crop: Some(crop(2.5, -4.0, 7.0, 3.0)),
        ..look
    };
    let whole = s.apply(&[(&[element(1)], look)]).0;
    let (items, issues) = s.apply(&[(&[element(1)], cropped)]);
    assert_eq!(
        items,
        [
            s.plan.items[0].clone(),
            sheet(&whole[1], crop(2.5, 0.0, 7.0, 3.0), None),
            inside(picture(&s, "b.png"), 0, 0),
            PlanItem::GroupEnd,
            s.plan.items[2].clone(),
        ]
    );
    assert_eq!(issues, []);
    assert_put(&items[1], &[((0.0, 0.0), (26.0, -12.0))]);
    assert_eq!(opacity(&items[1]), 0.2 * 0.5);
    let PlanItem::GroupBegin { fit, mix, .. } = items[1] else {
        panic!("まとめのはず");
    };
    let (from, to) = ((10, 4), (20, 12));
    let flip = (true, false);
    assert_eq!(fit, Some(Fit { from, to, flip }));
    assert_eq!(mix.to_string(), "d2d-destination-in");
}

/// 切り抜いた絵は元の絵に替わり、元の絵の座標の矩形で切られ、画素の場所は変わらない。
#[test]
fn clipped_row_shows_the_original_picture_at_the_same_place() {
    let s = baked(
        "element0,overlay,a.png,10,20,--clipping,3,1,9,5,--scaling,-10,12\n\
         element1,overlay,a.png,30,40,--clipping,-2,1,6,6\n\
         element2,asis,a.png,1,2,--clipping,3,1,7,5\n",
        0,
    );
    let (a, asis) = (
        picture(&s, "a.png"),
        s.atlas.resolve_asis(SetId(0), "a.png").expect("asis"),
    );
    let look = cut(1.0, 2.0, 12.0, 5.5);
    let plain = &s.plan.items;
    let (items, issues) = s.apply(&[
        (&[element(0)], look),
        (&[element(1)], look),
        (&[element(2)], look),
    ]);
    assert_eq!(
        items,
        [
            sheet(&plain[0], crop(-2.0, 1.0, 5.0, 4.5), None),
            inside(a, -3, -1),
            PlanItem::GroupEnd,
            sheet(&plain[1], crop(1.0, 1.0, 8.0, 4.5), None),
            inside(a, 0, -1),
            PlanItem::GroupEnd,
            sheet(&plain[2], crop(-2.0, 1.0, 5.0, 4.5), None),
            inside(asis, -3, -1),
            PlanItem::GroupEnd,
        ]
    );
    assert_eq!(issues, []);

    // 中心は `--clipping` の後の 10×12 の真ん中のまま。
    let turned = Look {
        rotate: 180.0,
        ..look
    };
    let (items, _) = s.apply(&[(&[element(0)], turned)]);
    assert_put(&items[0], &[((0.0, 0.0), (20.0, 32.0))]);
}

/// 動く絵は、今のコマの元の絵に替わる（`asis` 用の絵も）。
#[test]
fn clipped_film_shows_the_same_frame_of_the_original() {
    for pick in 0..3 {
        let s = baked(
            "element0,overlay,anim.png,5,6,--clipping,3,1,7,5\n\
             element1,asis,anim.png,5,6,--clipping,3,1,7,5\n\
             element2,overlay,anim.png,5,6\n",
            pick,
        );
        let frame = |id| s.atlas.animation(id).expect("動く絵").frames[pick];
        let normal = frame(picture(&s, "anim.png"));
        let asis = frame(s.atlas.resolve_asis(SetId(0), "anim.png").expect("asis"));
        let look = cut(0.0, 0.0, 4.0, 2.0);
        let (items, _) = s.apply(&[
            (&[element(0)], look),
            (&[element(1)], look),
            (&[element(2)], look),
        ]);
        let pictures = [&items[1], &items[4], &items[7]];
        assert_eq!(
            pictures.map(Clone::clone),
            [
                inside(normal, -3, -1),
                inside(asis, -3, -1),
                inside(normal, 0, 0)
            ],
            "コマ {pick}"
        );
    }
}

/// `replace` は切り抜いた範囲だけを置き換える（端数は外へ丸める・`--clipping` の外へも出る）。
#[test]
fn replaced_range_becomes_the_cropped_one() {
    let s = baked(
        "element0,overlay,d.png,0,0\n\
         element1,replace,a.png,10,20\n\
         element2,replace,a.png,10,20,--clipping,3,1,9,5,--scaling,-10,12\n\
         element3,replace,6,30,40,--scaling,18,-27\n",
        0,
    );
    let (items, _) = s.apply(&[
        (&[element(1)], cut(1.5, 2.0, 4.0, 99.0)),
        (&[element(2)], cut(1.0, 2.0, 12.0, 5.5)),
        (&[element(3)], cut(4.0, 1.0, 99.0, 3.0)),
    ]);
    let area = |x, y, w, h| Some(IRect { x, y, w, h });
    let plain = &s.plan.items;
    assert_eq!(
        items[1],
        sheet(&plain[1], crop(1.5, 2.0, 4.0, 6.0), area(11, 22, 3, 4))
    );
    assert_eq!(
        items[4],
        sheet(&plain[2], crop(-2.0, 1.0, 5.0, 4.5), area(10, 23, 14, 12))
    );
    assert_eq!(
        items[7],
        sheet(&plain[3], crop(4.0, 1.0, 9.0, 3.0), area(38, 58, 10, 6))
    );
    assert_eq!(items[8..], plain[4..]);
}

/// まとめ 1 つの入れ子は、中を変えずにそのまとめを切り抜く。原点より左の絵も矩形に入れば残る。
#[test]
fn nested_sheet_takes_the_crop_itself() {
    let s = baked(
        "element0,overlay,a.png,0,0\n\
         element1,overlay,6,3,4,--scaling,-18,27\n\
         element2,base,6,5,5\n\
         element3,asis,5,7,8,--alpha,51\n",
        0,
    );
    let plain = &s.plan.items;
    let opens: Vec<_> = (0..plain.len())
        .filter(|&i| matches!(plain[i], PlanItem::GroupBegin { .. }))
        .collect();
    let [scaled, base, faded, ..] = opens[..] else {
        panic!("まとめが 3 つ在るはず: {plain:?}");
    };
    let look = cut(-6.0, 1.0, 2.5, 40.0);
    let area = look.crop.expect("切り抜き");
    let (items, issues) = s.apply(&[
        (&[element(1)], look),
        (&[element(2)], look),
        (&[element(3)], look),
    ]);
    assert_eq!(issues, []);
    assert_eq!(items.len(), plain.len());
    for i in 0..plain.len() {
        if [scaled, base, faded].contains(&i) {
            assert_eq!(items[i], sheet(&plain[i], area, None), "{i}");
        } else {
            assert_eq!(items[i], plain[i], "{i}");
        }
    }
}

/// element定義を持たない面を `asis` で置いた 1 つのまとめは、置いた面の物でも、置いた行の切り抜きを受ける。
#[test]
fn rowless_asis_part_takes_the_crop_of_its_row() {
    let s = baked(
        "element0,overlay,a.png,0,0\nelement1,asis,13,7,8\n}\nsurface13\n{\n\
         animation1.interval,always\nanimation1.pattern0,reduce,6,0,2,1\n",
        0,
    );
    let plain = &s.plan.items;
    let kind = s.plan.origins[s.plan.item_origins[1].0 as usize].kind;
    assert!(
        matches!(kind, crate::origin::OriginKind::Surface { id: 13, .. }),
        "{plain:?}"
    );
    let look = cut(1.0, -2.0, 5.0, 3.0);
    let (items, _) = s.apply(&[(&[element(1)], look)]);
    assert_eq!(items.len(), plain.len());
    assert_eq!(items[1], sheet(&plain[1], crop(1.0, -2.0, 5.0, 3.0), None));
    assert_eq!(items[2..], plain[2..]);
}

/// 画像の範囲で切って空になる矩形も、幅の無い矩形も、範囲が空の絵と同じ扱いで、記録の値は無い。
#[test]
fn empty_crop_is_a_blank_picture_without_an_issue() {
    let s = baked(
        "element0,overlay,a.png,0,0,--clipping,3,1,7,5\nelement1,replace,b.png,3,5\n\
         element2,replace,10,30,40\nelement3,overlay,6,1,2\n",
        0,
    );
    let plain = &s.plan.items;
    let flat = |look| Look {
        skew: (90.0, 0.0),
        opacity: 0.5,
        ..look
    };
    let nothing = [
        cut(2.0, 3.0, 2.0, 5.0),
        cut(2.0, 5.0, 4.0, 3.0),
        cut(4.0, 1.0, 2.0, 3.0),
    ];
    let outside = [
        cut(10.0, 0.0, 20.0, 4.0),
        cut(0.0, 9.0, 8.0, 12.0),
        cut(-9.0, 0.0, 0.0, 4.0),
        cut(0.0, -9.0, 8.0, 0.0),
    ];
    for look in nothing.into_iter().chain(outside).map(flat) {
        let (items, issues) = s.apply(&[
            (&[element(0)], look),
            (&[element(1)], look),
            (&[element(2)], look),
        ]);
        assert_eq!(issues, [], "{look:?}");
        assert_blank(&items[0], &plain[0]);
        assert_eq!(items[1..], plain[9..], "{look:?}");
    }
    for look in nothing.map(flat) {
        let (items, issues) = s.apply(&[(&[element(3)], look)]);
        assert_eq!(issues, []);
        assert_blank(&items[9], &plain[9]);
        assert_eq!(items[10..], plain[10..]);
    }
}

/// 透過度 0 は切り抜きと変形を残し、つぶれた絵は切り抜きも外す。
#[test]
fn transparent_crop_keeps_its_place_and_collapsed_one_does_not() {
    let s = baked("element0,overlay,b.png,3,5\n", 0);
    let look = Look {
        rotate: 180.0,
        opacity: 0.0,
        ..cut(1.0, 1.0, 4.0, 3.0)
    };
    let (items, _) = s.apply(&[(&[element(0)], look)]);
    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0],
        sheet(
            &s.apply(&[(&[element(0)], Look { crop: None, ..look })]).0[0],
            crop(1.0, 1.0, 4.0, 3.0),
            None
        )
    );
    assert_eq!(opacity(&items[0]), 0.0);
    assert_put(&items[0], &[((0.0, 0.0), (13.0, 9.0))]);

    let skew = (90.0, 0.0);
    let (items, issues) = s.apply(&[(&[element(0)], Look { skew, ..look })]);
    assert_eq!(items.len(), 1);
    assert_blank(&items[0], &s.plan.items[0]);
    let path = path(&[element(0)]);
    assert_eq!(issues, [LookIssue::Collapsed { path }]);
}

/// 部品の中の絵の切り抜きは中の絵だけを包み、置いた行の値は包んだ 1 枚に続けて掛かる。
#[test]
fn outer_values_go_onto_the_cropped_sheet_of_the_inner_picture() {
    let s = baked("element0,overlay,a.png,0,0\nelement1,overlay,5,20,30\n", 0);
    let inner = [element(1), placed(5), element(0)];
    let outer = Look {
        opacity: 0.5,
        ..turned(180.0)
    };
    let look = Look {
        opacity: 0.25,
        ..cut(1.0, 0.0, 3.0, 1.0)
    };
    let (items, _) = s.apply(&[(&[element(1)], outer), (&inner, look)]);
    assert_eq!(items.len(), 4);
    // 面 5 は (20, 30) から 8×5、絵は (22, 33)。
    assert_put(&items[1], &[((0.0, 0.0), (26.0, 32.0))]);
    assert_eq!(opacity(&items[1]), 0.125);
    assert_eq!(items[2], inside(picture(&s, "c.png"), 0, 0));
    assert_eq!(items[3], PlanItem::GroupEnd);
}

/// 切り抜いた絵の入るまとめが消えれば、包みごと消えて続きの絵が残る。
#[test]
fn cropped_picture_in_a_vanished_sheet_vanishes_with_it() {
    let s = baked(
        "element0,overlay,a.png,0,0\nelement1,replace,6,3,5\nelement2,overlay,c.png,1,1\n",
        0,
    );
    let inner = [element(1), placed(6), element(0)];
    let look = cut(1.0, 1.0, 4.0, 3.0);
    let (items, _) = s.apply(&[(&inner, look)]);
    assert_eq!(items.len(), s.plan.items.len() + 2);
    assert_eq!(items[3], inside(picture(&s, "a.png"), 0, 0));
    let (items, _) = s.apply(&[(&inner, look), (&[element(1)], scaled(0.0, 1.0))]);
    let plain = &s.plan.items;
    assert_eq!(items, [plain[0].clone(), plain[plain.len() - 1].clone()]);
}
