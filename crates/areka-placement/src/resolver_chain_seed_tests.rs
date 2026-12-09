//! 連なりの出発点（`ChainSeed`）から 1 スコープを足す `resolve_placement_from` の檻。
//!
//! 作業領域は `0..2880 × 0..1704`。足すスコープの窓は 300×400。

use super::resolve_test_support::{cfg_of, input, scope_cfg};
use super::*;
use crate::config::Alignment;
use crate::default_pos::DesktopAreas;
use crate::shared_test_support::MEASURE_DPI;

const WA: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 2880,
    bottom: 1704,
};

const SIZE: SizePx = SizePx { w: 300, h: 400 };

fn at(x: i32, y: i32) -> PointPx {
    PointPx { x, y }
}

fn add(scope: usize, seed: ChainSeed) -> PointPx {
    resolve_placement_from(
        &cfg_of(vec![]),
        WA,
        &[input(scope, 300, 400)],
        MEASURE_DPI,
        seed,
    )[0]
    .char_pos
}

/// {0,1,3} に 5 を足すと、直前に窓のある 3 の左隣に下端で置く（間の 4 は窓が無い）。
#[test]
fn added_scope_sits_left_of_the_nearest_lower_window() {
    let windows = [
        (0, Anchor::Bottom, at(2240, 864), SIZE),
        (1, Anchor::Bottom, at(1600, 864), SIZE),
        (3, Anchor::Bottom, at(1000, 1000), SIZE),
    ];
    let seed = ChainSeed::before(5, windows, &DesktopAreas::single(WA));
    assert_eq!(add(5, seed), at(1000 - 300, 1704 - 400));
}

/// {0,1,3,5} に 8 を足すと 5 の左隣。上の番号の窓は出発点に入らない。
#[test]
fn added_scope_ignores_higher_scopes_and_follows_five() {
    let windows = [
        (9, Anchor::Bottom, at(100, 864), SIZE),
        (5, Anchor::Bottom, at(700, 864), SIZE),
        (0, Anchor::Bottom, at(2240, 864), SIZE),
        (3, Anchor::Bottom, at(1000, 864), SIZE),
        (1, Anchor::Bottom, at(1600, 864), SIZE),
    ];
    let seed = ChainSeed::before(8, windows, &DesktopAreas::single(WA));
    assert_eq!(add(8, seed), at(700 - 300, 1704 - 400));
}

/// 隠れた窓（面 -1 の窓）も席の窓の列に居る限り「1 つ前」になる。出発点は見えているかを
/// 問わないので、隠れた 3 の今の位置の左隣に置く。
#[test]
fn hidden_window_is_still_the_one_before() {
    let hidden_three = (3, Anchor::Bottom, at(1200, 864), SIZE);
    let windows = [
        (0, Anchor::Bottom, at(2240, 864), SIZE),
        (1, Anchor::Bottom, at(1600, 864), SIZE),
        hidden_three,
    ];
    assert_eq!(
        add(5, ChainSeed::before(5, windows, &DesktopAreas::single(WA))),
        at(1200 - 300, 1304)
    );
}

/// 左右の辺のスコープは横の連なりを進めず、同じ辺の直前の窓から縦に連ねる。
#[test]
fn edge_scopes_keep_their_own_vertical_chain() {
    let windows = [
        (0, Anchor::Bottom, at(2240, 864), SIZE),
        (1, Anchor::Right, at(2580, 1304), SIZE),
        (3, Anchor::Left, at(0, 1304), SIZE),
    ];
    let seed = ChainSeed::before(5, windows, &DesktopAreas::single(WA));
    assert_eq!(
        seed,
        ChainSeed {
            prev_x: Some(2240),
            prev_bottom: Some(1304 + SIZE.h),
            prev_left_y: Some(1304),
            prev_right_y: Some(1304),
            prev_area: Some(WA),
            prev_positioned: false,
        }
    );
    assert_eq!(add(5, seed), at(2240 - 300, 1304));

    let right = cfg_of(vec![(
        5,
        scope_cfg(Alignment::Seam("right".into()), None, None),
    )]);
    let out = resolve_placement_from(&right, WA, &[input(5, 300, 400)], MEASURE_DPI, seed);
    assert_eq!(out[0].char_pos, at(2580, 1304 - 400));
}

/// 窓が 1 つも無い出発点（既定）は今の起動の解きと同じ。
#[test]
fn default_seed_matches_boot_placement() {
    let cfg = cfg_of(vec![(1, scope_cfg(Alignment::Bottom, Some(20), None))]);
    let scopes = [input(0, 640, 840), input(1, 300, 400), input(3, 300, 400)];
    assert_eq!(
        resolve_placement_from(&cfg, WA, &scopes, MEASURE_DPI, ChainSeed::default()),
        resolve_placement(&cfg, WA, &scopes, MEASURE_DPI)
    );
    assert_eq!(
        ChainSeed::before(
            0,
            [(0, Anchor::Bottom, at(1, 2), SIZE)],
            &DesktopAreas::single(WA)
        ),
        ChainSeed::default()
    );
}

/// 出発点は前に置いた窓（揃え方を問わず・番号の大きい方）の下端を持ち、Free で Y の無いスコープが
/// その下端にそろう。
#[test]
fn seed_holds_the_previous_window_bottom_and_free_aligns_to_it() {
    let windows = [
        (0, Anchor::Bottom, at(2240, 864), SIZE),
        (1, Anchor::Right, at(2580, 500), SIZE),
    ];
    let seed = ChainSeed::before(2, windows, &DesktopAreas::single(WA));
    assert_eq!(seed.prev_bottom, Some(500 + SIZE.h));

    let free = cfg_of(vec![(2, scope_cfg(Alignment::Free, None, None))]);
    let out = resolve_placement_from(&free, WA, &[input(2, 300, 250)], MEASURE_DPI, seed);
    assert_eq!(out[0].char_pos.y, 500 + SIZE.h - 250);
}
