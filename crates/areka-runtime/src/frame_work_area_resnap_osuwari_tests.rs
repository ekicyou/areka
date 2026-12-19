//! 作業領域とモニタの構成が変わったときの、お座りの窓の座り直しの決定論テスト。
//!
//! 座る位置は「基準の矩形の中央に足元を重ねる」既定の式を整数で手計算した値で比べる。
//! どのテストも、座り直しの前に窓を実際に座る位置へ置き、変化の後に位置が動いたことを
//! `assert_ne` で確かめてから期待値と比べる（お座りが断られると位置が動かないまま通るため）。

use bevy_ecs::entity::Entity;
use log_capture_kit::capture;
use wintf::ecs::Point;
use wintf::ecs::window::monitor::Monitor;

use areka_emo_compose::ScaleRatio;
use areka_placement::diag::{PlacementRoute, WindowKind};
use areka_placement::follow::{
    Anchored, MonitorId, MonitorKey, OsuwariSeat, ShownShellScale, resit_osuwari,
};
use areka_placement::osuwari_args::{OsuwariArea, OsuwariSpec};
use areka_placement::resolver::{Anchor, RectPx};

use crate::frame::test_support::{
    FakeReports, FrameHarness, pos_of, s2_monitors, s2_monitors_with_neighbor_work_area,
    s2_monitors_with_work_area, s2_neighbor_work_area, s2_taskbar_hidden_work_area,
    s2_work_area_for_dpi, size_of,
};
use crate::frame::transition_test_support::{settle_at, writes_for};

const DPI: u16 = 96;
const SCOPE: usize = 1;

fn rect_px(rect: wintf::ecs::types::RectI) -> RectPx {
    RectPx {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// 窓を整地し、お座りを付けて 1 度座らせる。座った窓と位置を返す。
fn seated(
    spec: OsuwariSpec,
    kept: Option<MonitorKey>,
) -> (FrameHarness, FakeReports, Entity, Point) {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, DPI);
    let window = harness.char_window(SCOPE);
    harness.world.entity_mut(window).insert((
        Anchored(Anchor::Osuwari),
        OsuwariSeat {
            monitor: kept,
            ..OsuwariSeat::new(spec)
        },
        ShownShellScale(ScaleRatio::ONE),
    ));
    assert!(
        resit_osuwari(
            &mut harness.world,
            window,
            false,
            PlacementRoute::WorkAreaResnap
        ),
        "前提が崩れている: お座りが座っていない"
    );
    let _ = harness.drain_writes();
    let at = pos_of(&harness.world, window).expect("位置がある");
    (harness, source, window, at)
}

/// 基準の矩形の中央に足元を重ねる位置。
fn center_seat(harness: &FrameHarness, window: Entity, base: RectPx) -> Point {
    let size = size_of(&harness.world, window).expect("大きさがある");
    Point {
        x: (base.left + base.right) / 2 - size.width / 2,
        y: (base.top + base.bottom) / 2 - size.height,
    }
}

#[test]
fn a_taskbar_move_reseats_the_window_on_the_new_work_area() {
    let (mut harness, mut source, window, old) = seated(OsuwariSpec::default(), None);
    assert_eq!(
        old,
        center_seat(&harness, window, s2_work_area_for_dpi(DPI)),
        "前提が崩れている: 変化の前の座る位置が式と合わない"
    );

    let hidden = s2_taskbar_hidden_work_area(DPI);
    harness.set_monitor_table(s2_monitors_with_work_area(DPI, hidden));
    harness.advance_frame();
    assert!(harness.run_placement_phases(&mut source).is_some());

    let now = pos_of(&harness.world, window).expect("位置がある");
    assert_ne!(now, old, "作業領域が動いたのに窓が座り直していない");
    assert_eq!(now, center_seat(&harness, window, hidden));
    assert!(!writes_for(&harness.drain_writes(), SCOPE as u32, WindowKind::Char).is_empty());
}

#[test]
fn a_desktop_area_window_reseats_when_the_monitor_resolution_changes() {
    let spec = OsuwariSpec {
        area: OsuwariArea::Desktop,
        ..OsuwariSpec::default()
    };
    let (mut harness, mut source, window, old) = seated(spec, None);
    let before = rect_px(s2_monitors(DPI)[0].bounds);
    assert_eq!(old, center_seat(&harness, window, before));

    let mut monitors = s2_monitors(DPI);
    monitors[0].bounds.right = 1951;
    monitors[0].bounds.bottom = 1200;
    monitors[0].work_area.right = 1951;
    monitors[0].work_area.bottom = 1152;
    let after = rect_px(monitors[0].bounds);
    harness.set_monitor_table(monitors);
    harness.advance_frame();
    assert!(harness.run_placement_phases(&mut source).is_some());

    let now = pos_of(&harness.world, window).expect("位置がある");
    assert_ne!(now, old, "解像度が変わったのに窓が座り直していない");
    assert_eq!(now, center_seat(&harness, window, after));
}

#[test]
fn unplugging_the_kept_monitor_reseats_on_the_primary_and_leaves_a_record() {
    let neighbor = s2_neighbor_work_area();
    let kept = MonitorKey {
        id: MonitorId(2),
        bounds: neighbor,
    };
    let (mut harness, mut source, window, old) = seated(OsuwariSpec::default(), Some(kept));
    assert_eq!(
        old,
        center_seat(&harness, window, neighbor),
        "前提が崩れている: 控えたモニタに座っていない"
    );

    let primary_only: Vec<Monitor> = s2_monitors(DPI).into_iter().take(1).collect();
    harness.set_monitor_table(primary_only);
    harness.advance_frame();
    let (change, events) = capture(|| harness.run_placement_phases(&mut source));
    assert!(change.is_some());

    let now = pos_of(&harness.world, window).expect("位置がある");
    assert_ne!(now, old, "モニタを抜いたのに窓が座り直していない");
    assert_eq!(
        now,
        center_seat(&harness, window, s2_work_area_for_dpi(DPI))
    );
    let replaced: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("osuwari_monitor_replaced"))
        .collect();
    assert_eq!(replaced.len(), 1, "{events:?}");
}

#[test]
fn a_replacement_that_changes_nothing_writes_nothing() {
    let (mut harness, mut source, window, seat) = seated(OsuwariSpec::default(), None);

    harness.set_monitor_table(s2_monitors(DPI));
    harness.advance_frame();
    assert!(
        harness.run_placement_phases(&mut source).is_none(),
        "同じ表の差し替えなのに差し替えが報告された"
    );
    assert!(harness.drain_writes().is_empty());

    let neighbor = s2_neighbor_work_area();
    harness.set_monitor_table(s2_monitors_with_neighbor_work_area(
        DPI,
        RectPx {
            bottom: neighbor.bottom - 40,
            ..neighbor
        },
    ));
    harness.advance_frame();
    assert!(
        harness.run_placement_phases(&mut source).is_some(),
        "前提が崩れている: 隣のモニタの変化でも表は作り直される"
    );
    let writes = harness.drain_writes();
    assert!(
        writes.is_empty(),
        "座る位置が同じなのに書いている: {writes:?}"
    );
    assert_eq!(pos_of(&harness.world, window), Some(seat));
}
