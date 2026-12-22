//! 相手の窓を持つお座りの状態（座る所・面のお座りの点・控えたモニタ・見切れの状態・確定の時期・記録）を、画面なしの World で固定する。

use std::collections::BTreeMap;
use std::path::PathBuf;

use areka_emo_compose::ScaleRatio;
use areka_emo_present::presenter::ShownOsuwariPoint;
use bevy_ecs::prelude::*;
use log_capture_kit::capture;
use wintf::ecs::window::WindowId;
use wintf::ecs::{DPI, Point};

use super::test_support::{fake_handle, position_of, rect, window_pos_sized};
use super::{
    Anchored, AxisRatio, BalloonFollow, CharWindowMarker, ClipState, DpiSyncHold, MonitorDpiEntry,
    MonitorDpiTable, MonitorId, MonitorSnapshot, OffsetBase, OsuwariSeat, PlaceCause,
    PlacementRoute, SeatTarget, SeatedOn, ShownShellScale, commit_osuwari_move, place_anchored,
    resit_osuwari, resize_window_to,
};
use crate::osuwari_args::{OsuwariSpec, parse_osuwari_tokens};
use crate::reseed::BalloonPlacementInputs;
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{Anchor, PointPx, RectPx, SizePx};
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use crate::seat_windows::put_seat_state;
use crate::shared_test_support::{events_with, one_event_with};
use crate::source::{DescriptSource, GhostTitles};
use crate::spawn::GhostWindowMarker;
use crate::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};

const FITS: SizePx = SizePx { w: 200, h: 300 };
const TOO_WIDE: SizePx = SizePx { w: 500, h: 300 };
const APP: RectPx = rect_px(400, 400, 1000, 900);
/// `APP` の中央に足元の中央を重ねた位置。
const ON_APP: PointPx = PointPx { x: 600, y: 350 };
/// 2 枚目のモニタの右端の近く。左上をそろえると `FITS` は収まり `TOO_WIDE` は見切れる。
const NEAR_RIGHT_EDGE: RectPx = rect_px(3420, 400, 3820, 900);
const TOP_LEFT: &[&str] = &["--origin=tl"];
const SEAT_M2: Point = Point { x: 2780, y: 220 };
const RAW: PointPx = PointPx { x: 100, y: 100 };

const fn rect_px(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
    RectPx {
        left,
        top,
        right,
        bottom,
    }
}

fn on(id: isize, frame: RectPx) -> Option<SeatTarget> {
    Some(SeatTarget {
        id: WindowId(id),
        frame,
    })
}

fn spec_of(tokens: &[&str]) -> OsuwariSpec {
    let (spec, notes) = parse_osuwari_tokens(tokens);
    assert!(notes.is_empty(), "{tokens:?}: {notes:?}");
    spec
}

fn new_world() -> (World, GhostSeatId) {
    let mut world = World::new();
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![rect(0, 0, 1920, 1040), rect(1920, 0, 3840, 1040)],
    });
    world.insert_resource(MonitorDpiTable {
        entries: [0, 1920]
            .into_iter()
            .enumerate()
            .map(|(i, left)| MonitorDpiEntry {
                bounds: rect(left, 0, left + 1920, 1080),
                dpi: 96,
                handle: i as isize + 1,
                is_primary: i == 0,
            })
            .collect(),
    });
    let names = GhostSeatNames {
        name: "G".to_owned(),
        sakura_name: String::new(),
    };
    let seat = GhostSeatIndex::allocate(&mut world, names).0;
    put_seat_state(
        &mut world,
        seat,
        DefaultPlacementBasis {
            source: DescriptSource {
                ghost_kv: BTreeMap::new(),
                shell_kv: BTreeMap::new(),
                shell_dir: PathBuf::from("shell/master"),
                titles: GhostTitles::from_scope_titles([(0, "s".to_owned())]),
            },
            balloon: BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: Default::default(),
            },
            shiori_kv: BTreeMap::new(),
        },
    );
    (world, seat)
}

fn spawn_char(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    tokens: &[&str],
    target: Option<SeatTarget>,
) -> Entity {
    world
        .spawn((
            GhostWindowMarker { seat },
            CharWindowMarker { scope },
            Anchored(Anchor::Osuwari),
            window_pos_sized(RAW.x, RAW.y, FITS.w, FITS.h),
            fake_handle(0x1000 + scope),
            DPI::from_dpi(96, 96),
            ShownShellScale(ScaleRatio::ONE),
            OsuwariSeat {
                target,
                ..OsuwariSeat::new(spec_of(tokens))
            },
        ))
        .id()
}

fn rig(tokens: &[&str], target: Option<SeatTarget>) -> (World, Entity) {
    let (mut world, seat) = new_world();
    let window = spawn_char(&mut world, seat, 0, tokens, target);
    (world, window)
}

fn state(world: &World, window: Entity) -> &OsuwariSeat {
    world.get::<OsuwariSeat>(window).unwrap()
}

fn sat(world: &World, window: Entity) -> (SeatedOn, ClipState) {
    let seat = state(world, window);
    (seat.seated, seat.clip)
}

fn retarget(world: &mut World, window: Entity, target: Option<SeatTarget>) {
    world.get_mut::<OsuwariSeat>(window).unwrap().target = target;
}

fn resit(world: &mut World, window: Entity) -> bool {
    resit_osuwari(world, window, false, PlacementRoute::Resnap)
}

fn at(p: PointPx) -> Point {
    Point { x: p.x, y: p.y }
}

/// 窓の DPI・大きさ・表示に掛けた k（96 を 1 とする）で 1 回計算した後の、座っている所と見切れの状態。
fn compute(
    world: &mut World,
    window: Entity,
    dpi: u16,
    size: SizePx,
    k: u32,
) -> (SeatedOn, ClipState) {
    world.entity_mut(window).insert((
        DPI::from_dpi(dpi, dpi),
        ShownShellScale(ScaleRatio::new(k, 1).unwrap()),
    ));
    let _ = place_anchored(world, window, Anchor::Osuwari, RAW, size, PlaceCause::Resit);
    sat(world, window)
}

#[test]
fn a_window_with_a_target_sits_on_it_and_records_the_change_once() {
    let (mut world, window) = rig(&[], on(500, APP));

    let (_, events) = capture(|| {
        assert!(resit(&mut world, window));
        assert!(!resit(&mut world, window));
    });

    assert_eq!(position_of(&world, window), at(ON_APP));
    assert_eq!(sat(&world, window), (SeatedOn::Target, ClipState::Clear));
    let seated = one_event_with(&events, "osuwari_seated");
    assert_eq!(seated.level, tracing::Level::INFO);
    assert_eq!(seated.field_str("on"), Some("target"));
    for (name, value) in [
        ("scope", "0"),
        ("clip", "Clear"),
        ("x", "600"),
        ("y", "350"),
        ("w", "200"),
        ("h", "300"),
    ] {
        assert_eq!(seated.field(name), Some(value), "{name}: {seated:?}");
    }
    for name in ["seat", "ghost", "target"] {
        assert!(seated.field(name).is_some(), "{name}: {seated:?}");
    }
}

#[test]
fn a_seat_without_a_target_records_no_seat_change() {
    let (mut world, window) = rig(&[], None);

    let (_, events) = capture(|| resit(&mut world, window));

    assert!(events_with(&events, "osuwari_seated").is_empty());
    assert_eq!(sat(&world, window), (SeatedOn::Base, ClipState::Clear));
}

#[test]
fn each_scope_sits_on_its_own_target() {
    let (mut world, seat) = new_world();
    let sakura = spawn_char(&mut world, seat, 0, TOP_LEFT, on(500, APP));
    let kero = spawn_char(&mut world, seat, 1, TOP_LEFT, on(501, NEAR_RIGHT_EDGE));

    assert!(resit(&mut world, sakura));
    assert!(resit(&mut world, kero));

    assert_eq!(position_of(&world, sakura), Point { x: 400, y: 400 });
    assert_eq!(position_of(&world, kero), Point { x: 3420, y: 400 });
}

#[test]
fn losing_the_target_picks_the_monitor_the_window_is_on_and_keeps_it() {
    let (mut world, window) = rig(&[], None);
    assert!(resit(&mut world, window));
    assert_eq!(
        state(&world, window).monitor.map(|m| m.id),
        Some(MonitorId(1))
    );

    retarget(&mut world, window, on(500, NEAR_RIGHT_EDGE));
    assert!(resit(&mut world, window));
    assert_eq!(state(&world, window).monitor, None);

    retarget(&mut world, window, None);
    assert!(resit(&mut world, window));
    assert_eq!(position_of(&world, window), SEAT_M2);
    assert_eq!(
        state(&world, window).monitor.map(|m| m.id),
        Some(MonitorId(2))
    );
    assert_eq!(sat(&world, window), (SeatedOn::Base, ClipState::Clear));
}

#[test]
fn a_window_whose_center_is_below_the_screen_stays_on_its_monitor_when_the_target_is_lost() {
    let maximized = rect_px(1920, 0, 3840, 1040);
    let (mut world, window) = rig(
        &["--origin=tr", "--y=-90", "--side=bottom"],
        on(500, maximized),
    );
    assert!(resit(&mut world, window));
    let seated = Point { x: 3640, y: 950 };
    assert_eq!(position_of(&world, window), seated);

    retarget(&mut world, window, None);
    let ((), events) = capture(|| {
        resit(&mut world, window);
    });

    assert_eq!(position_of(&world, window), seated);
    assert_eq!(
        state(&world, window).monitor.map(|m| m.id),
        Some(MonitorId(2))
    );
    assert!(events_with(&events, "osuwari_monitor_replaced").is_empty());
}

#[test]
fn a_clipped_window_returns_to_its_target_when_its_size_changes() {
    let (mut world, window) = rig(TOP_LEFT, on(500, NEAR_RIGHT_EDGE));

    assert!(resize_window_to(
        &mut world,
        window,
        TOO_WIDE,
        PlacementRoute::Resnap
    ));
    assert_eq!(position_of(&world, window), Point { x: 1920, y: 0 });
    assert_eq!(
        sat(&world, window),
        (SeatedOn::Base, ClipState::Clipped { dpi: 96 })
    );

    assert!(resize_window_to(
        &mut world,
        window,
        FITS,
        PlacementRoute::Resnap
    ));
    assert_eq!(position_of(&world, window), Point { x: 3420, y: 400 });
    assert_eq!(sat(&world, window), (SeatedOn::Target, ClipState::Clear));
}

#[test]
fn a_dpi_round_trip_returns_to_the_target_once_and_then_stays_on_the_base() {
    let (mut world, window) = rig(TOP_LEFT, on(500, NEAR_RIGHT_EDGE));

    let steps = [
        (192, TOO_WIDE, 2),
        (96, FITS, 1),
        (192, TOO_WIDE, 2),
        (96, FITS, 1),
    ]
    .map(|(dpi, size, k)| compute(&mut world, window, dpi, size, k));

    assert_eq!(
        steps,
        [
            (SeatedOn::Base, ClipState::Clipped { dpi: 192 }),
            (SeatedOn::Target, ClipState::Returned { clipped_dpi: 192 }),
            (SeatedOn::Base, ClipState::Held),
            (SeatedOn::Base, ClipState::Held),
        ]
    );
}

#[test]
fn a_calculation_before_the_new_size_lands_does_not_hide_the_round_trip() {
    let (mut world, window) = rig(TOP_LEFT, on(500, NEAR_RIGHT_EDGE));
    compute(&mut world, window, 192, TOO_WIDE, 2);
    compute(&mut world, window, 96, TOO_WIDE, 2);
    let returned = compute(&mut world, window, 96, FITS, 1);

    let early = compute(&mut world, window, 192, FITS, 1);
    let landed = compute(&mut world, window, 192, TOO_WIDE, 2);

    assert_eq!(
        early, returned,
        "DPI だけが先に変わった計算は状態を進めない"
    );
    assert_eq!(landed, (SeatedOn::Base, ClipState::Held));
}

#[test]
fn a_calculation_before_the_new_scale_lands_does_not_hide_the_round_trip() {
    // 幅 300 は k = 1 のずれ 100 なら収まり、k = 2 のずれ 200 なら見切れる。
    let wide = SizePx { w: 300, h: 300 };
    let narrow = SizePx { w: 150, h: 150 };
    let (mut world, window) = rig(&["--origin=tl", "--x=100"], on(500, NEAR_RIGHT_EDGE));
    assert_eq!(
        compute(&mut world, window, 192, wide, 2),
        (SeatedOn::Base, ClipState::Clipped { dpi: 192 })
    );
    let returned = compute(&mut world, window, 96, narrow, 1);
    assert_eq!(
        returned,
        (SeatedOn::Target, ClipState::Returned { clipped_dpi: 192 })
    );

    let early = compute(&mut world, window, 192, wide, 1);
    let landed = compute(&mut world, window, 192, wide, 2);

    assert_eq!(early, returned, "k だけが古い計算は状態を進めない");
    assert_eq!(landed, (SeatedOn::Base, ClipState::Held));
}

#[test]
fn the_clip_state_waits_while_the_window_waits_for_the_monitor_table() {
    let (mut world, window) = rig(TOP_LEFT, on(500, NEAR_RIGHT_EDGE));
    world
        .entity_mut(window)
        .insert(DpiSyncHold { since_frame: 0 });

    assert_eq!(
        compute(&mut world, window, 192, TOO_WIDE, 2),
        (SeatedOn::Base, ClipState::Clear)
    );

    world.entity_mut(window).remove::<DpiSyncHold>();
    assert_eq!(
        compute(&mut world, window, 192, TOO_WIDE, 2),
        (SeatedOn::Base, ClipState::Clipped { dpi: 192 })
    );
}

#[test]
fn a_window_not_redrawn_at_its_dpi_still_moves_between_target_and_base_and_recovers() {
    let (mut world, window) = rig(TOP_LEFT, on(500, NEAR_RIGHT_EDGE));

    assert_eq!(
        compute(&mut world, window, 192, FITS, 1),
        (SeatedOn::Target, ClipState::Clear)
    );
    retarget(&mut world, window, on(500, rect_px(3700, 400, 3820, 900)));
    assert_eq!(
        compute(&mut world, window, 192, FITS, 1),
        (SeatedOn::Base, ClipState::Clear)
    );
    retarget(&mut world, window, on(500, NEAR_RIGHT_EDGE));
    assert_eq!(
        compute(&mut world, window, 192, FITS, 1),
        (SeatedOn::Target, ClipState::Clear)
    );

    assert_eq!(
        compute(&mut world, window, 192, TOO_WIDE, 2),
        (SeatedOn::Base, ClipState::Clipped { dpi: 192 }),
        "描き直して k がそろえば進む"
    );
}

#[test]
fn a_window_that_cannot_tell_its_scale_still_advances_the_clip_state() {
    let place = |world: &mut World, window: Entity, size: SizePx| {
        let _ = place_anchored(world, window, Anchor::Osuwari, RAW, size, PlaceCause::Resit);
        state(world, window).clip
    };

    let (mut world, window) = rig(TOP_LEFT, on(500, NEAR_RIGHT_EDGE));
    world.entity_mut(window).remove::<ShownShellScale>();
    let steps = [(192, TOO_WIDE), (96, FITS), (192, TOO_WIDE)].map(|(dpi, size)| {
        world.entity_mut(window).insert(DPI::from_dpi(dpi, dpi));
        place(&mut world, window, size)
    });
    assert_eq!(
        steps,
        [
            ClipState::Clipped { dpi: 192 },
            ClipState::Returned { clipped_dpi: 192 },
            ClipState::Held,
        ],
        "まだ一度も着地していない窓"
    );

    let (mut world, window) = rig(TOP_LEFT, on(500, NEAR_RIGHT_EDGE));
    world.entity_mut(window).remove::<DPI>();
    assert_eq!(
        place(&mut world, window, TOO_WIDE),
        ClipState::Clipped { dpi: 0 },
        "DPI の無い窓"
    );
}

#[test]
fn the_balloon_and_the_group_follow_a_window_that_moves_to_a_new_target() {
    let (mut world, seat) = new_world();
    let window = spawn_char(&mut world, seat, 0, &[], on(500, APP));
    assert!(resit(&mut world, window));
    let balloon = world
        .spawn((
            fake_handle(0x2000),
            window_pos_sized(ON_APP.x - 150, ON_APP.y + 50, 100, 80),
        ))
        .id();
    world.entity_mut(window).insert(BalloonFollow::new(
        balloon,
        OffsetBase::unpinned(PointPx { x: -150, y: 50 }),
    ));
    let partner = world
        .spawn((
            GhostWindowMarker { seat },
            CharWindowMarker { scope: 1 },
            Anchored(Anchor::Free),
            window_pos_sized(1200, 500, FITS.w, FITS.h),
            fake_handle(0x3000),
        ))
        .id();
    seed_sticky_descript(&mut world, seat, None);
    assert!(apply_set_sticky(
        &mut world,
        seat,
        &["0".into(), "1".into()]
    ));

    let moved = RectPx {
        left: APP.left + 40,
        right: APP.right + 40,
        ..APP
    };
    retarget(&mut world, window, on(501, moved));
    assert!(resit(&mut world, window));

    assert_eq!(
        [window, balloon, partner].map(|w| position_of(&world, w)),
        [
            Point { x: 640, y: 350 },
            Point { x: 490, y: 400 },
            Point { x: 1240, y: 500 },
        ]
    );
}

#[test]
fn a_script_move_settles_where_it_sits_only_after_the_write() {
    let (mut world, window) = rig(&["--origin=tl", "--xmove"], on(500, NEAR_RIGHT_EDGE));
    let raw = PointPx { x: 3500, y: 0 };

    let (placed, events) = capture(|| {
        place_anchored(
            &mut world,
            window,
            Anchor::Osuwari,
            raw,
            FITS,
            PlaceCause::Script,
        )
    });
    assert_eq!(placed.position, PointPx { x: 3500, y: 400 });
    assert_eq!(sat(&world, window), (SeatedOn::Base, ClipState::Clear));
    assert!(events_with(&events, "osuwari_seated").is_empty());

    let (_, events) =
        capture(|| commit_osuwari_move(&mut world, window, placed.commit.expect("台本の原因")));
    assert_eq!(sat(&world, window), (SeatedOn::Target, ClipState::Clear));
    assert_eq!(
        one_event_with(&events, "osuwari_seated").field("x"),
        Some("3500")
    );

    let clipped = place_anchored(
        &mut world,
        window,
        Anchor::Osuwari,
        raw,
        TOO_WIDE,
        PlaceCause::Script,
    );
    assert_eq!(sat(&world, window), (SeatedOn::Target, ClipState::Clear));
    commit_osuwari_move(&mut world, window, clipped.commit.expect("台本の原因"));
    assert_eq!(
        sat(&world, window),
        (SeatedOn::Base, ClipState::Clipped { dpi: 96 })
    );
}

#[test]
fn a_script_move_whose_target_changed_on_the_way_keeps_the_new_clip_state() {
    let (mut world, window) = rig(&["--origin=tl", "--xmove"], on(500, NEAR_RIGHT_EDGE));
    world.get_mut::<OsuwariSeat>(window).unwrap().clip = ClipState::Held;
    let placed = place_anchored(
        &mut world,
        window,
        Anchor::Osuwari,
        PointPx { x: 2000, y: 0 },
        FITS,
        PlaceCause::Script,
    );

    {
        let mut seat = world.get_mut::<OsuwariSeat>(window).unwrap();
        seat.target = on(500, APP);
        seat.clip = ClipState::Clear;
        seat.seated = SeatedOn::Target;
    }
    commit_osuwari_move(&mut world, window, placed.commit.expect("台本の原因"));

    assert_eq!(sat(&world, window), (SeatedOn::Target, ClipState::Clear));
    let seat = state(&world, window);
    assert_eq!(
        (seat.ratio.x, seat.last_placed),
        (
            Some(AxisRatio {
                offset: 80,
                range: 1720,
            }),
            Some(placed.position),
        ),
        "比率と前回の位置は確定する"
    );

    assert!(resit(&mut world, window));
    assert_eq!(state(&world, window).seated, SeatedOn::Target);
    assert_eq!(position_of(&world, window).y, APP.top);
}

/// 原寸の 2 倍で `FITS` になる面の点。
fn half_native(x: Option<i32>, y: Option<i32>) -> ShownOsuwariPoint {
    ShownOsuwariPoint {
        native: (100, 150),
        x,
        y,
        mirrored: (false, false),
    }
}

/// 点の部品を付けた窓を 1 回座らせた位置と座る所。
fn seat_with_point(
    tokens: &[&str],
    target: Option<SeatTarget>,
    point: ShownOsuwariPoint,
) -> (Point, SeatedOn) {
    let (mut world, window) = rig(tokens, target);
    world.entity_mut(window).insert(point);
    assert!(resit(&mut world, window));
    (position_of(&world, window), state(&world, window).seated)
}

#[test]
fn the_surface_point_is_used_on_the_target_and_on_the_base() {
    let point = half_native(Some(30), Some(100));

    assert_eq!(
        seat_with_point(&[], on(500, APP), point),
        (Point { x: 640, y: 450 }, SeatedOn::Target)
    );
    assert_eq!(
        seat_with_point(&[], None, point),
        (Point { x: 900, y: 320 }, SeatedOn::Base)
    );
}

#[test]
fn the_surface_point_decides_the_clip_and_the_retry_on_the_base() {
    let left_of_the_window = half_native(Some(-50), None);

    assert_eq!(
        seat_with_point(&[], on(500, NEAR_RIGHT_EDGE), left_of_the_window),
        (Point { x: 2980, y: 220 }, SeatedOn::Base)
    );
    assert_eq!(
        seat_with_point(&["--noclip"], on(500, NEAR_RIGHT_EDGE), left_of_the_window),
        (Point { x: 3720, y: 350 }, SeatedOn::Target)
    );
}

#[test]
fn an_unwritten_axis_keeps_the_bottom_center_even_when_flipped() {
    let flipped = |x, y| ShownOsuwariPoint {
        mirrored: (true, true),
        ..half_native(x, y)
    };
    for (point, expected) in [
        (half_native(Some(30), None), (640, 350)),
        (half_native(None, Some(100)), (600, 450)),
        (half_native(None, None), (600, 350)),
        (flipped(Some(30), None), (560, 350)),
        (flipped(None, Some(100)), (600, 550)),
        (flipped(None, None), (600, 350)),
    ] {
        let (got, _) = seat_with_point(&[], on(500, APP), point);
        assert_eq!((got.x, got.y), expected, "{point:?}");
    }
}

#[test]
fn a_surface_without_a_native_size_keeps_the_bottom_center() {
    let empty = ShownOsuwariPoint {
        native: (0, 0),
        ..half_native(Some(30), Some(100))
    };

    assert_eq!(seat_with_point(&[], on(500, APP), empty).0, at(ON_APP));
}

#[test]
fn only_the_osuwari_origin_uses_the_surface_point() {
    let point = half_native(Some(30), Some(100));

    for (tokens, expected) in [
        (&["--origin=base.base"], (600, 350)),
        (&["--origin=center.bottom"], (600, 600)),
        (&["--origin=osuwari.base"], (640, 350)),
        (&["--origin=base.osuwari"], (600, 450)),
    ] {
        let (got, _) = seat_with_point(tokens, on(500, APP), point);
        assert_eq!((got.x, got.y), expected, "{tokens:?}");
    }
}

#[test]
fn the_offset_ignores_the_tag_scale_that_enlarged_the_window() {
    let point = half_native(Some(30), Some(100));

    let (got, _) = seat_with_point(&["--x=10", "--y=-20"], on(500, APP), point);

    assert_eq!(got, Point { x: 650, y: 430 });
}
