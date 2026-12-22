//! お座りの相手の矩形での位置と見切れ（[`super::seat_position`]・[`super::is_clipped`]）の檻。

use super::{
    AxisRatio, AxisRatios, ClipState, MonitorChoice, MonitorFrame, MonitorId, MonitorPick, PointPx,
    RectPx, SeatCause, SeatInput, SeatOutcome, SeatedOn, SizePx, WindowPoints, is_clipped,
    pick_monitor, seat_position,
};
use crate::osuwari_args::{Margin, OsuwariSpec, parse_osuwari_tokens};

const WINDOW: SizePx = SizePx { w: 200, h: 300 };
const CANON_TARGET: RectPx = rect(400, 400, 1000, 900);
const NO_RATIO: AxisRatios = AxisRatios { x: None, y: None };

const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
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

fn ratio(offset: i32, range: i32) -> Option<AxisRatio> {
    Some(AxisRatio { offset, range })
}

fn frame(id: isize, bounds: RectPx, is_primary: bool) -> MonitorFrame {
    MonitorFrame {
        id: MonitorId(id),
        bounds,
        work_area: RectPx {
            bottom: bounds.bottom - 40,
            ..bounds
        },
        dpi: 96,
        is_primary,
    }
}

fn canon_frames() -> [MonitorFrame; 1] {
    [frame(1, rect(0, 0, 1920, 1080), true)]
}

fn spec_of(tokens: &[&str]) -> OsuwariSpec {
    let (spec, notes) = parse_osuwari_tokens(tokens);
    assert!(notes.is_empty(), "{tokens:?}: {notes:?}");
    spec
}

fn seat(
    frames: &[MonitorFrame],
    tokens: &[&str],
    target: Option<RectPx>,
    ratio: AxisRatios,
    cause: SeatCause,
) -> SeatOutcome {
    let spec = spec_of(tokens);
    let input = SeatInput {
        frames,
        monitor: target.map_or(MonitorChoice::At(pt(0, 0)), MonitorChoice::OfTarget),
        target,
        size: WINDOW,
        points: WindowPoints {
            base: pt(100, 300),
            osuwari: pt(100, 250),
        },
        spec: &spec,
        offset_px: pt(spec.x, spec.y),
        ratio,
        last_placed: None,
        clip: ClipState::Clear,
        window_dpi: 96,
    };
    seat_position(&input, cause).unwrap()
}

fn canon(tokens: &[&str], target: RectPx) -> PointPx {
    seat(
        &canon_frames(),
        tokens,
        Some(target),
        NO_RATIO,
        SeatCause::Resit,
    )
    .position
}

fn drag(raw: PointPx) -> SeatCause {
    SeatCause::Moved {
        raw,
        remember: true,
    }
}

#[test]
fn canon_positions_on_target_window() {
    let rows: [(&[&str], PointPx); 5] = [
        (&[], pt(600, 400)),
        (
            &["--origin=osuwari", "--target-origin=center.top"],
            pt(600, 150),
        ),
        (&["--origin=tr", "--x=-20", "--y=-300"], pt(780, 100)),
        (&["--origin=bl"], pt(400, 600)),
        (
            &["--origin=center.bottom", "--target-origin=center.top"],
            pt(600, 100),
        ),
    ];
    for (tokens, want) in rows {
        assert_eq!(canon(tokens, CANON_TARGET), want, "{tokens:?}");
    }
}

#[test]
fn canon_positions_when_clipped() {
    let maximized = rect(0, 0, 1920, 1040);
    let at_right_edge = rect(1500, 400, 2000, 900);
    let rows: [(&[&str], RectPx, PointPx); 5] = [
        (
            &["--origin=tr", "--x=-20", "--y=-300", "--side=bottom"],
            maximized,
            pt(1700, 740),
        ),
        (
            &["--origin=tr", "--x=-20", "--y=-300"],
            maximized,
            pt(1700, -300),
        ),
        (
            &["--origin=tr", "--y=-300", "--side=bottom"],
            at_right_edge,
            pt(1720, 740),
        ),
        (
            &[
                "--origin=tr",
                "--y=-300",
                "--side=bottom",
                "--margin=0_0_100_0",
            ],
            at_right_edge,
            pt(1800, 100),
        ),
        (
            &["--origin=tr", "--y=-300", "--side=bottom", "--noclip"],
            at_right_edge,
            pt(1800, 100),
        ),
    ];
    for (tokens, target, want) in rows {
        assert_eq!(canon(tokens, target), want, "{tokens:?}");
    }
}

#[test]
fn half_ratio_is_kept_across_targets() {
    let half = AxisRatios {
        x: ratio(300, 600),
        y: None,
    };
    for (target, left) in [
        (rect(300, 400, 900, 1000), 500),
        (rect(1000, 400, 1400, 1000), 1100),
    ] {
        let got = seat(
            &canon_frames(),
            &["--origin=tl", "--xmove"],
            Some(target),
            half,
            SeatCause::Resit,
        );
        assert_eq!(got.position, pt(left, 400));
        assert_eq!(got.target, target);
        assert_eq!(got.ratio, half);
    }
}

#[test]
fn drag_stays_inside_target_and_remembers_its_ratio() {
    let got = seat(
        &canon_frames(),
        &["--origin=tl", "--xmove"],
        Some(CANON_TARGET),
        NO_RATIO,
        drag(pt(1500, 0)),
    );
    assert_eq!(got.position, pt(800, 400));
    assert_eq!(got.ratio.x, ratio(400, 400));
    assert_eq!(got.ratio.y, None);
}

#[test]
fn clipped_drag_remembers_ratio_inside_base_rect() {
    let target = rect(1500, 400, 2500, 900);
    let tokens = ["--origin=tl", "--xmove", "--side=bottom"];
    let before = AxisRatios {
        x: ratio(1, 4),
        y: None,
    };
    let got = seat(
        &canon_frames(),
        &tokens,
        Some(target),
        before,
        drag(pt(1800, 400)),
    );
    assert_eq!(got.position, pt(1720, 1040));
    assert_eq!(got.target, rect(0, 1040, 1920, 1140));
    assert_eq!(got.ratio.x, ratio(1720, 1720));

    let not_remembered = seat(
        &canon_frames(),
        &tokens,
        Some(target),
        before,
        SeatCause::Moved {
            raw: pt(1800, 400),
            remember: false,
        },
    );
    assert_eq!(not_remembered.position, pt(1720, 1040));
    assert_eq!(not_remembered.ratio, before);
}

#[test]
fn clipped_drag_leaves_no_ratio_from_the_target_rect() {
    let got = seat(
        &canon_frames(),
        &["--origin=tl", "--y=-300", "--ymove", "--side=bottom"],
        Some(rect(1800, 400, 2500, 900)),
        NO_RATIO,
        drag(pt(1800, 500)),
    );
    assert_eq!(got.seated, SeatedOn::Base);
    assert_eq!(got.position, pt(0, 740));
    assert_eq!(got.ratio.y, None);
}

#[test]
fn clipped_resit_uses_the_remembered_ratio_in_base_rect() {
    let half = AxisRatios {
        x: ratio(1, 2),
        y: None,
    };
    let got = seat(
        &canon_frames(),
        &["--origin=tl", "--xmove"],
        Some(rect(1500, 400, 2500, 900)),
        half,
        SeatCause::Resit,
    );
    assert_eq!(got.position, pt(860, 0));
    assert_eq!(got.ratio, half);
}

#[test]
fn margin_edges_are_inclusive_on_each_side() {
    let frames = canon_frames();
    let margin = Margin {
        left: 10,
        top: 20,
        right: 30,
        bottom: 40,
    };
    for (inside, outside) in [
        (pt(-10, 0), pt(-11, 0)),
        (pt(0, -20), pt(0, -21)),
        (pt(1920 + 30 - 200, 0), pt(1920 + 31 - 200, 0)),
        (pt(0, 1080 + 40 - 300), pt(0, 1080 + 41 - 300)),
    ] {
        assert!(!is_clipped(&frames, inside, WINDOW, margin), "{inside:?}");
        assert!(is_clipped(&frames, outside, WINDOW, margin), "{outside:?}");
    }
}

#[test]
fn clip_area_encloses_all_monitors() {
    let frames = [
        frame(1, rect(0, 0, 1920, 1080), true),
        frame(2, rect(-1280, 200, 0, 1224), false),
    ];
    let none = OsuwariSpec::default().margin;
    assert!(!is_clipped(&frames, pt(-1280, 0), WINDOW, none));
    assert!(is_clipped(&frames, pt(-1281, 0), WINDOW, none));
    assert!(!is_clipped(&frames, pt(1720, 924), WINDOW, none));
    assert!(is_clipped(&frames, pt(1720, 925), WINDOW, none));
}

#[test]
fn base_rect_is_never_checked_for_clipping() {
    let tokens = ["--origin=tr", "--y=-300"];
    let got = seat(&canon_frames(), &tokens, None, NO_RATIO, SeatCause::Resit);
    assert_eq!(got.position, pt(1720, -300));
    assert_eq!(got.target, rect(0, 0, 1920, 1040));
    assert_eq!(got.pick, MonitorPick::PointInside);
}

#[test]
fn fixed_seat_ignores_a_target_window() {
    let got = seat(
        &canon_frames(),
        &["--target=fix", "--origin=bl"],
        Some(CANON_TARGET),
        NO_RATIO,
        SeatCause::Resit,
    );
    assert_eq!(got.position, pt(0, 740));
}

#[test]
fn target_monitor_has_the_largest_overlap_or_the_nearest_bounds() {
    let frames = [
        frame(1, rect(0, 0, 1920, 1080), true),
        frame(2, rect(1920, 0, 3840, 1080), false),
    ];
    for (target, want) in [
        (rect(1700, 100, 2300, 500), 2),
        (rect(1500, 100, 2100, 500), 1),
        (rect(1720, 100, 2120, 500), 1),
        (rect(1800, 900, 6000, 1000), 2),
        (rect(2500, 1200, 2700, 1400), 2),
        (rect(-900, -900, -700, -700), 1),
        (rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX), 1),
    ] {
        let (got, pick) = pick_monitor(&frames, MonitorChoice::OfTarget(target)).unwrap();
        assert_eq!(got.id, MonitorId(want), "{target:?}");
        assert_eq!(pick, MonitorPick::OfTarget);
    }
    assert_eq!(
        pick_monitor(&[], MonitorChoice::OfTarget(CANON_TARGET)),
        None
    );
}

#[test]
fn clipped_seat_uses_base_rect_of_the_target_monitor() {
    let frames = [
        frame(1, rect(0, 0, 1920, 1080), true),
        frame(2, rect(1920, 0, 3840, 1080), false),
    ];
    let got = seat(
        &frames,
        &["--origin=tl", "--side=bottom"],
        Some(rect(3800, 100, 4400, 500)),
        NO_RATIO,
        SeatCause::Resit,
    );
    assert_eq!(got.monitor.id, MonitorId(2));
    assert_eq!(got.position, pt(1920, 1040));
}

const NEAR_RIGHT_EDGE: RectPx = rect(1500, 400, 1900, 900);
const FITS: SizePx = WINDOW;
const TOO_WIDE: SizePx = SizePx { w: 500, h: 300 };

fn resit(
    frames: &[MonitorFrame],
    tokens: &[&str],
    target: Option<RectPx>,
    size: SizePx,
    window_dpi: u32,
    clip: ClipState,
) -> SeatOutcome {
    let spec = spec_of(tokens);
    let input = SeatInput {
        frames,
        monitor: target.map_or(MonitorChoice::At(pt(0, 0)), MonitorChoice::OfTarget),
        target,
        size,
        points: WindowPoints {
            base: pt(0, 0),
            osuwari: pt(0, 0),
        },
        spec: &spec,
        offset_px: pt(0, 0),
        ratio: NO_RATIO,
        last_placed: None,
        clip,
        window_dpi,
    };
    seat_position(&input, SeatCause::Resit).unwrap()
}

#[test]
fn clip_state_follows_every_transition() {
    use ClipState::{Clear, Clipped, Held, Returned};
    use SeatedOn::{Base, Target};
    let clipped = Clipped { dpi: 192 };
    let returned = Returned { clipped_dpi: 192 };
    for (state, size, dpi, next, seated) in [
        (Held, FITS, 96, Held, Base),
        (Held, FITS, 192, Held, Base),
        (Held, TOO_WIDE, 192, Held, Base),
        (returned, TOO_WIDE, 192, Held, Base),
        (returned, TOO_WIDE, 96, Clipped { dpi: 96 }, Base),
        (clipped, TOO_WIDE, 192, clipped, Base),
        (clipped, TOO_WIDE, 96, clipped, Base),
        (Clear, TOO_WIDE, 192, clipped, Base),
        (clipped, FITS, 96, returned, Target),
        (returned, FITS, 96, returned, Target),
        (returned, FITS, 192, Clear, Target),
        (clipped, FITS, 192, Clear, Target),
        (Clear, FITS, 192, Clear, Target),
    ] {
        let got = resit(
            &canon_frames(),
            &["--origin=tl"],
            Some(NEAR_RIGHT_EDGE),
            size,
            dpi,
            state,
        );
        let row = format!("{state:?} {size:?} {dpi}");
        assert_eq!((got.clip, got.seated), (next, seated), "{row}");
        let at = match seated {
            Target => pt(1500, 400),
            Base => pt(0, 0),
        };
        assert_eq!(got.position, at, "{row}");
    }
}

#[test]
fn alternating_dpi_stops_after_one_round_trip() {
    let mut clip = ClipState::default();
    let seats = [192, 96, 192, 96, 192, 96].map(|dpi| {
        let size = if dpi == 192 { TOO_WIDE } else { FITS };
        let got = resit(
            &canon_frames(),
            &["--origin=tl"],
            Some(NEAR_RIGHT_EDGE),
            size,
            dpi,
            clip,
        );
        clip = got.clip;
        got.seated
    });
    use SeatedOn::{Base, Target};
    assert_eq!(seats, [Base, Target, Base, Base, Base, Base]);
    assert_eq!(clip, ClipState::Held);
}

#[test]
fn three_dpi_cycle_stops_after_one_round_trip() {
    let mut clip = ClipState::default();
    let seats = [192, 144, 96].repeat(3).into_iter().map(|dpi| {
        let size = if dpi == 96 { FITS } else { TOO_WIDE };
        let got = resit(
            &canon_frames(),
            &["--origin=tl"],
            Some(NEAR_RIGHT_EDGE),
            size,
            dpi,
            clip,
        );
        clip = got.clip;
        got.seated
    });
    use SeatedOn::{Base, Target};
    assert_eq!(
        seats.collect::<Vec<_>>(),
        [Base, Base, Target, Base, Base, Base, Base, Base, Base]
    );
    assert_eq!(clip, ClipState::Held);
}

#[test]
fn moving_to_a_lower_dpi_monitor_ends_on_the_target() {
    let high_dpi = MonitorFrame {
        dpi: 192,
        ..frame(1, rect(0, 0, 1920, 1080), true)
    };
    let frames = [high_dpi, frame(2, rect(1920, 0, 3840, 1080), false)];
    let step = |size, dpi, clip| {
        let target = Some(rect(3500, 400, 3800, 900));
        resit(&frames, &["--origin=tl"], target, size, dpi, clip)
    };
    let first = step(SizePx { w: 400, h: 600 }, 192, ClipState::Clear);
    assert_eq!(first.seated, SeatedOn::Base);
    assert_eq!(first.monitor.id, MonitorId(2));
    let second = step(FITS, 96, first.clip);
    assert_eq!(second.seated, SeatedOn::Target);
    assert_eq!(second.position, pt(3500, 400));
    let third = step(FITS, 96, second.clip);
    assert_eq!(third.seated, SeatedOn::Target);
}

#[test]
fn size_change_at_the_same_dpi_returns_to_the_target_every_time() {
    let mut clip = ClipState::default();
    for (size, seated) in [
        (TOO_WIDE, SeatedOn::Base),
        (FITS, SeatedOn::Target),
        (TOO_WIDE, SeatedOn::Base),
        (FITS, SeatedOn::Target),
    ] {
        let got = resit(
            &canon_frames(),
            &["--origin=tl"],
            Some(NEAR_RIGHT_EDGE),
            size,
            96,
            clip,
        );
        assert_eq!(got.seated, seated);
        clip = got.clip;
    }
    assert_eq!(clip, ClipState::Clear);
}

#[test]
fn unchecked_seats_reset_the_clip_state() {
    for (tokens, target) in [
        (&["--origin=tl"][..], None),
        (&["--origin=tl", "--target=fix"][..], Some(NEAR_RIGHT_EDGE)),
    ] {
        let got = resit(&canon_frames(), tokens, target, FITS, 96, ClipState::Held);
        assert_eq!((got.clip, got.seated), (ClipState::Clear, SeatedOn::Base));
    }
}
