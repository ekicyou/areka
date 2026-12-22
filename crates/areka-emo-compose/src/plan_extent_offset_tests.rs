//! 外形が element定義の X,Y を数えることと、命令の範囲が外形の内に収まることを固定する。

use std::path::Path;

use areka_emo_atlas::{AnimationFrame, AtlasTable, LoopCount, MemoryDecoder};
use areka_parsers::shell::parse;

use super::*;
use crate::bind::BindSet;
use crate::draw_plan::PlanItem;
use crate::error::ComposeError;
use crate::pattern::PatternState;
use crate::plan_test_support::{
    bake_atlas_sized, bake_films_and_bind, bake_gray, bound_world, insert_film, insert_stills,
    ops_and_extent, plan_of, solid,
};
use crate::world::EmoWorld;

fn world_of(text: &str, atlas: &AtlasTable) -> EmoWorld {
    bound_world(&parse(text), &[], atlas)
}

fn assert_ops_within_extent(
    world: &EmoWorld,
    atlas: &AtlasTable,
    top: u32,
    binds: &BindSet,
) -> Extent {
    let (ops, result) = ops_and_extent(world, atlas, top, binds, &PatternState::default());
    let extent = result.expect("計画が建つ");
    for op in &ops {
        assert!(op.transform.is_translation(), "{op:?}");
        let (x, y) = op.transform.offset();
        let original = atlas.entry(op.element).original;
        assert!(
            (x + i64::from(original.w)).max(0) <= i64::from(extent.w),
            "{op:?}"
        );
        assert!(
            (y + i64::from(original.h)).max(0) <= i64::from(extent.h),
            "{op:?}"
        );
    }
    assert_eq!(compute_extent(world, atlas, top), extent);
    extent
}

fn extent_of(text: &str, atlas: &AtlasTable) -> Extent {
    assert_ops_within_extent(&world_of(text, atlas), atlas, 0, &BindSet::default())
}

#[test]
fn image_with_offset_counts_its_xy() {
    let atlas = bake_gray(&[("b.png", (10, 10)), ("p.png", (30, 20))]);
    let text = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,p.png,5,7\n}\n";
    assert_eq!(extent_of(text, &atlas), Extent { w: 35, h: 27 });
}

#[test]
fn overflow_on_one_axis_only() {
    let atlas = bake_gray(&[
        ("b.png", (10, 10)),
        ("wide.png", (40, 5)),
        ("tall.png", (5, 50)),
    ]);
    let wide = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,wide.png,0,3\n}\n";
    let tall = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,tall.png,2,0\n}\n";
    assert_eq!(extent_of(wide, &atlas), Extent { w: 40, h: 10 });
    assert_eq!(extent_of(tall, &atlas), Extent { w: 10, h: 50 });

    let wide_shifted = wide.replace("wide.png,0,3", "wide.png,3,3");
    let tall_shifted = tall.replace("tall.png,2,0", "tall.png,2,4");
    assert_eq!(extent_of(&wide_shifted, &atlas), Extent { w: 43, h: 10 });
    assert_eq!(extent_of(&tall_shifted, &atlas), Extent { w: 10, h: 54 });
}

#[test]
fn image_inside_base_does_not_widen() {
    let atlas = bake_gray(&[("b.png", (10, 14)), ("s.png", (4, 4))]);
    let text = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,s.png,3,5\n}\n";
    assert_eq!(extent_of(text, &atlas), Extent { w: 10, h: 14 });
}

const NESTED: &str = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,10,20,10\n}\n\
                      surface10\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,s.png,6,4\n}\n";

fn nested_atlas() -> AtlasTable {
    bake_gray(&[("b.png", (10, 10)), ("s.png", (8, 8))])
}

#[test]
fn image_inside_nested_child_counts_every_offset() {
    let atlas = nested_atlas();
    let world = world_of(NESTED, &atlas);
    let child = assert_ops_within_extent(&world, &atlas, 10, &BindSet::default());
    assert_eq!(child, Extent { w: 14, h: 12 });
    assert_eq!(extent_of(NESTED, &atlas), Extent { w: 34, h: 22 });
}

#[test]
fn image_inside_asis_child_and_its_black_fill() {
    let atlas = nested_atlas();
    let text = NESTED.replace("element1,overlay,10,20,10", "element1,asis,10,20,10");
    let world = world_of(&text, &atlas);
    let child = assert_ops_within_extent(&world, &atlas, 10, &BindSet::default());
    assert_eq!(child, Extent { w: 14, h: 12 });
    assert_eq!(extent_of(&text, &atlas), Extent { w: 34, h: 22 });

    let plan = plan_of(
        &world,
        &atlas,
        0,
        &BindSet::default(),
        &PatternState::default(),
    )
    .expect("計画を組める");
    let fills: Vec<_> = plan
        .items
        .iter()
        .filter_map(|item| match item {
            PlanItem::Fill { rect } => Some((rect.x, rect.y, rect.w, rect.h)),
            _ => None,
        })
        .collect();
    assert_eq!(fills, [(20, 10, 14, 12)]);
}

#[test]
fn image_inside_bind_target_surface_ignores_bind_set() {
    let atlas = bake_gray(&[
        ("b.png", (40, 30)),
        ("c.png", (10, 10)),
        ("s.png", (20, 20)),
    ]);
    let text = "surface0\n{\nelement0,overlay,b.png,0,0\n\
                animation1.interval,bind\nanimation1.pattern0,overlay,10,0,5,7\n}\n\
                surface10\n{\nelement0,overlay,c.png,0,0\nelement1,overlay,s.png,30,0\n}\n";
    let world = world_of(text, &atlas);
    for binds in [BindSet::default(), BindSet::from_ids([1])] {
        let got = assert_ops_within_extent(&world, &atlas, 0, &binds);
        assert_eq!(got, Extent { w: 55, h: 30 });
    }
}

#[test]
fn negative_xy_keeps_only_the_part_below_the_origin() {
    let atlas = bake_gray(&[("b.png", (10, 10)), ("p.png", (30, 30))]);
    let alone = "surface0\n{\nelement0,overlay,p.png,-10,-10\n}\n";
    let with_base = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,p.png,-5,-5\n}\n";
    assert_eq!(extent_of(alone, &atlas), Extent { w: 20, h: 20 });
    assert_eq!(extent_of(with_base, &atlas), Extent { w: 25, h: 25 });
}

#[test]
fn everything_off_to_the_upper_left_is_empty() {
    let atlas = bake_gray(&[("p.png", (30, 20))]);
    let world = world_of("surface0\n{\nelement0,overlay,p.png,-50,0\n}\n", &atlas);
    assert_eq!(compute_extent(&world, &atlas, 0), Extent { w: 0, h: 20 });
    let (_, result) = ops_and_extent(
        &world,
        &atlas,
        0,
        &BindSet::default(),
        &PatternState::default(),
    );
    assert_eq!(result, Err(ComposeError::EmptyComposition(0)));
}

#[test]
fn fully_transparent_image_counts_with_its_xy() {
    let atlas = bake_atlas_sized(
        Path::new("shell/master"),
        &[
            ("b.png", (20, 20), Some((64, 64, 64))),
            ("ghost.png", (300, 300), None),
        ],
    );
    let text = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,ghost.png,10,20\n}\n";
    let world = world_of(text, &atlas);
    let (ops, _) = ops_and_extent(
        &world,
        &atlas,
        0,
        &BindSet::default(),
        &PatternState::default(),
    );
    assert_eq!(ops.len(), 1);
    assert_eq!(extent_of(text, &atlas), Extent { w: 310, h: 320 });
}

#[test]
fn unresolved_image_is_not_counted() {
    let atlas = bake_gray(&[("b.png", (10, 10))]);
    let text = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,missing.png,100,100\n}\n";
    assert_eq!(extent_of(text, &atlas), Extent { w: 10, h: 10 });
}

#[test]
fn offset_beyond_the_limit_fails_instead_of_wrapping() {
    let atlas = bake_gray(&[("b.png", (10, 10)), ("p.png", (10, 10))]);
    let text = format!(
        "surface0\n{{\nelement0,overlay,b.png,0,0\nelement1,overlay,p.png,{MAX_EXTENT},0\n}}\n"
    );
    let world = world_of(&text, &atlas);
    let (_, result) = ops_and_extent(
        &world,
        &atlas,
        0,
        &BindSet::default(),
        &PatternState::default(),
    );
    assert_eq!(
        result,
        Err(ComposeError::ExtentTooLarge {
            surface: 0,
            w: MAX_EXTENT + 10,
            h: 10,
        })
    );
}

#[test]
fn film_inside_nested_child_counts_every_offset() {
    let base = Path::new("shell");
    let mut dec = MemoryDecoder::default();
    insert_stills(&mut dec, base, [("b.png", 10, 10)]);
    let frames: Vec<AnimationFrame> = [10, 11]
        .into_iter()
        .map(|c| AnimationFrame {
            image: solid(30, 20, c),
            delay_ms: 100,
        })
        .collect();
    insert_film(
        &mut dec,
        base.join("film.apng"),
        frames,
        LoopCount::Infinite,
    );
    let text = "surface0\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,10,20,10\n}\n\
                surface10\n{\nelement0,overlay,b.png,0,0\nelement1,overlay,film.apng,6,4\n}\n";
    let (world, atlas) =
        bake_films_and_bind(&dec, base, ["b.png", "film.apng"].into_iter(), text, &[]);
    assert_eq!(world.film_sheets().count(), 1);
    assert_eq!(compute_extent(&world, &atlas, 10), Extent { w: 36, h: 24 });
    assert_eq!(compute_extent(&world, &atlas, 0), Extent { w: 56, h: 34 });
}

/// 子の原点より左・上へ出た絵を、走査は 4 辺で答える（覚えから引いた答えも同じ）。切るのは面ごとの外形だけ。
#[test]
fn child_sticking_out_left_and_above_keeps_all_four_sides() {
    let atlas = bake_gray(&[("p.png", (10, 8))]);
    let world = world_of(
        "surface0\n{\nelement0,overlay,10,-1,2\n}\n\
         surface1\n{\nelement0,overlay,10,-1,2\nelement1,overlay,10,20,-30\n}\n\
         surface10\n{\nelement0,overlay,p.png,-4,-7\n}\n",
        &atlas,
    );
    let mut memo = Memo::new();
    let mut sides = |root| {
        walk_extent(
            &mut Scratch::default(),
            &world,
            &atlas,
            root,
            crate::budget::VISIT_BUDGET,
            Some(&mut memo),
        )
    };
    assert_eq!(sides(10), Some([-4, -7, 6, 1]));
    assert_eq!(sides(0), Some([-5, -5, 5, 3]));
    assert_eq!(sides(1), Some([-5, -37, 26, 3]));
    assert_eq!(memo.get(&10), Some(&(2, Some([-4, -7, 6, 1]))));
    assert_eq!(compute_extent(&world, &atlas, 0), Extent { w: 5, h: 3 });
}
