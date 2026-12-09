//! 収める先を全モニタから選ぶ `resolve_placement_in` の檻。
//!
//! 主の作業領域は `0..1920 × 0..1040`、左のモニタの作業領域は `-1920..0 × 0..900`（主より低い）。

use super::resolve_test_support::{cfg_of, input, scope_cfg};
use super::*;
use crate::config::Alignment;
use crate::default_pos::DesktopAreas;
use crate::follow::MonitorSnapshot;
use crate::shared_test_support::MEASURE_DPI;

const PRIMARY: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};
const LEFT: RectPx = RectPx {
    left: -1920,
    top: 0,
    right: 0,
    bottom: 900,
};

fn with_left_monitor() -> DesktopAreas {
    DesktopAreas {
        primary: PRIMARY,
        monitors: MonitorSnapshot {
            work_areas: vec![PRIMARY, LEFT],
        },
    }
}

fn at(x: i32, y: i32) -> PointPx {
    PointPx { x, y }
}

fn positions(out: &[ScopePlacement]) -> Vec<PointPx> {
    out.iter().map(|p| p.char_pos).collect()
}

/// 左のモニタへ `--N` で置いた窓と、その後ろに続く鎖の窓は左のモニタに収まり、下端は左のモニタの
/// 下端で取り直す。鎖の端を越えた窓は左のモニタの左端へ寄る（主へ跳ばない）。
#[test]
fn left_monitor_window_and_its_chain_followers_stay_on_the_left_monitor() {
    let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Bottom, Some(-1500), None))]);
    let scopes = [input(0, 300, 400), input(1, 300, 400), input(2, 300, 400)];
    let out = resolve_placement_in(
        &cfg,
        &with_left_monitor(),
        &scopes,
        MEASURE_DPI,
        ChainSeed::default(),
    );
    assert_eq!(
        positions(&out),
        vec![at(-1500, 500), at(-1800, 500), at(-1920, 500)]
    );
}

/// 既定位置のキーが 1 つも無い並びは、左にモニタがあっても主の作業領域へ収める（主の左端に重なる）。
#[test]
fn keyless_ordering_stays_on_the_primary_beside_a_left_monitor() {
    let scopes = [input(0, 800, 400), input(1, 800, 400), input(2, 800, 400)];
    let out = resolve_placement_in(
        &cfg_of(vec![]),
        &with_left_monitor(),
        &scopes,
        MEASURE_DPI,
        ChainSeed::default(),
    );
    assert_eq!(
        positions(&out),
        vec![at(1120, 640), at(320, 640), at(0, 640)]
    );
}

/// 作業領域 1 枚の入口は、全モニタの入口へ作業領域 1 枚を渡したのと同じ。
#[test]
fn single_work_area_entry_matches_the_all_monitor_entry() {
    let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Bottom, Some(-1500), None))]);
    let scopes = [input(0, 300, 400), input(1, 300, 400)];
    assert_eq!(
        resolve_placement(&cfg, PRIMARY, &scopes, MEASURE_DPI),
        resolve_placement_in(
            &cfg,
            &DesktopAreas::single(PRIMARY),
            &scopes,
            MEASURE_DPI,
            ChainSeed::default(),
        )
    );
}

/// 作業領域の外を指した既定位置は収めた位置に置かれ、次の指定の無いスコープはその左隣に付く。
#[test]
fn clamped_position_is_the_base_for_the_next_scope() {
    let cfg = cfg_of(vec![(0, scope_cfg(Alignment::Bottom, Some(5000), None))]);
    let scopes = [input(0, 300, 400), input(1, 300, 400)];
    let out = resolve_placement_in(
        &cfg,
        &with_left_monitor(),
        &scopes,
        MEASURE_DPI,
        ChainSeed::default(),
    );
    assert_eq!(positions(&out), vec![at(1620, 640), at(1320, 640)]);
}

/// 動いている席へ足すスコープは、左のモニタに居る鎖の前の窓の作業領域へ収まる。
#[test]
fn added_scope_follows_a_previous_window_on_the_left_monitor() {
    let areas = with_left_monitor();
    let size = SizePx { w: 300, h: 400 };
    let seed = ChainSeed::before(
        2,
        [
            (0, Anchor::Bottom, at(-1500, 500), size),
            (1, Anchor::Bottom, at(-1800, 500), size),
        ],
        &areas,
    );
    let out = resolve_placement_in(
        &cfg_of(vec![]),
        &areas,
        &[input(2, 300, 400)],
        MEASURE_DPI,
        seed,
    );
    assert_eq!(out[0].char_pos, at(-1920, 500));
}
