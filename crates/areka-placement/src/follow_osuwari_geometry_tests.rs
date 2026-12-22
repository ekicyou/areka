//! お座りの位置の幾何（[`super::default_position`] ほか）の檻。

use super::{
    MonitorChoice, MonitorFrame, MonitorId, MonitorKey, MonitorPick, PointPx, RectPx,
    SIDE_THICKNESS_PX, SizePx, WindowPoints, base_rect, default_position, pick_monitor,
    scale_point, side_rect,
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
fn window_monitor_is_the_one_holding_its_center_then_the_largest_overlap_then_primary() {
    let frames = two_monitors();
    let pick = |left, top| {
        let window = RectPx {
            left,
            top,
            right: left + 200,
            bottom: top + 300,
        };
        pick_monitor(&frames, MonitorChoice::OfWindow(window))
    };

    assert_eq!(pick(3700, 700), Some((frames[1], MonitorPick::PointInside)));
    assert_eq!(pick(3700, 1000), Some((frames[1], MonitorPick::Overlaps)));
    assert_eq!(pick(3700, 1080), Some((frames[0], MonitorPick::Primary)));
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

use super::{
    AxisRatio, AxisRatios, ClipState, SeatCause, SeatInput, SeatOutcome, SeatRefusal, moved_axis,
    ratio_axis, ratio_of, seat_position,
};
use crate::osuwari_args::OsuwariSpec;

const WINDOW: SizePx = SizePx { w: 200, h: 300 };

fn work_frame(work_area: RectPx) -> MonitorFrame {
    frame(1, rect(-5000, -5000, 5000, 5000), work_area, true)
}

fn seat(
    frames: &[MonitorFrame],
    spec: &OsuwariSpec,
    size: SizePx,
    ratio: AxisRatios,
    last_placed: Option<PointPx>,
    cause: SeatCause,
) -> Result<SeatOutcome, SeatRefusal> {
    let input = SeatInput {
        frames,
        monitor: MonitorChoice::At(pt(0, 0)),
        target: None,
        size,
        points: WindowPoints {
            base: pt(100, 300),
            osuwari: pt(100, 250),
        },
        spec,
        offset_px: pt(0, 0),
        ratio,
        last_placed,
        clip: ClipState::Clear,
        window_dpi: 96,
    };
    seat_position(&input, cause)
}

fn spec_of(tokens: &[&str]) -> OsuwariSpec {
    let (spec, notes) = parse_osuwari_tokens(tokens);
    assert!(notes.is_empty(), "{tokens:?}: {notes:?}");
    spec
}

fn drag(raw: PointPx) -> SeatCause {
    SeatCause::Moved {
        raw,
        remember: true,
    }
}

#[test]
fn canon_drag_ratio_follows_target_width_and_another_target() {
    let spec = spec_of(&["--target=fix", "--origin=tl", "--xmove"]);
    let first = [work_frame(rect(300, 400, 1100, 1000))];
    let none = AxisRatios::default();
    let start = seat(&first, &spec, WINDOW, none, None, SeatCause::Resit).unwrap();
    assert_eq!(start.position, pt(300, 400));
    assert_eq!(start.target, rect(300, 400, 1100, 1000));
    assert_eq!(start.pick, MonitorPick::PointInside);
    assert_eq!(start.monitor.id, MonitorId(1));

    let dragged = seat(
        &first,
        &spec,
        WINDOW,
        start.ratio,
        Some(start.position),
        drag(pt(600, 400)),
    )
    .unwrap();
    assert_eq!(dragged.position, pt(600, 400));
    assert_eq!(
        dragged.ratio.x,
        Some(AxisRatio {
            offset: 300,
            range: 600
        })
    );
    assert_eq!(dragged.ratio.y, None);

    let narrower = [work_frame(rect(300, 400, 900, 1000))];
    let got = seat(
        &narrower,
        &spec,
        WINDOW,
        dragged.ratio,
        None,
        SeatCause::Resit,
    )
    .unwrap();
    assert_eq!(got.position.x, 500);
    assert_eq!(got.ratio, dragged.ratio);

    let other = [work_frame(rect(1000, 100, 1400, 800))];
    let got = seat(&other, &spec, WINDOW, dragged.ratio, None, SeatCause::Resit).unwrap();
    assert_eq!(got.position, pt(1100, 100));
}

#[test]
fn drag_is_clamped_inside_target() {
    let spec = spec_of(&["--target=fix", "--origin=tl", "--xmove", "--ymove"]);
    let frames = [work_frame(rect(0, 0, 1000, 800))];
    let got = seat(
        &frames,
        &spec,
        WINDOW,
        AxisRatios::default(),
        Some(pt(0, 0)),
        drag(pt(-50, 900)),
    )
    .unwrap();
    assert_eq!(got.position, pt(0, 500));
    assert_eq!(
        got.ratio,
        AxisRatios {
            x: Some(AxisRatio {
                offset: 0,
                range: 800
            }),
            y: Some(AxisRatio {
                offset: 500,
                range: 500
            }),
        }
    );
}

#[test]
fn non_movable_axes_stay_at_seat_position() {
    let spec = spec_of(&["--target=fix", "--origin=bl", "--xmove"]);
    let frames = [work_frame(rect(0, 0, 1000, 800))];
    let got = seat(
        &frames,
        &spec,
        WINDOW,
        AxisRatios::default(),
        Some(pt(0, 500)),
        drag(pt(300, 10)),
    )
    .unwrap();
    assert_eq!(got.position, pt(300, 500));
    assert_eq!(got.ratio.y, None);

    let fixed = spec_of(&["--target=fix", "--origin=bl"]);
    let got = seat(
        &frames,
        &fixed,
        WINDOW,
        AxisRatios::default(),
        Some(pt(0, 500)),
        drag(pt(300, 10)),
    )
    .unwrap();
    assert_eq!(got.position, pt(0, 500));
    assert_eq!(got.ratio, AxisRatios::default());
}

#[test]
fn non_positive_range_without_ratio_keeps_default_and_remembers_nothing() {
    let spec = spec_of(&["--target=fix", "--origin=center.top", "--xmove"]);
    let frames = [work_frame(rect(0, 0, 150, 800))];
    let got = seat(
        &frames,
        &spec,
        WINDOW,
        AxisRatios::default(),
        Some(pt(0, 0)),
        drag(pt(40, 0)),
    )
    .unwrap();
    assert_eq!(got.position, pt(75 - 100, 0));
    assert_eq!(got.ratio, AxisRatios::default());
}

#[test]
fn non_positive_range_with_ratio_aligns_to_left_edge_when_moved() {
    let spec = spec_of(&["--target=fix", "--origin=center.top", "--xmove"]);
    let frames = [work_frame(rect(10, 0, 210, 800))];
    let ratio = AxisRatios {
        x: Some(AxisRatio {
            offset: 1,
            range: 2,
        }),
        y: None,
    };
    let got = seat(
        &frames,
        &spec,
        WINDOW,
        ratio,
        Some(pt(0, 0)),
        drag(pt(90, 0)),
    )
    .unwrap();
    assert_eq!(got.position.x, 10);
    assert_eq!(got.ratio, ratio);
}

#[test]
fn non_positive_range_with_ratio_aligns_to_top_edge_when_resitting() {
    let spec = spec_of(&["--target=fix", "--origin=tl", "--ymove"]);
    let frames = [work_frame(rect(0, 40, 1000, 300))];
    let ratio = AxisRatios {
        x: None,
        y: Some(AxisRatio {
            offset: 3,
            range: 4,
        }),
    };
    let got = seat(&frames, &spec, WINDOW, ratio, None, SeatCause::Resit).unwrap();
    assert_eq!(got.position, pt(0, 40));
    assert_eq!(got.ratio, ratio);
}

#[test]
fn ratio_is_not_relearned_without_a_remembering_move() {
    let spec = spec_of(&["--target=fix", "--origin=tl", "--xmove"]);
    let ratio = AxisRatios {
        x: Some(AxisRatio {
            offset: 300,
            range: 600,
        }),
        y: None,
    };
    let frames = [work_frame(rect(0, 0, 1000, 800))];

    let pattern = SeatCause::Moved {
        raw: pt(100, 0),
        remember: false,
    };
    let got = seat(&frames, &spec, WINDOW, ratio, Some(pt(400, 0)), pattern).unwrap();
    assert_eq!(got.position.x, 100);
    assert_eq!(got.ratio, ratio);

    let unmoved = seat(
        &frames,
        &spec,
        WINDOW,
        ratio,
        Some(pt(400, 0)),
        drag(pt(400, 0)),
    )
    .unwrap();
    assert_eq!(unmoved.ratio, ratio);

    let bigger = SizePx { w: 400, h: 300 };
    let resized = seat(&frames, &spec, bigger, ratio, None, SeatCause::Resit).unwrap();
    assert_eq!(resized.position.x, 300);
    assert_eq!(resized.ratio, ratio);

    let wider = [work_frame(rect(0, 0, 1400, 800))];
    let moved_target = seat(&wider, &spec, WINDOW, ratio, None, SeatCause::Resit).unwrap();
    assert_eq!(moved_target.position.x, 600);
    assert_eq!(moved_target.ratio, ratio);
}

#[test]
fn move_on_one_axis_relearns_every_movable_axis() {
    let spec = spec_of(&["--target=fix", "--origin=tl", "--xmove", "--ymove"]);
    let frames = [work_frame(rect(0, 0, 1000, 800))];
    let ratio = AxisRatios {
        x: Some(AxisRatio {
            offset: 1,
            range: 2,
        }),
        y: Some(AxisRatio {
            offset: 1,
            range: 2,
        }),
    };
    let got = seat(
        &frames,
        &spec,
        WINDOW,
        ratio,
        Some(pt(400, 250)),
        drag(pt(200, 250)),
    )
    .unwrap();
    assert_eq!(got.position, pt(200, 250));
    assert_eq!(
        got.ratio,
        AxisRatios {
            x: Some(AxisRatio {
                offset: 200,
                range: 800
            }),
            y: Some(AxisRatio {
                offset: 250,
                range: 500
            }),
        }
    );
}

#[test]
fn ratio_axis_rounds_half_up_from_the_original_pair() {
    let third = AxisRatio {
        offset: 1,
        range: 3,
    };
    assert_eq!(ratio_axis(0, 4, 0, third), 1);
    assert_eq!(ratio_axis(0, 2, 0, third), 1);
    assert_eq!(ratio_axis(0, 5, 0, third), 2);
    assert_eq!(ratio_axis(0, 3, 0, third), 1);
    let half = AxisRatio {
        offset: 1,
        range: 2,
    };
    assert_eq!(ratio_axis(7, 10, 0, half), 9);
    assert_eq!(ratio_axis(7, 7, 0, half), 7);
}

#[test]
fn ratio_of_and_moved_axis_on_the_range_edges() {
    assert_eq!(ratio_of(5, 0, 100, 100), None);
    assert_eq!(ratio_of(5, 0, 100, 120), None);
    assert_eq!(
        ratio_of(-5, 0, 100, 50),
        Some(AxisRatio {
            offset: 0,
            range: 50
        })
    );
    assert_eq!(moved_axis(80, 0, 100, 50, 7, None), 50);
    assert_eq!(moved_axis(80, 0, 100, 100, 7, None), 7);
    let r = Some(AxisRatio {
        offset: 1,
        range: 2,
    });
    assert_eq!(moved_axis(80, 3, 100, 100, 7, r), 3);
}

#[test]
fn same_input_gives_same_output() {
    let spec = spec_of(&["--target=fix", "--origin=bl", "--xmove", "--side=bottom"]);
    let frames = two_monitors();
    let ratio = AxisRatios::default();
    let a = seat(
        &frames,
        &spec,
        WINDOW,
        ratio,
        Some(pt(1, 2)),
        drag(pt(300, 0)),
    );
    let b = seat(
        &frames,
        &spec,
        WINDOW,
        ratio,
        Some(pt(1, 2)),
        drag(pt(300, 0)),
    );
    assert_eq!(a, b);
}

#[test]
fn ignored_options_do_not_change_position() {
    let plain = spec_of(&["--target=fix", "--origin=bl", "--xmove"]);
    let loaded = spec_of(&[
        "--target=fix",
        "--origin=bl",
        "--xmove",
        "--interval=10",
        "--noclip",
        "--margin=50_60_70_80",
        "--zorder=back",
    ]);
    assert_ne!(plain, loaded);
    let frames = [work_frame(rect(0, 0, 1000, 800))];
    for cause in [SeatCause::Resit, drag(pt(2000, 9))] {
        let a = seat(&frames, &plain, WINDOW, AxisRatios::default(), None, cause);
        let b = seat(&frames, &loaded, WINDOW, AxisRatios::default(), None, cause);
        assert_eq!(a, b);
    }
}

#[test]
fn refuses_without_monitor_or_with_non_positive_size() {
    let spec = OsuwariSpec::default();
    let none = AxisRatios::default();
    assert_eq!(
        seat(&[], &spec, WINDOW, none, None, SeatCause::Resit),
        Err(SeatRefusal::NoMonitor)
    );
    let frames = [canon_frame()];
    for size in [SizePx { w: 0, h: 10 }, SizePx { w: 10, h: -1 }] {
        assert_eq!(
            seat(&frames, &spec, size, none, None, SeatCause::Resit),
            Err(SeatRefusal::NonPositiveSize)
        );
    }
}

#[test]
fn a_native_point_scales_to_the_window_and_measures_from_the_far_edge_when_mirrored() {
    for (native, native_len, len, plain, mirrored) in [
        (100, 200, 200, 100, 100),
        (30, 200, 200, 30, 170),
        (30, 200, 400, 60, 340),
        (0, 200, 400, 0, 400),
        (200, 200, 400, 400, 0),
        (-10, 200, 400, -20, 420),
        (250, 200, 400, 500, -100),
        // 1.5 は 0 から遠い側へ丸める。
        (1, 200, 300, 2, 298),
        (-1, 200, 300, -2, 302),
        // 縮めて 1 px に届かない点は端に寄る。
        (1, 200, 50, 0, 50),
    ] {
        let got = [false, true].map(|m| scale_point(native, native_len, len, m));
        assert_eq!(got, [plain, mirrored], "{native} / {native_len} -> {len}");
    }
}

#[test]
fn a_native_point_survives_extreme_values() {
    assert_eq!(scale_point(i32::MAX, 1, i32::MAX, false), i32::MAX);
    assert_eq!(scale_point(i32::MIN, 1, i32::MAX, false), i32::MIN);
    assert_eq!(scale_point(i32::MIN, 1, i32::MAX, true), i32::MAX);
    assert_eq!(scale_point(i32::MAX, u32::MAX, 1, false), 0);
    assert_eq!(scale_point(50, 0, 200, false), 0);
}
