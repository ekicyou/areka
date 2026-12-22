//! 値を当てた計画の項の列と、対象の範囲の大きさの檻。

use std::path::Path;

use areka_emo_atlas::{AtlasTable, MemoryDecoder, SetId};

use super::{LookScratch, apply_looks};
use crate::bind::BindSet;
use crate::draw_plan::{DrawPlan, IRect, PlanItem};
use crate::look::{Crop, Look, LookField, LookIssue, Looks};
use crate::origin::{PathStep, PicturePath};
use crate::pattern::PatternState;
use crate::plan_test_support::{
    bake_films_and_bind, empty_plan, frame, insert_film_2x2, insert_stills, plan_of,
    transparent_wxh,
};

const STILLS: &[(&str, u32, u32)] = &[
    ("a.png", 8, 6),
    ("b.png", 10, 4),
    ("c.png", 6, 2),
    ("d.png", 4, 8),
];
const FILM: &str = "film.apng";

/// 面 5 は 1 枚（平らに並ぶ・外形 8×5）、面 6 は `reduce` を持つ（まとめになる・外形 9×9）、面 8 は面 5 を
/// (10, 20) に置き、面 9 は面 5 を 2 倍に裏返して (10, 20) に置く。
/// 面 10 は面 6 のまとめを中に持ち、面 11 は全透明の絵だけを持つ。
const PARTS: &str = "surface5\n{\nelement0,overlay,c.png,2,3\n}\n\
    surface6\n{\nelement0,overlay,a.png,0,0\nelement1,reduce,d.png,5,1\n}\n\
    surface8\n{\nelement0,overlay,a.png,1,2\nelement1,overlay,5,10,20\n}\n\
    surface9\n{\nelement0,overlay,c.png,1,0\nelement1,overlay,5,10,20,--scaling,-16,10\n}\n\
    surface10\n{\nelement0,overlay,6,0,0\nelement1,overlay,a.png,1,1\n}\n\
    surface11\n{\nelement0,overlay,t.png,0,0\n}\n\
    surface12\n{\nelement0,overlay,a.png,0,0\nelement1,overlay,6,3,4\n}\n";

#[path = "look_apply_crop_tests.rs"]
mod crop;

#[path = "look_apply_run_tests.rs"]
mod run;

#[path = "look_apply_fold_tests.rs"]
mod fold;

type Point = (f32, f32);

struct Scene {
    plan: DrawPlan,
    atlas: AtlasTable,
}

fn scene(body: &str, binds: &[u32], pattern: &PatternState) -> Scene {
    let mut dec = MemoryDecoder::default();
    let base = Path::new("shell");
    insert_stills(&mut dec, base, STILLS.iter().copied());
    let (w, h, stride, bgra, has_alpha) = transparent_wxh(7, 3);
    dec.insert(base.join("t.png"), w, h, stride, bgra, has_alpha);
    insert_film_2x2(&mut dec, base.join(FILM), &[100, 100], None);
    let rels = STILLS.iter().map(|&(rel, ..)| rel).chain(["t.png", FILM]);
    let text = format!("charset,UTF-8\nsurface0\n{{\n{body}}}\n{PARTS}");
    let (world, atlas) = bake_films_and_bind(&dec, base, rels, &text, &[]);
    let binds = BindSet::from_ids(binds.iter().copied());
    let plan = plan_of(&world, &atlas, 0, &binds, pattern).expect("計画を組める");
    Scene { plan, atlas }
}

fn still(body: &str) -> Scene {
    scene(body, &[], &PatternState::default())
}

fn element(number: u32) -> PathStep {
    PathStep::Element { number, nth: 0 }
}

fn placed(id: u32) -> PathStep {
    PathStep::Surface { id, nth: 0 }
}

fn path(steps: &[PathStep]) -> PicturePath {
    PicturePath {
        root: 0,
        steps: steps.to_vec(),
    }
}

impl Scene {
    fn apply(&self, looks: &[(&[PathStep], Look)]) -> (Vec<PlanItem>, Vec<LookIssue>) {
        let looks: Looks = looks.iter().map(|&(p, look)| (path(p), look)).collect();
        let (mut out, mut issues) = (empty_plan(), Vec::new());
        let mut scratch = LookScratch::default();
        apply_looks(
            &self.plan,
            &self.atlas,
            &looks,
            &mut out,
            &mut scratch,
            &mut issues,
        );
        (out.items, issues)
    }

    fn size(&self, steps: &[PathStep]) -> Option<(u32, u32)> {
        self.plan.size_of(&self.atlas, &path(steps))
    }
}

/// 項の座標の点が、項の並ぶ層のどこに置かれるか。
fn put(item: &PlanItem, p: Point) -> Point {
    let (PlanItem::Image { transform, .. } | PlanItem::GroupBegin { transform, .. }) = item else {
        panic!("置き方を持つ項のはず: {item:?}");
    };
    let (x, y) = transform.turn.expect("変形が載る").map(p);
    let (tx, ty) = transform.offset();
    (x + tx as f32, y + ty as f32)
}

#[track_caller]
fn assert_put(item: &PlanItem, points: &[(Point, Point)]) {
    for &(from, to) in points {
        let got = put(item, from);
        assert!(
            (got.0 - to.0).abs() < 1e-3 && (got.1 - to.1).abs() < 1e-3,
            "{from:?} -> {got:?} != {to:?}"
        );
    }
}

/// `item` の変形と不透明度だけを、値を当てる前の `plain` に戻したもの。
fn without_look(mut item: PlanItem, plain: &PlanItem) -> PlanItem {
    use PlanItem::{GroupBegin, Image};
    match (&mut item, plain) {
        (
            Image {
                transform, opacity, ..
            },
            Image {
                transform: t,
                opacity: o,
                ..
            },
        )
        | (
            GroupBegin {
                transform, opacity, ..
            },
            GroupBegin {
                transform: t,
                opacity: o,
                ..
            },
        ) => (*transform, *opacity) = (*t, *o),
        _ => panic!("同じ種類の項のはず: {plain:?}"),
    }
    item
}

fn opacity(item: &PlanItem) -> f32 {
    match item {
        PlanItem::Image { opacity, .. } | PlanItem::GroupBegin { opacity, .. } => *opacity,
        other => panic!("不透明度を持つ項のはず: {other:?}"),
    }
}

/// 透明な 1 枚（変形なし・不透明度 0）になり、ほかの欄は `plain` のまま。
#[track_caller]
fn assert_blank(item: &PlanItem, plain: &PlanItem) {
    assert_eq!(opacity(item), 0.0);
    let (PlanItem::Image { transform, .. } | PlanItem::GroupBegin { transform, .. }) = item else {
        panic!("置き方を持つ項のはず: {item:?}");
    };
    assert_eq!(transform.turn, None);
    assert_eq!(without_look(item.clone(), plain), *plain);
}

fn scaled(x: f32, y: f32) -> Look {
    Look {
        scale: (x, y),
        ..Look::default()
    }
}

fn turned(rotate: f32) -> Look {
    Look {
        rotate,
        ..Look::default()
    }
}

fn faded(opacity: f32) -> Look {
    Look {
        opacity,
        ..Look::default()
    }
}

/// 静的な大きさと反転は項に残り、後の変形はその後の 20×12 の真ん中 (10, 6) を中心に掛かる。
#[test]
fn look_multiplies_onto_the_static_size_and_opacity() {
    let s = still(
        "element0,overlay,a.png,0,0\n\
         element1,overlay,b.png,3,5,--scaling,-200%,300%,--alpha,51\n\
         element2,overlay,c.png,1,1\n",
    );
    let look = Look {
        translate: (7.0, -3.0),
        opacity: 0.5,
        rotate: 90.0,
        ..scaled(2.0, 1.0)
    };
    let (items, issues) = s.apply(&[(&[element(1)], look)]);
    assert_eq!(issues, []);
    assert_eq!(items.len(), 3);
    assert_eq!(
        (&items[0], &items[2]),
        (&s.plan.items[0], &s.plan.items[2]),
        "ほかの絵は変わらない"
    );
    assert_put(
        &items[1],
        &[
            ((0.0, 0.0), (26.0, -12.0)),
            ((20.0, 0.0), (26.0, 28.0)),
            ((0.0, 12.0), (14.0, -12.0)),
        ],
    );
    assert_eq!(opacity(&items[1]), 0.2 * 0.5);
    assert_eq!(
        without_look(items[1].clone(), &s.plan.items[1]),
        s.plan.items[1]
    );
}

/// 透過度は 0〜1 に収める。透過度だけの値は変形を載せない。
#[test]
fn opacity_is_clamped_and_adds_no_transform() {
    let s = still("element0,overlay,a.png,2,1,--alpha,51\n");
    let with = |value| s.apply(&[(&[element(0)], faded(value))]).0;
    assert_eq!(with(3.0), s.plan.items);
    assert_blank(&with(-2.0)[0], &s.plan.items[0]);
    let half = with(0.5);
    assert_eq!(opacity(&half[0]), 0.2 * 0.5);
    assert_blank(
        &s.apply(&[(&[element(0)], faded(0.0))]).0[0],
        &s.plan.items[0],
    );
}

/// 何も変えない値と、描いていない対象の値では、項の列が前と等しく、記録の値も無い。
#[test]
fn values_that_change_nothing_leave_the_items_as_they_are() {
    let s = still(
        "element0,overlay,a.png,0,0\nelement1,overlay,6,3,4,--scaling,20,30\n\
         element2,asis,6,5,5\nelement3,replace,b.png,1,2,--alpha,51\n",
    );
    let center_only = Look {
        center: Some((1.0, 2.0)),
        ..Look::default()
    };
    let broken = Look {
        rotate: f32::NAN,
        ..scaled(0.0, 1.0)
    };
    let (items, issues) = s.apply(&[]);
    assert_eq!((items, issues), (s.plan.items.clone(), vec![]));

    let (items, issues) = s.apply(&[
        (&[], Look::default()),
        (&[element(0)], center_only),
        (&[element(1)], Look::default()),
        (&[element(3)], Look::default()),
        (&[element(9)], broken),
        (&[element(0), placed(5)], broken),
        (&[PathStep::Animation(1)], broken),
        (&[PathStep::Element { number: 1, nth: 1 }], broken),
    ]);
    assert_eq!((items, issues), (s.plan.items.clone(), vec![]));

    let other = PicturePath {
        root: 5,
        steps: vec![element(0)],
    };
    let (mut out, mut issues) = (empty_plan(), Vec::new());
    apply_looks(
        &s.plan,
        &s.atlas,
        &Looks::from([(other.clone(), broken)]),
        &mut out,
        &mut LookScratch::default(),
        &mut issues,
    );
    assert_eq!((&out.items, issues), (&s.plan.items, vec![]));
    assert_eq!(s.plan.size_of(&s.atlas, &other), None, "別の面の対象");
}

/// 面・土台の面・外形は写し、出どころの 2 列は空。入れ物は温まれば増えない。
#[test]
fn output_copies_the_surface_and_reuses_its_buffers() {
    let s = still("element0,overlay,6,1,2\nelement1,overlay,5,9,9\nelement2,overlay,a.png,3,3\n");
    let looks = Looks::from([
        (path(&[element(0)]), turned(30.0)),
        (path(&[element(1), placed(5), element(0)]), turned(30.0)),
        (
            path(&[element(2)]),
            Look {
                crop: Some(Crop {
                    left: 1.0,
                    top: 0.0,
                    right: 3.0,
                    bottom: 2.0,
                }),
                ..turned(30.0)
            },
        ),
    ]);
    let (mut out, mut scratch, mut issues) = (s.plan.clone(), LookScratch::default(), Vec::new());
    (out.surface_id, out.base_surface) = (77, 78);
    (out.extent.w, out.extent.h) = (0, 0);
    let mut run = |looks: &Looks| {
        apply_looks(
            &s.plan,
            &s.atlas,
            looks,
            &mut out,
            &mut scratch,
            &mut issues,
        );
        assert_eq!(
            (out.surface_id, out.base_surface, out.extent),
            (s.plan.surface_id, s.plan.base_surface, s.plan.extent)
        );
        assert!(out.origins.is_empty() && out.item_origins.is_empty());
        let caps = (
            out.items.capacity(),
            scratch.targets.capacity(),
            scratch.places.capacity(),
            scratch.groups.capacity(),
            scratch.index.capacity(),
        );
        (out.items.clone(), caps)
    };
    let warm = run(&looks);
    assert_ne!(warm.0, s.plan.items);
    for _ in 0..3 {
        assert_eq!(run(&Looks::new()).0, s.plan.items);
        assert_eq!(run(&looks), warm);
    }
}

/// `replace` の範囲は、絵の範囲のまま絵と同じ項に残り、同じ変形で動く。透過度 0 でも場所は変わらない。
#[test]
fn replaced_range_moves_with_its_picture() {
    let s = still(
        "element0,overlay,a.png,0,0\nelement1,replace,b.png,3,5,--scaling,20,12\n\
         element2,replace,6,30,40\n",
    );
    for (steps, at, range) in [
        (element(1), 1, (3, 5, 20, 12)),
        (element(2), 2, (30, 40, 9, 9)),
    ] {
        let (x, y, w, h) = range;
        for value in [1.0, 0.0] {
            let look = Look {
                rotate: 180.0,
                ..faded(value)
            };
            let (items, _) = s.apply(&[(&[steps], look)]);
            assert_eq!(items.len(), s.plan.items.len());
            let (PlanItem::Image { range, .. } | PlanItem::GroupBegin { range, .. }) = &items[at]
            else {
                panic!("範囲を持つ項のはず");
            };
            assert_eq!(*range, Some(IRect { x, y, w, h }));
            let (right, bottom) = (x as f32 + w as f32, y as f32 + h as f32);
            assert_put(&items[at], &[((0.0, 0.0), (right, bottom))]);
            assert_eq!(opacity(&items[at]), value);
        }
    }
}

/// 範囲が空の `replace` は（まとめなら中身ごと）項を出さず、ほかは透明な 1 枚を残す。記録の値は無い。
#[test]
fn empty_picture_disappears_only_when_it_owns_a_range() {
    let s = still(
        "element0,overlay,a.png,0,0\nelement1,replace,b.png,3,5\nelement2,replace,6,30,40\n\
         element3,overlay,6,1,2\nelement4,reduce,c.png,1,1\n",
    );
    let empty = scaled(0.0, 1.0);
    let plain = &s.plan.items;
    assert_eq!(plain.len(), 11, "絵・絵・まとめ 4 項・まとめ 4 項・絵");

    let (items, issues) = s.apply(&[(&[element(1)], empty), (&[element(2)], empty)]);
    assert_eq!(items[..1], plain[..1]);
    assert_eq!(items[1..], plain[6..]);
    assert_eq!(issues, []);

    let (items, issues) = s.apply(&[
        (&[element(0)], empty),
        (&[element(3)], empty),
        (&[element(4)], empty),
    ]);
    assert_eq!(items.len(), plain.len());
    for i in 0..plain.len() {
        if [0, 6, 10].contains(&i) {
            assert_blank(&items[i], &plain[i]);
        } else {
            assert_eq!(items[i], plain[i]);
        }
    }
    assert_eq!(issues, []);
}

/// 消えるまとめの中に別のまとめが在っても、消えるのは対の閉じまでで、続きの絵は残る。
#[test]
fn vanished_group_takes_its_inner_groups_along() {
    let s =
        still("element0,overlay,a.png,0,0\nelement1,replace,10,3,5\nelement2,overlay,c.png,1,1\n");
    let plain = &s.plan.items;
    assert_eq!(plain.len(), 9, "絵・まとめ 7 項（中にまとめ 4 項）・絵");
    let (items, _) = s.apply(&[(&[element(1)], scaled(1.0, 0.0))]);
    assert_eq!(items, [plain[0].clone(), plain[8].clone()]);
}

/// 項が並ぶ element・まとまり・面の全体のつぶれた値は、続きごと透明な 1 枚になり、対象につき 1 度ずつ返る。
#[test]
fn collapsed_runs_become_blank_sheets() {
    let mut pattern = PatternState::default();
    pattern.set(3, frame(5, 1, 1));
    let s = scene(
        "element0,overlay,8,0,0\nelement1,asis,6,3,4\nelement2,asis,11,5,5\n\
         element3,overlay,5,2,2\n\
         animation3.interval,random,2\nanimation3.pattern0,overlay,5,0,0,0\n",
        &[],
        &pattern,
    );
    assert_eq!(
        s.size(&[element(2)]),
        Some((7, 3)),
        "塗りだけでも描いている"
    );
    let flat = Look {
        opacity: 0.5,
        skew: (90.0, 0.0),
        ..Look::default()
    };
    let cropped = Look {
        crop: Some(Crop {
            left: 1.0,
            top: 0.0,
            right: 3.0,
            bottom: 2.0,
        }),
        ..flat
    };
    let targets: [(&[PathStep], Look); 7] = [
        (&[], flat),
        (&[element(0)], cropped),
        (&[element(1)], cropped),
        (&[element(2)], cropped),
        (&[element(3)], cropped),
        (&[PathStep::Animation(3)], flat),
        (&[PathStep::Animation(3), placed(5)], flat),
    ];
    let (items, issues) = s.apply(&targets);
    let collapsed = targets.map(|(steps, _)| LookIssue::Collapsed { path: path(steps) });
    assert_eq!(issues, collapsed);
    // 根・平らな入れ子・まとまり・その中の面の 4 つの包みと、置いた 1 枚の絵。`asis` は塗りごと消える。
    let opens = items.iter().filter(|item| opens_blank(item)).count();
    assert_eq!((opens, items.len()), (4, 4 * 2 + 4), "{items:?}");
    assert!(opens_blank(&items[0]));
    assert_eq!(opacity(&items[5]), 0.0);
}

/// 変形も切り抜きも無い、不透明度 0 のまとめの開きか。
fn opens_blank(item: &PlanItem) -> bool {
    matches!(item, PlanItem::GroupBegin { transform, opacity: 0.0, crop: None, .. }
        if transform.turn.is_none())
}

/// 有限でない値だけを外して残りを当て、線につぶれた絵は透明な 1 枚にして、どちらも対象つきで返す。
#[test]
fn broken_values_and_collapsed_pictures_are_returned() {
    let s = still(
        "element0,overlay,a.png,0,0\nelement1,overlay,b.png,3,5\n\
         element2,replace,c.png,4,4\nelement3,overlay,5,7,7\n",
    );
    let half_broken = Look {
        translate: (4.0, 6.0),
        rotate: f32::INFINITY,
        skew: (f32::NAN, 0.0),
        ..Look::default()
    };
    let flat = Look {
        skew: (90.0, 0.0),
        ..Look::default()
    };
    let not_finite = |field| LookIssue::NotFinite {
        path: path(&[element(0)]),
        field,
    };
    let collapsed = |steps: &[PathStep]| LookIssue::Collapsed { path: path(steps) };
    let inner = [element(3), placed(5), element(0)];
    let huge = scaled(1e30, 1e30);
    let (items, issues) = s.apply(&[
        (&[element(0)], half_broken),
        (&[element(1)], flat),
        (&[element(2)], flat),
        (&[element(3)], huge),
        (&inner, huge),
    ]);
    assert_eq!(
        issues,
        [
            not_finite(LookField::Skew),
            not_finite(LookField::Rotate),
            collapsed(&[element(1)]),
            collapsed(&[element(2)]),
            collapsed(&[element(3)]),
        ]
    );
    assert_eq!(items.len(), 3, "範囲を持つ項だけが消える");
    assert_put(&items[0], &[((0.0, 0.0), (4.0, 6.0))]);
    assert_blank(&items[1], &s.plan.items[1]);
    assert_blank(&items[2], &s.plan.items[3]);
}

/// 平らに並んだ 1 枚だけの入れ子: 中の値を先に、置いた行の値を、置いた面の外形の真ん中を中心に後で掛ける。
#[test]
fn lone_picture_of_a_flat_part_takes_the_inner_value_first() {
    let s = still("element0,overlay,a.png,0,0\nelement1,overlay,5,20,30\n");
    let outer = Look {
        translate: (1.0, 0.0),
        opacity: 0.5,
        ..scaled(2.0, 1.0)
    };
    let inner = Look {
        opacity: 0.25,
        ..turned(90.0)
    };
    let (items, _) = s.apply(&[
        (&[element(1)], outer),
        (&[element(1), placed(5), element(0)], inner),
    ]);
    assert_eq!(items.len(), 2);
    assert_put(
        &items[1],
        &[
            ((0.0, 0.0), (29.0, 31.0)),
            ((6.0, 0.0), (29.0, 37.0)),
            ((0.0, 2.0), (25.0, 31.0)),
        ],
    );
    assert_eq!(opacity(&items[1]), 0.125);
}

/// まとめの中の項はまとめの左上からの座標で回り、置いた行の値はまとめの項だけに 1 度載る。
#[test]
fn items_inside_a_group_turn_in_the_group_coordinates() {
    let s = still("element0,overlay,a.png,0,0\nelement1,overlay,8,20,30,--scaling,36,10\n");
    let (items, _) = s.apply(&[
        (
            &[element(1)],
            Look {
                opacity: 0.5,
                ..scaled(-1.0, 1.0)
            },
        ),
        (&[element(1), placed(8), element(1)], turned(180.0)),
    ]);
    let plain = &s.plan.items;
    assert_eq!(plain.len(), 5, "絵・まとめ・絵・絵・閉じ");
    assert_eq!(items.len(), 5);
    assert_put(&items[1], &[((0.0, 0.0), (56.0, 30.0))]);
    assert_eq!(opacity(&items[1]), 0.5);
    assert_eq!(items[2], plain[2]);
    // 置いた面 5 の範囲は (10, 20) から 8×5、絵は (12, 23)。
    assert_put(&items[3], &[((0.0, 0.0), (16.0, 22.0))]);
    assert_eq!(opacity(&items[3]), 1.0);
    assert_eq!(items[4], plain[4]);
}

/// まとめの中のまとめも、その中の項も、すぐ外のまとめの左上からの座標で回る。
#[test]
fn group_inside_a_group_turns_in_the_outer_group_coordinates() {
    let s = still("element0,overlay,a.png,0,0\nelement1,overlay,12,20,30,--scaling,36,10\n");
    let group = [element(1), placed(12), element(1)];
    let inner = [element(1), placed(12), element(1), placed(6), element(1)];
    let (items, _) = s.apply(&[(&group, turned(180.0)), (&inner, turned(180.0))]);
    assert_put(&items[3], &[((0.0, 0.0), (12.0, 13.0))]);
    assert_put(&items[5], &[((0.0, 0.0), (9.0, 9.0))]);
}

/// element は静的な値の後の大きさ、サーフェスは外形、まとまりは今描いている絵を囲む矩形。
#[test]
fn size_is_the_drawn_rect_the_outline_or_the_enclosing_rect() {
    let mut pattern = PatternState::default();
    pattern.set(3, frame(9, -7, 1));
    pattern.set(4, frame(5, 60, 70));
    let s = scene(
        "element0,overlay,b.png,1,2\nelement1,overlay,b.png,3,5,--scaling,-200%,300%\n\
         element2,overlay,5,40,50\nelement3,asis,6,4,4\nelement4,overlay,6,4,4,--scaling,50,7\n\
         element5,overlay,missing.png,0,0\n\
         animation3.interval,random,2\nanimation3.pattern0,overlay,9,0,0,0\n\
         animation4.interval,random,2\nanimation4.pattern0,overlay,5,0,0,0\n",
        &[],
        &pattern,
    );
    let extent = s.plan.extent;
    let part = [PathStep::Animation(3), placed(9)];
    let below = |tail: &[PathStep]| [&part[..], tail].concat();
    type Row<'a> = (&'a [PathStep], Option<(u32, u32)>);
    let table: [Row; 13] = [
        (&[], Some((extent.w, extent.h))),
        (&[element(0)], Some((10, 4))),
        (&[element(1)], Some((20, 12))),
        (&[element(2)], Some((8, 5))),
        (&[element(2), placed(5), element(0)], Some((6, 2))),
        (&[element(3)], Some((9, 9))),
        (&[element(4)], Some((50, 7))),
        (&[element(4), placed(6)], Some((9, 9))),
        (&[element(5)], None),
        // 裏返した面 5 の絵は (10, 26) から 12×4。もう 1 枚は (1, 0) から 6×2。
        (&part[..1], Some((21, 30))),
        (&part, Some((22, 30))),
        (&below(&[element(1)]), Some((16, 10))),
        (&[PathStep::Animation(4)], Some((6, 2))),
    ];
    for (steps, size) in table {
        assert_eq!(s.size(steps), size, "{steps:?}");
    }
}

/// 値を引く表は、差し込んだ側を挟む道筋も `find` と同じ対象に届く。
#[test]
fn every_drawn_picture_is_reached_by_its_path() {
    let s = scene(
        "element0,overlay,a.png,0,0\nelement0,overlay,film.apng,1,1\nelement1,overlay,8,3,3\n\
         animation1.interval,bind\nanimation1.pattern0,insert,2\nanimation1.pattern1,overlay,5,0,0,0\n\
         animation2.interval,bind\nanimation2.pattern0,insert,3\nanimation2.pattern1,overlay,6,0,0,0\n\
         animation3.interval,bind\nanimation3.pattern0,overlay,5,0,4,4\n\
         animation3.pattern1,overlay,5,0,8,8\n",
        &[1, 2, 3],
        &PatternState::default(),
    );
    let mut scratch = LookScratch::default();
    scratch.measure(&s.plan, &s.atlas);
    let pictures: Vec<_> = s.plan.pictures().collect();
    assert!(pictures.contains(&path(&[PathStep::Animation(3), placed(5), element(0)])));
    for picture in pictures {
        let found = scratch.find(&s.plan, &picture);
        assert_eq!(found, s.plan.find(&picture), "{picture:?}");
        assert!(found.is_some());
        assert!(s.plan.size_of(&s.atlas, &picture).is_some(), "{picture:?}");
    }
    let film = s.atlas.resolve(SetId(0), FILM).expect("焼いてある");
    let original = s.atlas.entry(film).original;
    assert_eq!(
        s.size(&[PathStep::Element { number: 0, nth: 1 }]),
        Some((original.w, original.h))
    );
}
