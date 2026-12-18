//! お座りの位置の幾何（[`super::default_position`] ほか）の檻。

use super::{
    MonitorChoice, MonitorFrame, MonitorId, MonitorKey, MonitorPick, PointPx, RectPx,
    SIDE_THICKNESS_PX, SizePx, WindowPoints, base_rect, default_position, pick_monitor, side_rect,
};
use crate::osuwari_args::{OsuwariArea, OsuwariSide, parse_osuwari_tokens};

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
    RectPx {
        left,
        top,
        right,
        bottom,
    }
}

fn pt(x: i32, y: i32) -> PointPx {
    PointPx { x, y }
}

fn frame(id: isize, bounds: RectPx, work_area: RectPx, is_primary: bool) -> MonitorFrame {
    MonitorFrame {
        id: MonitorId(id),
        bounds,
        work_area,
        dpi: 96,
        is_primary,
    }
}

fn canon_frame() -> MonitorFrame {
    frame(1, rect(0, 0, 1920, 1080), rect(0, 0, 1920, 1040), true)
}

/// 正典の数値の例の 1 行を計算する（窓 200×300・お座りの点 (100,250)・ずれ 0）。
fn canon_seat(tokens: &[&str]) -> PointPx {
    let (spec, notes) = parse_osuwari_tokens(tokens);
    assert!(notes.is_empty(), "{tokens:?}: {notes:?}");
    let base = base_rect(&canon_frame(), spec.area);
    let target = side_rect(base, spec.side);
    let points = WindowPoints {
        base: pt(100, 300),
        osuwari: pt(100, 250),
    };
    default_position(target, SizePx { w: 200, h: 300 }, points, &spec, pt(0, 0))
}

#[test]
fn canon_osuwari_point_on_bottom_side() {
    let got = canon_seat(&[
        "--target=fix",
        "--origin=osuwari",
        "--target-origin=center.top",
        "--side=bottom",
    ]);
    assert_eq!(got, pt(860, 790));
}

#[test]
fn canon_center_bottom_on_bottom_side() {
    let got = canon_seat(&[
        "--target=fix",
        "--origin=center.bottom",
        "--target-origin=center.top",
        "--side=bottom",
    ]);
    assert_eq!(got, pt(860, 740));
}

#[test]
fn canon_bottom_left_corner() {
    assert_eq!(canon_seat(&["--target=fix", "--origin=bl"]), pt(0, 740));
}

#[test]
fn canon_bottom_right_corner() {
    assert_eq!(canon_seat(&["--target=fix", "--origin=br"]), pt(1720, 740));
}

#[test]
fn canon_defaults_seat_osuwari_point_on_work_area_center() {
    assert_eq!(canon_seat(&["--target=fix"]), pt(860, 270));
}

#[test]
fn offset_is_added_in_physical_px_and_base_point_is_used() {
    let (spec, _) = parse_osuwari_tokens(&["--origin=base.base"]);
    let points = WindowPoints {
        base: pt(40, 70),
        osuwari: pt(1, 1),
    };
    let got = default_position(
        rect(0, 0, 1000, 600),
        SizePx { w: 81, h: 81 },
        points,
        &spec,
        pt(-3, 12),
    );
    assert_eq!(got, pt(500 - 40 - 3, 300 - 70 + 12));
}

#[test]
fn window_center_truncates_half() {
    let (spec, _) = parse_osuwari_tokens(&["--origin=center.center"]);
    let points = WindowPoints {
        base: pt(0, 0),
        osuwari: pt(0, 0),
    };
    let got = default_position(
        rect(0, 0, 101, 101),
        SizePx { w: 201, h: 301 },
        points,
        &spec,
        pt(0, 0),
    );
    assert_eq!(got, pt(50 - 100, 50 - 150));
}

#[test]
fn side_rects_lie_outside_each_edge_with_constant_thickness() {
    let base = rect(10, 20, 1910, 1040);
    assert_eq!(SIDE_THICKNESS_PX, 100);
    assert_eq!(side_rect(base, OsuwariSide::Center), base);
    assert_eq!(
        side_rect(base, OsuwariSide::Bottom),
        rect(10, 1040, 1910, 1140)
    );
    assert_eq!(side_rect(base, OsuwariSide::Top), rect(10, -80, 1910, 20));
    assert_eq!(side_rect(base, OsuwariSide::Left), rect(-90, 20, 10, 1040));
    assert_eq!(
        side_rect(base, OsuwariSide::Right),
        rect(1910, 20, 2010, 1040)
    );
}

#[test]
fn area_picks_work_area_or_whole_monitor() {
    let f = canon_frame();
    assert_eq!(base_rect(&f, OsuwariArea::WorkArea), rect(0, 0, 1920, 1040));
    assert_eq!(base_rect(&f, OsuwariArea::Desktop), rect(0, 0, 1920, 1080));
}

fn two_monitors() -> Vec<MonitorFrame> {
    vec![
        frame(10, rect(0, 0, 1920, 1080), rect(0, 0, 1920, 1040), true),
        frame(
            20,
            rect(1920, 0, 3840, 1080),
            rect(1920, 0, 3840, 1080),
            false,
        ),
    ]
}

#[test]
fn kept_monitor_found_by_same_handle() {
    let frames = two_monitors();
    let key = MonitorKey {
        id: MonitorId(20),
        bounds: rect(0, 0, 1, 1),
    };
    let got = pick_monitor(
        &frames,
        MonitorChoice::Kept {
            key,
            center: pt(5, 5),
        },
    );
    assert_eq!(got, Some((frames[1], MonitorPick::SameHandle)));
}

#[test]
fn recreated_handle_found_by_same_bounds() {
    let frames = two_monitors();
    let key = MonitorKey {
        id: MonitorId(99),
        bounds: rect(1920, 0, 3840, 1080),
    };
    let got = pick_monitor(
        &frames,
        MonitorChoice::Kept {
            key,
            center: pt(5, 5),
        },
    );
    assert_eq!(got, Some((frames[1], MonitorPick::SameBounds)));
}

#[test]
fn lost_monitor_falls_back_to_window_center() {
    let frames = two_monitors();
    let key = MonitorKey {
        id: MonitorId(99),
        bounds: rect(-1920, 0, 0, 1080),
    };
    let got = pick_monitor(
        &frames,
        MonitorChoice::Kept {
            key,
            center: pt(2000, 500),
        },
    );
    assert_eq!(got, Some((frames[1], MonitorPick::ContainsCenter)));
}

#[test]
fn lost_monitor_with_center_outside_falls_back_to_primary() {
    let frames = two_monitors();
    let key = MonitorKey {
        id: MonitorId(99),
        bounds: rect(-1920, 0, 0, 1080),
    };
    let got = pick_monitor(
        &frames,
        MonitorChoice::Kept {
            key,
            center: pt(-500, 500),
        },
    );
    assert_eq!(got, Some((frames[0], MonitorPick::Primary)));
}

#[test]
fn point_picks_containing_monitor_half_open() {
    let frames = two_monitors();
    assert_eq!(
        pick_monitor(&frames, MonitorChoice::At(pt(1920, 0))),
        Some((frames[1], MonitorPick::PointInside))
    );
    assert_eq!(
        pick_monitor(&frames, MonitorChoice::At(pt(1919, 1079))),
        Some((frames[0], MonitorPick::PointInside))
    );
    assert_eq!(
        pick_monitor(&frames, MonitorChoice::At(pt(3840, 0))),
        Some((frames[0], MonitorPick::Primary))
    );
}

#[test]
fn primary_is_found_anywhere_in_the_list() {
    let mut frames = two_monitors();
    frames[0].is_primary = false;
    frames[1].is_primary = true;
    assert_eq!(
        pick_monitor(&frames, MonitorChoice::At(pt(-1, -1))),
        Some((frames[1], MonitorPick::Primary))
    );
}

#[test]
fn list_without_primary_flag_uses_first_frame() {
    let mut frames = two_monitors();
    frames[0].is_primary = false;
    assert_eq!(
        pick_monitor(&frames, MonitorChoice::At(pt(-1, -1))),
        Some((frames[0], MonitorPick::Primary))
    );
}

#[test]
fn empty_list_cannot_pick() {
    let key = MonitorKey {
        id: MonitorId(1),
        bounds: rect(0, 0, 1, 1),
    };
    assert_eq!(pick_monitor(&[], MonitorChoice::At(pt(0, 0))), None);
    assert_eq!(
        pick_monitor(
            &[],
            MonitorChoice::Kept {
                key,
                center: pt(0, 0)
            }
        ),
        None
    );
}

#[test]
fn extreme_coordinates_do_not_panic() {
    let (spec, _) = parse_osuwari_tokens(&["--origin=br", "--side=right"]);
    let target = side_rect(rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX), spec.side);
    let points = WindowPoints {
        base: pt(i32::MAX, i32::MIN),
        osuwari: pt(i32::MIN, i32::MAX),
    };
    let _ = default_position(
        target,
        SizePx {
            w: i32::MAX,
            h: i32::MIN,
        },
        points,
        &spec,
        pt(i32::MAX, i32::MIN),
    );
}
