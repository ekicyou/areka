//! 余白の計算のテスト。

use areka_parsers::balloon::{
    BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
};

use super::*;
use crate::writing::WritingMode;

fn region(rect: (i32, i32, i32, i32), image: (u32, u32)) -> TextRegion {
    let (left, top, right, bottom) = rect;
    let model = BalloonModel::new(
        WindowPosition::new(None, None),
        Origin::new(None, None),
        WordWrapPoint::new(None, None),
        ValidRect::new(Some(top), Some(bottom), Some(left), Some(right)),
        Font::new(None, None, FontColor::new(None, None, None)),
        None,
        None,
    );
    TextRegion::resolve(&model, image, WritingMode::HorizontalTb)
}

fn area(rect: (i32, i32, i32, i32), image: (u32, u32), k: f32, moves: bool) -> TextArea {
    let r = region(rect, image);
    let lim = (image.0 as f32, image.1 as f32);
    let clip = (r.right().min(lim.0), r.bottom().min(lim.1));
    text_area(
        &r,
        clip,
        lim,
        (3.0, 5.0),
        &ScaleContract::new(k, None),
        moves,
    )
}

fn margin(left: u32, top: u32, right: u32, bottom: u32) -> Margin {
    Margin {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn no_margin_when_nothing_moves_and_matches_the_plain_formula() {
    for k in [1.0_f32, 1.25, 1.5] {
        let r = region((7, 9, 90, 70), (100, 80));
        let c = ScaleContract::new(k, None);
        let a = area((7, 9, 90, 70), (100, 80), k, false);
        assert_eq!(a.margin, Margin::default());
        assert!(!a.over_limit);
        assert_eq!(
            a.region_size,
            (
                c.physical_extent(ImagePx(90.0 - r.left())),
                c.physical_extent(ImagePx(70.0 - r.top()))
            )
        );
        assert_eq!(
            a.offset,
            (
                c.to_physical(ImagePx(3.0 + r.left())).0,
                c.to_physical(ImagePx(5.0 + r.top())).0
            )
        );
    }
}

#[test]
fn margin_with_scale_one_is_the_distance_to_each_image_edge() {
    let a = area((10, 20, 90, 70), (100, 80), 1.0, true);
    assert_eq!(a.margin, margin(10, 20, 10, 10));
    assert_eq!(a.region_size, (80, 50));
    assert_eq!(a.offset, (13.0, 25.0));
    assert!(!a.over_limit);
}

#[test]
fn left_and_top_margin_floor_so_the_fraction_stays_in_the_offset() {
    let a = area((7, 9, 90, 70), (100, 80), 1.25, true);
    assert_eq!((a.margin.left, a.margin.top), (8, 11));
    assert_eq!(a.offset.0 - a.margin.left as f32, 4.5);
    assert_eq!(a.margin.right, 117 - 104);
    assert_eq!(a.margin.bottom, 89 - 77);
}

#[test]
fn region_at_the_image_edge_has_no_margin_on_that_side() {
    let a = area((0, 0, 100, 80), (100, 80), 1.25, true);
    assert_eq!(a.margin, Margin::default());
    assert!(!a.over_limit);
    let b = area((10, 0, 100, 40), (100, 80), 1.0, true);
    assert_eq!(b.margin, margin(10, 0, 0, 40));
}

#[test]
fn over_the_limit_returns_zero_margin_and_says_so() {
    let a = area((100, 0, 16_300, 100), (16_400, 100), 1.0, true);
    assert_eq!(a.margin, Margin::default());
    assert_eq!(a.region_size, (16_200, 100));
    assert!(a.over_limit);
    let ok = area((100, 0, 16_200, 100), (16_300, 100), 1.0, true);
    assert_eq!(ok.margin, margin(100, 0, 100, 0));
    assert!(!ok.over_limit);
}

#[test]
fn image_smaller_than_the_clip_never_underflows() {
    let r = region((10, 10, 90, 70), (100, 80));
    let a = text_area(
        &r,
        (90.0, 70.0),
        (60.0, 40.0),
        (0.0, 0.0),
        &ScaleContract::new(1.0, None),
        true,
    );
    assert_eq!((a.margin.right, a.margin.bottom), (0, 0));
    assert_eq!((a.margin.left, a.margin.top), (10, 10));
}

fn cell(left: f32, top: f32, right: f32, bottom: f32) -> HitRectPx {
    HitRectPx {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn cell_is_clipped_to_the_region_then_shifted_by_the_margin() {
    let m = margin(10, 20, 0, 0);
    assert_eq!(
        clip_shift(cell(-5.0, -5.0, 30.0, 10.0), (80, 50), &m),
        Some(cell(10.0, 20.0, 40.0, 30.0))
    );
    assert_eq!(
        clip_shift(cell(70.0, 40.0, 200.0, 90.0), (80, 50), &m),
        Some(cell(80.0, 60.0, 90.0, 70.0))
    );
    assert_eq!(
        clip_shift(cell(2.5, 3.5, 4.5, 6.5), (80, 50), &m),
        Some(cell(12.5, 23.5, 14.5, 26.5))
    );
}

#[test]
fn cell_outside_the_region_disappears() {
    let m = margin(10, 20, 0, 0);
    assert_eq!(clip_shift(cell(-9.0, 0.0, -1.0, 10.0), (80, 50), &m), None);
    assert_eq!(clip_shift(cell(80.0, 0.0, 90.0, 10.0), (80, 50), &m), None);
}
