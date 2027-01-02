//! 対象ごとの大きさ・切り抜きの座標・見せている矩形のテスト。

use std::path::Path;

use areka_emo_atlas::MemoryDecoder;
use areka_parsers::shell::parse;

use super::*;
use crate::bind::BindSet;
use crate::fit::Fit;
use crate::look::{Crop, Look, LookIssue, Looks};
use crate::look_apply::apply_looks;
use crate::origin::PathStep;
use crate::pattern::PatternState;
use crate::plan_test_support::{
    bake_surfaces, bound_world, empty_plan, frame, insert_stills, plan_of,
};

const STILLS: &[(&str, u32, u32)] = &[("a.png", 8, 6), ("b.png", 10, 4), ("c.png", 6, 2)];

/// 面 5 は外形 8×5 で絵は 1 枚。面 7 は外形 11×5 で、絵が左へ 3・上へ 2 はみ出す。面 8 は面 7 を 2 倍に裏返して置く。
const PARTS: &str = "surface5\n{\nelement0,overlay,c.png,2,3\n}\n\
    surface7\n{\nelement0,overlay,a.png,-3,-2\nelement1,reduce,b.png,1,1\n}\n\
    surface8\n{\nelement0,overlay,c.png,0,0\nelement1,overlay,7,20,30,--scaling,-22,10\n}\n\
    surface9\n{\nelement0,overlay,a.png,-3,-2\nelement1,overlay,b.png,1,1\n}\n";

struct Scene {
    plan: DrawPlan,
    atlas: AtlasTable,
}

fn scene(body: &str, pattern: &PatternState) -> Scene {
    let base = Path::new("shell");
    let mut dec = MemoryDecoder::default();
    insert_stills(&mut dec, base, STILLS.iter().copied());
    let shell = parse(&format!("charset,UTF-8\nsurface0\n{{\n{body}}}\n{PARTS}"));
    let atlas = bake_surfaces(&shell.surfaces, base, &dec).table;
    let world = bound_world(&shell, &[], &atlas);
    let plan = plan_of(&world, &atlas, 0, &BindSet::default(), pattern).expect("計画を組める");
    Scene { plan, atlas }
}

fn still(body: &str) -> Scene {
    scene(body, &PatternState::default())
}

fn element(number: u32) -> PathStep {
    PathStep::Element { number, nth: 0 }
}

fn placed(id: u32) -> PathStep {
    PathStep::Surface { id, nth: 0 }
}

type Row = ((u32, u32), (u32, u32), [i64; 4]);

impl Scene {
    fn facts(&self, steps: &[PathStep]) -> Option<Row> {
        let all = self.plan.picture_facts(&self.atlas);
        let found = all.into_iter().find(|facts| facts.path.steps == steps)?;
        Some((found.size, found.source, found.shown))
    }

    fn cut(&self, path: &PicturePath, [left, top, right, bottom]: [i64; 4]) -> Vec<Seen> {
        let crop = Some(Crop {
            left: left as f32,
            top: top as f32,
            right: right as f32,
            bottom: bottom as f32,
        });
        let look = Look {
            crop,
            ..Look::default()
        };
        let (mut out, mut issues) = (empty_plan(), Vec::<LookIssue>::new());
        apply_looks(
            &self.plan,
            &self.atlas,
            &Looks::from([(path.clone(), look)]),
            &mut out,
            &mut LookScratch::default(),
            &mut issues,
        );
        assert_eq!(issues, []);
        assert_ne!(out.items, self.plan.items);
        seen(&out.items, &self.atlas)
    }
}

/// 描いた物（塗りは `None`、切り抜いた絵は元の絵）と、根の座標で見えている矩形。
type Seen = (Option<ElementId>, [f64; 4]);
type Axes = [(f64, f64); 2];

fn seen(items: &[PlanItem], atlas: &AtlasTable) -> Vec<Seen> {
    let put = |outer: Axes, at: (i64, i64), fit: Option<Fit>| -> Axes {
        let own = fit.map_or([(1.0, 0.0); 2], |fit| fit.axes());
        let at = [at.0 as f64, at.1 as f64];
        std::array::from_fn(|i| {
            let ((outer, moved), (scale, shift)) = (outer[i], own[i]);
            (outer * scale, outer * (at[i] + shift) + moved)
        })
    };
    let within = |axes: Axes, rect: [f64; 4], clip: [f64; 4]| -> [f64; 4] {
        let ends = |i: usize| {
            let (scale, shift) = axes[i];
            let [a, b] = [rect[i], rect[i + 2]].map(|v| v * scale + shift);
            [a.min(b).max(clip[i]), a.max(b).min(clip[i + 2])]
        };
        let ([left, right], [top, bottom]) = (ends(0), ends(1));
        [left, top, right, bottom]
    };
    let whole = |(w, h): (u32, u32)| [0.0, 0.0, f64::from(w), f64::from(h)];
    let everywhere = [f64::MIN, f64::MIN, f64::MAX, f64::MAX];
    let mut layers = vec![([(1.0, 0.0); 2], everywhere)];
    let mut seen = Vec::new();
    for item in items {
        let &(axes, clip) = layers.last().expect("根の層");
        let (what, rect) = match *item {
            PlanItem::GroupEnd => {
                layers.pop();
                continue;
            }
            PlanItem::GroupBegin {
                fit,
                transform,
                range,
                crop,
                ..
            } => {
                assert_eq!(transform.turn, None);
                let inner = put(axes, transform.offset(), fit);
                let cut = match (crop, range) {
                    (Some(c), _) => Some([c.left, c.top, c.right, c.bottom].map(f64::from)),
                    (None, Some(range)) => {
                        Some(whole(fit.map_or((range.w, range.h), |fit| fit.from)))
                    }
                    (None, None) => None,
                };
                let clip = cut.map_or(clip, |cut| within(inner, cut, clip));
                layers.push((inner, clip));
                continue;
            }
            PlanItem::Fill { rect } => {
                let axes = put(axes, (rect.x, rect.y), None);
                (None, within(axes, whole((rect.w, rect.h)), clip))
            }
            PlanItem::Image {
                element,
                fit,
                transform,
                ..
            } => {
                let axes = put(axes, transform.offset(), fit);
                let original = atlas.entry(element).original;
                let rect = within(axes, whole((original.w, original.h)), clip);
                (Some(original_of(atlas, element).0), rect)
            }
        };
        let [left, top, right, bottom] = rect;
        if left < right && top < bottom {
            seen.push((what, rect));
        }
    }
    seen
}

#[track_caller]
fn assert_table(scene: &Scene, table: &[(&[PathStep], Row)]) {
    for &(steps, row) in table {
        assert_eq!(scene.facts(steps), Some(row), "{steps:?}");
    }
}

#[test]
fn statically_cut_picture_counts_in_the_picture_before_cutting() {
    let s = still(
        "element0,overlay,a.png,10,20,--clipping,3,1,7,5\n\
         element1,asis,a.png,10,20,--clipping,3,1,7,5\n\
         element2,overlay,a.png,10,20,--clipping,-2,1,6,60\n\
         element3,overlay,a.png,10,20,--clipping,3,-4,90,5\n",
    );
    assert_table(
        &s,
        &[
            (&[element(0)], ((4, 4), (8, 6), [3, 1, 7, 5])),
            (&[element(1)], ((4, 4), (8, 6), [3, 1, 7, 5])),
            (&[element(2)], ((6, 5), (8, 6), [0, 1, 6, 6])),
            (&[element(3)], ((5, 5), (8, 6), [3, 0, 8, 5])),
        ],
    );
}

#[test]
fn statically_scaled_picture_counts_in_the_unscaled_picture() {
    let s = still(
        "element0,overlay,b.png,3,5\n\
         element1,overlay,b.png,3,5,--scaling,-200%,300%\n\
         element2,overlay,a.png,10,20,--clipping,3,1,9,5,--scaling,-10,12\n",
    );
    assert_table(
        &s,
        &[
            (&[element(0)], ((10, 4), (10, 4), [0, 0, 10, 4])),
            (&[element(1)], ((20, 12), (10, 4), [0, 0, 10, 4])),
            (&[element(2)], ((10, 12), (8, 6), [3, 1, 8, 5])),
        ],
    );
}

#[test]
fn nested_surface_counts_in_its_outline_and_shows_what_sticks_out() {
    let s = still(
        "element0,overlay,5,40,50\n\
         element1,overlay,5,40,50,--scaling,24,10\n\
         element2,overlay,9,40,50\n\
         element3,overlay,7,40,50,--scaling,-22,10\n\
         element4,asis,7,40,50\n\
         element5,replace,7,40,50,--scaling,33,10\n\
         element6,overlay,8,40,50\n\
         element7,asis,7,40,50,--scaling,-22,10\n",
    );
    let out = [-3, -2, 11, 5];
    assert_table(
        &s,
        &[
            (&[element(0)], ((8, 5), (8, 5), [0, 0, 8, 5])),
            (&[element(0), placed(5)], ((8, 5), (8, 5), [0, 0, 8, 5])),
            (
                &[element(0), placed(5), element(0)],
                ((6, 2), (6, 2), [0, 0, 6, 2]),
            ),
            (&[element(1)], ((24, 10), (8, 5), [0, 0, 8, 5])),
            (&[element(1), placed(5)], ((8, 5), (8, 5), [0, 0, 8, 5])),
            (&[element(2)], ((11, 5), (11, 5), out)),
            (&[element(3)], ((22, 10), (11, 5), out)),
            (&[element(3), placed(7)], ((11, 5), (11, 5), out)),
            (&[element(4)], ((11, 5), (11, 5), out)),
            (&[element(5)], ((33, 10), (11, 5), [0, 0, 11, 5])),
            // 裏返した面 7 は (20, 30) から 22×10 で、右へ 6・上へ 4 はみ出す。右の分は外形に入る。
            (&[element(6)], ((48, 40), (48, 40), [0, 0, 48, 40])),
            (
                &[element(6), placed(8), element(1)],
                ((22, 10), (11, 5), out),
            ),
            (&[element(7)], ((22, 10), (11, 5), out)),
            (&[element(7), placed(7)], ((11, 5), (11, 5), out)),
        ],
    );
}

#[test]
fn animation_group_follows_the_pictures_of_the_current_frame() {
    let body = "element0,overlay,a.png,0,0\n\
        animation3.interval,random,2\nanimation3.pattern0,overlay,5,0,0,0\n";
    let group = PathStep::Animation(3);
    for (part, x, y, size) in [(5, 1, 1, (6, 2)), (9, 1, 1, (14, 7)), (8, -7, 1, (48, 40))] {
        let mut pattern = PatternState::default();
        pattern.set(3, frame(part, x, y));
        let s = scene(body, &pattern);
        let (w, h) = (i64::from(size.0), i64::from(size.1));
        assert_table(&s, &[(&[group], (size, size, [0, 0, w, h]))]);
    }
    assert_eq!(still(body).facts(&[group]), None);
}

#[test]
fn every_drawn_picture_is_answered_once_with_the_size_the_values_use() {
    let mut pattern = PatternState::default();
    pattern.set(3, frame(8, 4, 1));
    let s = scene(
        "element0,overlay,a.png,-1,-2\nelement1,asis,7,3,4\n\
         animation3.interval,random,2\nanimation3.pattern0,overlay,5,0,0,0\n",
        &pattern,
    );
    let facts = s.plan.picture_facts(&s.atlas);
    let paths: Vec<_> = facts.iter().map(|facts| facts.path.clone()).collect();
    assert_eq!(paths, s.plan.pictures().collect::<Vec<_>>());
    for facts in &facts {
        let size = s.plan.size_of(&s.atlas, &facts.path);
        assert_eq!(size, Some(facts.size), "{:?}", facts.path);
    }
    // 外形は 14×9。今のコマの面 8 は (4, 1) から 48×40。
    assert_eq!(s.facts(&[]), Some(((14, 9), (14, 9), [-1, -2, 52, 41])));
}

#[test]
fn cutting_at_the_shown_rectangle_hides_nothing() {
    let mut pattern = PatternState::default();
    pattern.set(3, frame(8, 4, 1));
    let s = scene(
        "element0,overlay,a.png,-1,-2\n\
         element1,overlay,a.png,10,20,--clipping,-2,1,6,60,--scaling,-12,10\n\
         element2,overlay,9,40,50\n\
         element3,overlay,7,40,50,--scaling,-22,10\n\
         element4,asis,7,40,50\n\
         element5,replace,7,40,50,--scaling,22,10\n\
         element6,overlay,8,40,50\n\
         animation3.interval,random,2\nanimation3.pattern0,overlay,5,0,0,0\n",
        &pattern,
    );
    let plain = seen(&s.plan.items, &s.atlas);
    let facts = s.plan.picture_facts(&s.atlas);
    for facts in &facts {
        assert_eq!(s.cut(&facts.path, facts.shown), plain, "{:?}", facts.path);
    }

    for number in [2, 3, 4] {
        let part = facts.iter().find(|f| f.path.steps == [element(number)]);
        let part = part.expect("描いている");
        let outline = [0, 0, part.source.0.into(), part.source.1.into()];
        assert_ne!(
            s.cut(&part.path, outline),
            plain,
            "外形で切ると欠ける: {number}"
        );
    }
}
