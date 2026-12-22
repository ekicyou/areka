//! 画像と動く絵の行の大きさと不透明度が、計画の項に載ること。

use std::collections::HashMap;

use areka_emo_atlas::{
    AtlasEntry, AtlasKey, AtlasTable, ElementId, PictureKind, Placement, Point, Rect, SetId, Size,
};
use areka_parsers::shell::{BLEND_ELEMENT_WORDS, D2D_ELEMENT_WORDS};

use super::Fit;
use super::tests::{fit, shell, world_of};
use crate::bind::BindSet;
use crate::draw_plan::{IRect, Mix, PlanItem, mix_of};
use crate::log_capture::capture_logs;
use crate::method::{ComposeMethod, CompositeRule};
use crate::nesting::ElementKind;
use crate::normalized::Transform;
use crate::origin::OriginId;
use crate::pattern::{PatternFrame, PatternState};
use crate::plan::{BlitOp, Extent};
use crate::plan_cap::cap_pixels;
use crate::plan_test_support::{errors, frame, page_1px, plan_of};
use crate::world::EmoWorld;

fn items(
    world: &EmoWorld,
    atlas: &AtlasTable,
    surface: u32,
    binds: &BindSet,
    pattern: &PatternState,
) -> Vec<PlanItem> {
    plan_of(world, atlas, surface, binds, pattern)
        .expect("計画を組める")
        .items
}

fn still(world: &EmoWorld, atlas: &AtlasTable, surface: u32) -> Vec<PlanItem> {
    let (binds, pattern) = (BindSet::default(), PatternState::default());
    items(world, atlas, surface, &binds, &pattern)
}

/// `SOURCE_OVER` で (x, y) に置いた絵の項。
fn image(element: ElementId, fit: Option<Fit>, opacity: f32, (x, y): (i64, i64)) -> PlanItem {
    PlanItem::Image {
        element,
        fit,
        transform: Transform::translate(x, y),
        opacity,
        mix: Mix::SOURCE_OVER,
        range: None,
    }
}

/// 絵の項の、位置を除いた中身（まとめと塗りの項があれば落とす）。
fn looks(items: &[PlanItem]) -> Vec<(ElementId, Option<Fit>, f32, Mix)> {
    items
        .iter()
        .map(|item| match *item {
            PlanItem::Image {
                element,
                fit,
                opacity,
                mix,
                ..
            } => (element, fit, opacity, mix),
            ref other => panic!("絵の項だけのはず: {other:?}"),
        })
        .collect()
}

const FLIP_X: (bool, bool) = (true, false);
const KEEP: (bool, bool) = (false, false);

#[test]
fn rows_and_import_of_one_picture_keep_their_own_values() {
    let text = "surface0\n{\n\
                element0,overlay,p.png,0,0,--scaling,-200%,50%\n\
                element1,overlay,p.png,5,6,--alpha,51\n\
                element2,overlay,p.png,1,2,--alpha,0,--scaling,15,20\n\
                element3,overlay,p.png,3,4\n\
                animation0.interval,always\nanimation0.pattern0,import,p.png,0,7,8\n}\n";
    let (world, atlas) = world_of(text);
    let p = atlas.resolve(SetId(0), "p.png").expect("焼いてある");
    assert_eq!(
        still(&world, &atlas, 0),
        [
            image(p, fit((30, 20), (60, 10), FLIP_X), 1.0, (0, 0)),
            image(p, None, 0.2, (5, 6)),
            image(p, fit((30, 20), (15, 20), KEEP), 0.0, (1, 2)),
            image(p, None, 1.0, (3, 4)),
            image(p, None, 1.0, (7, 8)),
        ]
    );
}

/// 描ける語のどれでも 1 項のままで、値と重ね方の両方を持つ。`replace` の範囲は描く大きさ。
#[test]
fn every_drawable_word_keeps_one_item_with_its_values() {
    let fitted = fit((30, 20), (60, 10), FLIP_X);
    let words = ["overlay", "overlayfast", "replace", "interpolate", "reduce"];
    let words = words.iter().chain(BLEND_ELEMENT_WORDS);
    for word in words.chain(D2D_ELEMENT_WORDS).chain(&["asis"]) {
        let method = ComposeMethod::from_name(word);
        let Some(mix) = mix_of(&method) else {
            continue;
        };
        for (alpha, opacity) in [(0, 0.0), (51, 0.2)] {
            let row = format!("{word},p.png,5,-6,--scaling,-200%,50%,--alpha,{alpha}");
            let (world, atlas) = world_of(&shell(&[(0, &["overlay,b.png,0,0", &row])]));
            let items = still(&world, &atlas, 0);
            assert_eq!(items.len(), 2, "{word}");
            let picture = match method {
                ComposeMethod::Asis => atlas.resolve_asis(SetId(0), "p.png"),
                _ => atlas.resolve(SetId(0), "p.png"),
            };
            let picture = picture.expect("焼いてある");
            assert_eq!(looks(&items)[1], (picture, fitted, opacity, mix), "{word}");
            let PlanItem::Image { range, .. } = items[1] else {
                unreachable!("looks が絵の項と確かめた");
            };
            let drawn = IRect {
                x: 5,
                y: -6,
                w: 60,
                h: 10,
            };
            let copies = mix == Mix::Composite(CompositeRule::BoundedSourceCopy);
            assert_eq!(range, copies.then_some(drawn), "{word}");
        }
    }
}

#[test]
fn every_film_frame_carries_the_row_values() {
    let row = "overlay,film.apng,5,6,--scaling,-15,40,--alpha,51";
    let (world, atlas) = world_of(&shell(&[(0, &[row])]));
    let ElementKind::Film(film) = world.surface(0).expect("面 0").elements[0].kind else {
        panic!("動く絵の行のはず");
    };
    let frames = world.film_sheet(film).expect("コマの表").frames.clone();
    assert_eq!(frames.len(), 2);
    let fitted = fit((30, 20), (15, 40), FLIP_X);
    for picture in frames {
        let mut pattern = PatternState::default();
        pattern.set_film(film, picture);
        assert_eq!(
            items(&world, &atlas, 0, &BindSet::default(), &pattern),
            [image(ElementId(picture), fitted, 0.2, (5, 6))]
        );
    }
}

/// コマ・着せ替え・`base` の置き換え・値の無い入れ子として使っても、単独の表示と同じ値を持つ。
#[test]
fn a_surface_used_elsewhere_keeps_its_row_values() {
    let text = "surface0\n{\nelement0,overlay,b.png,0,0\n\
                animation1.interval,bind\nanimation1.pattern0,overlay,10,0,3,4\n}\n\
                surface20\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,10,3,4\n}\n\
                surface10\n{\nelement0,overlay,s.png,0,0\n\
                element1,overlay,p.png,1,2,--scaling,-200%,50%,--alpha,51\n\
                element2,overlay,film.apng,3,4,--scaling,15,20,--alpha,102\n}\n";
    let (world, atlas) = world_of(text);
    let alone = looks(&still(&world, &atlas, 10));
    assert_eq!(alone.len(), 3);
    assert_eq!(
        (alone[1].1, alone[1].2),
        (fit((30, 20), (60, 10), FLIP_X), 0.2)
    );
    assert_eq!(
        (alone[2].1, alone[2].2),
        (fit((30, 20), (15, 20), KEEP), 0.4)
    );

    let none = BindSet::default();
    let with_frame = |method| {
        let mut pattern = PatternState::default();
        let placed = PatternFrame {
            method,
            ..frame(10, 3, 4)
        };
        pattern.set(7, placed);
        looks(&items(&world, &atlas, 0, &none, &pattern))
    };
    assert_eq!(with_frame(ComposeMethod::Overlay)[1..], alone, "コマ");
    assert_eq!(with_frame(ComposeMethod::Base), alone, "base");
    let (dressed, rest) = (BindSet::from_ids([1]), PatternState::default());
    let dressed = looks(&items(&world, &atlas, 0, &dressed, &rest));
    assert_eq!(dressed[1..], alone, "着せ替え");
    assert_eq!(looks(&still(&world, &atlas, 20))[1..], alone, "入れ子");
}

/// 外形 10×10 で重ねてよいのは 6,400 画素。4×4 の絵 70 枚は元の大きさなら収まり、10×10 に広げると頭の
/// 63 枚で切れる。10×10 の絵 99 枚は元の大きさなら切れ、4×4 に縮めると収まる。
#[test]
fn pixel_limit_counts_the_drawn_size() {
    let plan = |row: &str, count: usize| {
        let rows = std::iter::once("overlay,b.png,0,0").chain(std::iter::repeat_n(row, count));
        let rows: Vec<&str> = rows.collect();
        let (world, atlas) = world_of(&shell(&[(0, &rows)]));
        let mut drawn = 0;
        let logs = capture_logs(|| drawn = still(&world, &atlas, 0).len());
        (drawn, errors(&logs, "重ねる画素"))
    };
    assert_eq!(plan("overlay,s.png,0,0", 70), (71, 0));
    assert_eq!(plan("overlay,s.png,0,0,--scaling,10,10", 70), (64, 1));
    assert_eq!(plan("overlay,b.png,0,0", 99), (64, 1));
    assert_eq!(plan("overlay,b.png,0,0,--scaling,4,4", 99), (100, 0));
}

/// 縁を切り詰めた絵は、切り詰めた後の置き場を広げ・裏返した矩形で数える。10×10 の絵の右端の 2×2 は、
/// 横 2 倍で左右に裏返すと左端の 4×2 に来る。
#[test]
fn pixel_limit_maps_the_trimmed_placement() {
    let key = AtlasKey {
        set: SetId(0),
        rel_path: "e.png".into(),
        kind: PictureKind::Normal,
    };
    let entry = AtlasEntry {
        original: Size { w: 10, h: 10 },
        placement: Some(Placement {
            page: 0,
            uv_rect: Rect {
                x: 0,
                y: 0,
                w: 2,
                h: 2,
            },
            trim_offset: Point { x: 8, y: 0 },
        }),
    };
    let atlas = AtlasTable::new(vec![key], vec![entry], vec![page_1px(0, 0, 0, 255)]);
    let op = BlitOp {
        element: ElementId(0),
        fit: fit((10, 10), (20, 10), FLIP_X),
        transform: Transform::identity(),
        opacity: 1.0,
        method: ComposeMethod::Overlay,
        origin: OriginId(0),
    };
    let mut ops = vec![op; 100];
    let extent = Extent { w: 4, h: 2 };
    assert_eq!(
        cap_pixels(
            &mut ops,
            &[],
            &mut Vec::new(),
            extent,
            &atlas,
            &HashMap::new()
        ),
        36
    );
}

/// 面 0 の 10×10 の絵の上に行 `row` で面 1 を置いた計画の、絵の枚数と上限の記録の数。面 1 は行 `child` を
/// `count` 個持ち、面 2 は面 1 を横も縦も 2 倍で置く。
fn nested_pixels(row: &str, child: &str, count: usize) -> (usize, usize) {
    let rows = vec![child; count];
    let (world, atlas) = world_of(&shell(&[
        (0, &["overlay,b.png,0,0", row]),
        (1, &rows),
        (2, &["overlay,1,0,0,--scaling,200%,200%"]),
    ]));
    let mut drawn = 0;
    let logs = capture_logs(|| {
        let items = still(&world, &atlas, 0);
        let pictures = items.iter();
        drawn = pictures
            .filter(|item| matches!(item, PlanItem::Image { .. }))
            .count();
    });
    (drawn, errors(&logs, "重ねる画素"))
}

/// 入れ子の中の絵は、入れ子の大きさを段ごとに掛けた矩形で数える。
#[test]
fn pixel_limit_counts_nested_pictures_at_the_drawn_size() {
    let small = "overlay,s.png,0,0";
    assert_eq!(nested_pixels("overlay,1,0,0", small, 70), (71, 0));
    assert_eq!(
        nested_pixels("overlay,1,0,0,--alpha,51", small, 70),
        (71, 0)
    );
    let fitted = "overlay,1,0,0,--scaling,10,10";
    assert_eq!(nested_pixels(fitted, small, 70), (64, 1));
    let shrunk = "overlay,1,0,0,--scaling,4,4";
    assert_eq!(nested_pixels(shrunk, "overlay,b.png,0,0", 99), (100, 0));

    // 1 段の 2 倍（8×8）なら 70 枚とも収まり、2 段の 4 倍（16×16・外形も 16×16）は 63 枚で切れる。
    assert_eq!(nested_pixels("overlay,2,0,0", small, 70), (71, 0));
    let doubled = "overlay,2,0,0,--scaling,200%,200%";
    assert_eq!(nested_pixels(doubled, small, 70), (64, 1));
}

/// 広げる中心は入れ子の左上。面 1 の -2〜2 に在る絵は、2 倍で x=1 に置くと -3〜5（外形の中は 5×8）、左右に
/// 裏返すと 1〜9（8×8）に来る。
#[test]
fn pixel_limit_scales_nested_pictures_around_the_placed_corner() {
    let child = "overlay,s.png,-2,0";
    let count = |scaling| nested_pixels(&format!("overlay,1,1,0,--scaling,{scaling}"), child, 160);
    assert_eq!(count("200%,200%"), (158, 1));
    assert_eq!(count("-200%,200%"), (99, 1));
}

/// 入れ子の大きさは、入れ子を閉じた後の絵の数えに残らない。
#[test]
fn pixel_limit_ends_nested_scaling_with_the_nested_surface() {
    let mut rows = vec!["overlay,b.png,0,0", "overlay,1,0,0,--scaling,10,10"];
    rows.extend(["overlay,s.png,0,0"; 70]);
    let (world, atlas) = world_of(&shell(&[(0, &rows), (1, &["overlay,s.png,0,0"])]));
    // 10×10 の絵・まとめの開き・中の絵・閉じ・4×4 の絵 70 枚。
    assert_eq!(still(&world, &atlas, 0).len(), 74);
}
