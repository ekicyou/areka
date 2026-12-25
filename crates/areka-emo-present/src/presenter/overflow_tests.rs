use wintf::ecs::{GlobalArrangement, calculate_surface_size_from_global_arrangement};

use super::*;
use crate::mount::logical_arrangement;

fn k(num: u32, den: u32) -> ScaleRatio {
    ScaleRatio::new(num, den).unwrap()
}

fn tag(x: f64, y: f64) -> TagScale {
    TagScale::from_percent(x, y).unwrap()
}

fn margin(left: u32, top: u32, right: u32, bottom: u32) -> OverflowMargin {
    OverflowMargin {
        left,
        top,
        right,
        bottom,
    }
}

fn insets(left: i32, top: i32, right: i32, bottom: i32) -> InsetsPx {
    InsetsPx {
        left,
        top,
        right,
        bottom,
    }
}

fn used(requested: OverflowMargin, native: (u32, u32), k: ScaleRatio) -> OverflowMargin {
    let (used, px) = fit(requested, native, k, TagScale::ONE);
    assert_eq!(px, TagScale::ONE.screen_insets(k, used));
    used
}

#[test]
fn a_zero_margin_stays_zero_for_any_outline() {
    for native in [(0, 0), (100, 200), (u32::MAX, u32::MAX)] {
        assert_eq!(
            fit(OverflowMargin::default(), native, k(5, 4), tag(-150.0, 0.0)),
            (OverflowMargin::default(), InsetsPx::default())
        );
    }
}

#[test]
fn each_side_is_capped_at_the_longer_outline_side() {
    let requested = margin(301, 300, 299, u32::MAX);
    let capped = margin(300, 300, 299, 300);
    assert_eq!(used(requested, (100, 300), ScaleRatio::ONE), capped);
    assert_eq!(used(requested, (300, 100), ScaleRatio::ONE), capped);
}

/// 50% では物理の側に余裕があるので、原寸の上限だけが効く。
#[test]
fn the_native_extent_and_area_limits_hold_at_the_border() {
    for ratio in [ScaleRatio::ONE, k(1, 2)] {
        for (asked, kept) in [(6383, 6383), (6384, 6384), (6385, 6384)] {
            assert_eq!(
                used(margin(asked, 0, 0, 0), (10_000, 100), ratio),
                margin(kept, 0, 0, 0)
            );
        }
        for (asked, kept) in [(3095, 3095), (3096, 3096), (3097, 3096)] {
            assert_eq!(
                used(margin(0, 0, 0, asked), (8192, 1000), ratio),
                margin(0, 0, 0, kept)
            );
        }
    }
}

#[test]
fn the_physical_extent_and_area_limits_hold_at_the_border() {
    for (asked, kept) in [(191, 191), (192, 192), (193, 192)] {
        assert_eq!(
            used(margin(0, 0, asked, 0), (8000, 100), k(2, 1)),
            margin(0, 0, kept, 0)
        );
    }
    for (asked, kept) in [(1547, 1547), (1548, 1548), (1549, 1548)] {
        assert_eq!(
            used(margin(0, asked, 0, 0), (4096, 500), k(2, 1)),
            margin(0, kept, 0, 0)
        );
    }
}

/// 9001 × 1.25 = 11251.25。描画面は 11252、窓は 11251 で、余白 4106（物理 5133）は描画面でだけ越える。
#[test]
fn the_outline_is_counted_by_the_surface_size_not_by_the_window_size() {
    assert_eq!(
        used(margin(4106, 0, 0, 0), (9001, 10), k(5, 4)),
        margin(4105, 0, 0, 0)
    );
}

#[test]
fn unequal_sides_shrink_by_one_ratio() {
    assert_eq!(
        used(margin(4000, 100, 8000, 50), (10_000, 100), ScaleRatio::ONE),
        margin(2128, 53, 4256, 26)
    );
}

#[test]
fn an_outline_alone_over_the_limit_gets_no_margin() {
    let requested = margin(0, 10, 0, 10);
    assert_eq!(used(requested, (8192, 10), k(2, 1)), requested);
    for (native, ratio) in [
        ((8193, 10), k(2, 1)),
        ((8193, 4096), ScaleRatio::ONE),
        ((16_385, 1), k(1, 2)),
        ((u32::MAX, u32::MAX), k(4000, 1)),
    ] {
        assert_eq!(
            fit(requested, native, ratio, TagScale::ONE),
            (OverflowMargin::default(), InsetsPx::default()),
            "{native:?}"
        );
    }
}

#[test]
fn each_width_is_rounded_like_the_window_size() {
    let m = margin(1, 2, 3, 10);
    for (ratio, px) in [
        (ScaleRatio::ONE, insets(1, 2, 3, 10)),
        (k(5, 4), insets(1, 3, 4, 13)),
        (k(3, 2), insets(2, 3, 5, 15)),
        (k(2, 1), insets(2, 4, 6, 20)),
    ] {
        assert_eq!(fit(m, (100, 100), ratio, TagScale::ONE), (m, px));
    }
}

#[test]
fn a_negative_axis_swaps_its_two_sides() {
    let m = margin(1, 2, 3, 10);
    for (t, px) in [
        (tag(-100.0, 200.0), insets(3, 4, 1, 20)),
        (tag(100.0, -200.0), insets(1, 20, 3, 4)),
        (tag(-100.0, -200.0), insets(3, 20, 1, 4)),
    ] {
        assert_eq!(fit(m, (100, 100), ScaleRatio::ONE, t), (m, px));
    }
}

#[test]
fn a_zero_axis_and_a_zero_side_have_no_width() {
    let m = margin(1, 2, 3, 0);
    for (t, px) in [
        (tag(0.0, 100.0), insets(0, 2, 0, 0)),
        (tag(-100.0, 0.0), insets(3, 0, 1, 0)),
        (tag(1.0, 1.0), insets(1, 1, 1, 0)),
    ] {
        assert_eq!(fit(m, (100, 100), ScaleRatio::ONE, t), (m, px));
    }
}

#[test]
fn the_revealed_width_is_the_rounded_one_in_the_direction_of_the_picture() {
    let m = margin(5, 4, 6, 3);
    let tiny = tag(1e-50, 100.0);
    for (ratio, t, m, want) in [
        (k(5, 4), TagScale::ONE, m, [4.8, 4.0, 6.4, 3.2]),
        (k(5, 4), tag(-100.0, -100.0), m, [4.8, 4.0, 6.4, 3.2]),
        (k(1, 1), tag(0.0, 125.0), m, [0.0, 4.0, 0.0, 3.2]),
        (k(1, 1), tiny, m, [0.0, 4.0, 0.0, 3.0]),
        (k(7, 6), tag(-130.0, 90.0), margin(0, 0, 0, 0), [0.0; 4]),
    ] {
        assert_eq!(t.revealed(ratio, m), want, "{ratio:?} {t:?} {m:?}");
    }
}

/// 答えを、割合を 1 つずつ下げる総当たりと、wintf の描画面の大きさで確かめる。
#[test]
fn the_ratio_is_the_largest_that_fits() {
    let max = u32::MAX;
    for (requested, native, ratio, t) in [
        (
            margin(4000, 100, 8000, 50),
            (10_000, 100),
            k(1, 1),
            tag(100.0, 100.0),
        ),
        (
            margin(max, max, max, max),
            (3001, 2003),
            k(5, 4),
            tag(-100.0, 100.0),
        ),
        (
            margin(777, 2500, 1, 1999),
            (2500, 1801),
            k(3, 2),
            tag(130.0, -170.0),
        ),
        (
            margin(900, 0, 333, 5),
            (5003, 71),
            k(7, 6),
            tag(250.0, 90.0),
        ),
        (
            margin(3274, 8269, 6773, 7945),
            (4987, 3334),
            k(1, 1),
            tag(100.0, 100.0),
        ),
    ] {
        let global = GlobalArrangement::default() * logical_arrangement(native, ratio, t);
        let physical = calculate_surface_size_from_global_arrangement(&global).unwrap();
        let within = |w: u64, h: u64| w <= 16_384 && h <= 16_384 && w * h <= 1 << 25;
        let longer = native.0.max(native.1);
        let at = |n: u64| requested.map(|v| (u64::from(v.min(longer)) * n / 65_536) as u32);
        let n = (0..=65_536)
            .rev()
            .find(|&n| {
                let m = at(n);
                let px = t.screen_insets(ratio, m);
                within(
                    u64::from(native.0) + u64::from(m.left) + u64::from(m.right),
                    u64::from(native.1) + u64::from(m.top) + u64::from(m.bottom),
                ) && within(
                    u64::from(physical.0) + (px.left + px.right) as u64,
                    u64::from(physical.1) + (px.top + px.bottom) as u64,
                )
            })
            .unwrap();
        assert!((1..65_536).contains(&n), "上限で縮む入力であること: {n}");
        assert_eq!(
            fit(requested, native, ratio, t),
            (at(n), t.screen_insets(ratio, at(n)))
        );
    }
}
