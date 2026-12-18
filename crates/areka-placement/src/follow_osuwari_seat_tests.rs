//! 位置を書く道の振り分け口・お座りの状態の書き換え・組の子・記録の語を、画面なしの World で固定する。

use std::collections::BTreeMap;
use std::path::PathBuf;

use areka_emo_compose::ScaleRatio;
use areka_emo_present::DisplayZoom;
use bevy_ecs::prelude::*;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::{DPI, Point, WindowHidden};

use super::test_support::{fake_handle, position_of, rect, window_pos_sized};
use super::{
    Anchored, AxisRatio, AxisRatios, BalloonFollow, CharWindowMarker, GuardPolicy, MonitorDpiEntry,
    MonitorDpiTable, MonitorId, MonitorKey, MonitorSnapshot, OffsetBase, OsuwariSeat, PlaceCause,
    Placed, PlacementRoute, ShownShellScale, apply_char_shift, commit_osuwari_move,
    is_sticky_child, place_anchored, project_anchor, resize_window_to,
};
use crate::display_scaling::DisplayScaling;
use crate::osuwari_args::OsuwariSpec;
use crate::reseed::BalloonPlacementInputs;
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{Anchor, PointPx, RectPx, SizePx};
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use crate::seat_windows::put_seat_state;
use crate::shared_test_support::events_with;
use crate::source::{DescriptSource, GhostTitles};
use crate::spawn::GhostWindowMarker;
use crate::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};

const SIZE: SizePx = SizePx { w: 200, h: 300 };
/// 主モニタの作業領域の中央に足元の中央を重ねた位置。
const SEAT_M1: PointPx = PointPx { x: 860, y: 220 };
/// 右のモニタの作業領域の中央に足元の中央を重ねた位置。
const SEAT_M2: PointPx = PointPx { x: 2780, y: 220 };

fn m1_bounds() -> RectPx {
    rect(0, 0, 1920, 1080)
}

fn m2_bounds() -> RectPx {
    rect(1920, 0, 3840, 1080)
}

fn install_monitors(world: &mut World) {
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![rect(0, 0, 1920, 1040), rect(1920, 0, 3840, 1040)],
    });
    world.insert_resource(MonitorDpiTable {
        entries: vec![
            MonitorDpiEntry {
                bounds: m1_bounds(),
                dpi: 96,
                handle: 1,
                is_primary: true,
            },
            MonitorDpiEntry {
                bounds: m2_bounds(),
                dpi: 96,
                handle: 2,
                is_primary: false,
            },
        ],
    });
}

fn new_seat(world: &mut World) -> GhostSeatId {
    let names = GhostSeatNames {
        name: "G".to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn spawn_char(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    pos: (i32, i32),
    state: Option<OsuwariSeat>,
) -> Entity {
    let mut window = world.spawn((
        GhostWindowMarker { seat },
        CharWindowMarker { scope },
        Anchored(Anchor::Osuwari),
        window_pos_sized(pos.0, pos.1, SIZE.w, SIZE.h),
        ShownShellScale(ScaleRatio::ONE),
    ));
    if let Some(state) = state {
        window.insert(state);
    }
    window.id()
}

fn rig(state: Option<OsuwariSeat>) -> (World, GhostSeatId, Entity) {
    let mut world = World::new();
    install_monitors(&mut world);
    let seat = new_seat(&mut world);
    let window = spawn_char(&mut world, seat, 0, (100, 100), state);
    (world, seat, window)
}

fn sitting() -> Option<OsuwariSeat> {
    Some(OsuwariSeat::new(OsuwariSpec::default()))
}

fn x_movable() -> Option<OsuwariSeat> {
    Some(OsuwariSeat::new(OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    }))
}

fn state(world: &World, window: Entity) -> OsuwariSeat {
    world.get::<OsuwariSeat>(window).cloned().unwrap()
}

fn place(world: &mut World, window: Entity, raw: PointPx, cause: PlaceCause) -> Placed {
    place_anchored(world, window, Anchor::Osuwari, raw, SIZE, cause)
}

fn kept(raw: PointPx) -> Placed {
    Placed {
        position: raw,
        guard: GuardPolicy::Skip,
        commit: None,
    }
}

fn assert_who(event: &CapturedEvent) {
    assert!(
        ["seat", "ghost", "scope"]
            .iter()
            .all(|name| event.field(name).is_some()),
        "{event:?}"
    );
}

const RAW: PointPx = PointPx { x: 100, y: 100 };

#[test]
fn edges_and_free_take_the_edge_projection_and_the_guard() {
    let (mut world, _, window) = rig(None);
    let raw = PointPx { x: 500, y: 400 };
    for anchor in [
        Anchor::Top,
        Anchor::Bottom,
        Anchor::Left,
        Anchor::Right,
        Anchor::Free,
    ] {
        let expected = project_anchor(anchor, raw, SIZE, world.get_resource::<MonitorSnapshot>());
        assert_eq!(
            place_anchored(&mut world, window, anchor, raw, SIZE, PlaceCause::Resit),
            Placed {
                position: expected,
                guard: GuardPolicy::Apply,
                commit: None,
            },
            "{anchor:?}"
        );
    }
}

#[test]
fn an_osuwari_window_sits_without_the_guard_and_keeps_its_monitor_and_last_position() {
    let (mut world, _, window) = rig(sitting());

    let placed = place(&mut world, window, RAW, PlaceCause::Resit);

    assert_eq!(
        placed,
        Placed {
            position: SEAT_M1,
            guard: GuardPolicy::Skip,
            commit: None,
        }
    );
    let seat = state(&world, window);
    assert_eq!(
        (seat.monitor, seat.last_placed),
        (
            Some(MonitorKey {
                id: MonitorId(1),
                bounds: m1_bounds(),
            }),
            Some(SEAT_M1),
        )
    );
}

#[test]
fn a_drag_sits_on_the_monitor_under_the_cursor() {
    let (mut world, _, window) = rig(sitting());
    let _ = place(&mut world, window, RAW, PlaceCause::Resit);

    let placed = place(
        &mut world,
        window,
        PointPx { x: 2400, y: 500 },
        PlaceCause::Drag {
            cursor: PointPx { x: 2500, y: 500 },
        },
    );

    assert_eq!(placed.position, SEAT_M2);
    assert_eq!(
        state(&world, window).monitor,
        Some(MonitorKey {
            id: MonitorId(2),
            bounds: m2_bounds(),
        })
    );
}

#[test]
fn a_script_move_commits_the_ratio_and_last_position_only_after_the_write() {
    let (mut world, _, window) = rig(x_movable());
    let _ = place(&mut world, window, RAW, PlaceCause::Resit);
    let moved = PointPx { x: 300, y: 220 };

    let placed = place(
        &mut world,
        window,
        PointPx { x: 300, y: 0 },
        PlaceCause::Script,
    );

    assert_eq!(placed.position, moved);
    let before = state(&world, window);
    assert_eq!(
        (before.ratio, before.last_placed),
        (AxisRatios::default(), Some(SEAT_M1)),
        "書き込みが通るまでは前の値のまま"
    );
    commit_osuwari_move(
        &mut world,
        window,
        placed.commit.expect("台本の原因は確定を返す"),
    );
    let after = state(&world, window);
    assert_eq!(
        (after.ratio.x, after.last_placed),
        (
            Some(AxisRatio {
                offset: 300,
                range: 1720,
            }),
            Some(moved),
        )
    );
}

#[test]
fn a_drag_commits_at_once_and_a_pattern_move_does_not_remember_the_ratio() {
    let (mut world, _, window) = rig(x_movable());
    let _ = place(&mut world, window, RAW, PlaceCause::Resit);

    let pattern = place(
        &mut world,
        window,
        PointPx { x: 300, y: 0 },
        PlaceCause::Pattern,
    );
    assert_eq!(
        (
            pattern.position,
            pattern.commit,
            state(&world, window).ratio
        ),
        (PointPx { x: 300, y: 220 }, None, AxisRatios::default())
    );

    let drag = place(
        &mut world,
        window,
        PointPx { x: 500, y: 0 },
        PlaceCause::Drag {
            cursor: PointPx { x: 600, y: 100 },
        },
    );
    assert_eq!(drag.commit, None);
    assert_eq!(
        state(&world, window).ratio.x,
        Some(AxisRatio {
            offset: 500,
            range: 1720,
        })
    );
}

#[test]
fn an_osuwari_window_without_its_state_is_logged_and_left_alone() {
    let (mut world, _, window) = rig(None);

    let (placed, events) = capture(|| place(&mut world, window, RAW, PlaceCause::Resit));

    assert_eq!(placed, kept(RAW));
    let missing = events_with(&events, "osuwari_seat_missing");
    assert_eq!(missing.len(), 1, "{events:?}");
    assert_eq!(missing[0].level, tracing::Level::WARN);
    assert_who(missing[0]);
}

#[test]
fn the_smallest_scope_of_a_group_is_the_parent_and_ungrouped_windows_are_not_children() {
    let mut world = World::new();
    let seat = new_seat(&mut world);
    assert!(!is_sticky_child(&world, seat, 1), "帳簿が無い");
    seed_sticky_descript(&mut world, seat, None);
    assert!(apply_set_sticky(
        &mut world,
        seat,
        &["2".into(), "1".into()]
    ));

    assert_eq!(
        [0, 1, 2, 3].map(|scope| is_sticky_child(&world, seat, scope)),
        [false, false, true, false]
    );
}

#[test]
fn a_sticky_child_is_not_seated_and_is_logged_once() {
    let mut world = World::new();
    install_monitors(&mut world);
    let seat = new_seat(&mut world);
    let parent = spawn_char(&mut world, seat, 0, (100, 100), sitting());
    let child = spawn_char(&mut world, seat, 1, (400, 100), sitting());
    seed_sticky_descript(&mut world, seat, None);
    assert!(apply_set_sticky(
        &mut world,
        seat,
        &["0".into(), "1".into()]
    ));

    let (placed, events) = capture(|| {
        [
            place(&mut world, child, RAW, PlaceCause::Resit),
            place(&mut world, child, RAW, PlaceCause::Script),
        ]
    });

    assert_eq!(placed, [kept(RAW), kept(RAW)]);
    let noted = events_with(&events, "osuwari_sticky_child");
    assert_eq!(noted.len(), 1, "{events:?}");
    assert_who(noted[0]);
    let seat_state = state(&world, child);
    assert_eq!((seat_state.monitor, seat_state.last_placed), (None, None));
    assert_eq!(
        place(&mut world, parent, RAW, PlaceCause::Resit).position,
        SEAT_M1
    );
}

#[test]
fn a_lost_monitor_is_replaced_and_the_pick_is_logged() {
    let lost = MonitorKey {
        id: MonitorId(9),
        bounds: rect(5000, 0, 6000, 1000),
    };
    let cases = [
        ((2000, 100), SEAT_M2, "ContainsCenter"),
        ((-5000, 100), SEAT_M1, "Primary"),
    ];
    for (pos, seated, pick) in cases {
        let mut world = World::new();
        install_monitors(&mut world);
        let seat = new_seat(&mut world);
        let window = spawn_char(
            &mut world,
            seat,
            0,
            pos,
            Some(OsuwariSeat {
                monitor: Some(lost),
                ..OsuwariSeat::new(OsuwariSpec::default())
            }),
        );

        let (placed, events) = capture(|| {
            place(
                &mut world,
                window,
                PointPx { x: pos.0, y: pos.1 },
                PlaceCause::Resit,
            )
        });

        assert_eq!(placed.position, seated, "{pick}");
        let replaced = events_with(&events, "osuwari_monitor_replaced");
        assert_eq!(replaced.len(), 1, "{events:?}");
        assert_eq!(replaced[0].field("pick"), Some(pick));
        assert_who(replaced[0]);
    }
}

#[test]
fn a_kept_monitor_is_found_again_without_a_record() {
    let (mut world, _, window) = rig(sitting());
    let _ = place(&mut world, window, RAW, PlaceCause::Resit);

    let (_, events) = capture(|| place(&mut world, window, SEAT_M1, PlaceCause::Resit));

    assert!(events_with(&events, "osuwari_monitor_replaced").is_empty());
}

#[test]
fn no_monitor_or_an_unknown_size_refuses_and_logs() {
    let (mut world, _, window) = rig(sitting());
    let (placed, events) = capture(|| {
        place_anchored(
            &mut world,
            window,
            Anchor::Osuwari,
            RAW,
            SizePx { w: 0, h: 300 },
            PlaceCause::Resit,
        )
    });
    assert_eq!(placed, kept(RAW));
    let refused = events_with(&events, "osuwari_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].field("reason"), Some("NonPositiveSize"));
    assert_who(refused[0]);

    world.remove_resource::<MonitorDpiTable>();
    let (placed, events) = capture(|| place(&mut world, window, RAW, PlaceCause::Resit));
    assert_eq!(placed, kept(RAW));
    let refused = events_with(&events, "osuwari_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].field("reason"), Some("NoMonitor"));
    assert_eq!(state(&world, window).last_placed, None);
}

fn offset_spec() -> Option<OsuwariSeat> {
    Some(OsuwariSeat::new(OsuwariSpec {
        x: 10,
        y: -20,
        ..OsuwariSpec::default()
    }))
}

#[test]
fn the_offset_is_author_px_times_the_shown_scale() {
    let (mut world, _, window) = rig(offset_spec());
    world
        .entity_mut(window)
        .insert(ShownShellScale(ScaleRatio::new(3, 2).unwrap()));

    assert_eq!(
        place(&mut world, window, RAW, PlaceCause::Resit).position,
        PointPx {
            x: SEAT_M1.x + 15,
            y: SEAT_M1.y - 30,
        }
    );
}

#[test]
fn without_the_shown_scale_k_comes_from_the_window_dpi_the_seat_zoom_and_the_author_dpi() {
    let (mut world, seat, window) = rig(offset_spec());
    world
        .entity_mut(window)
        .remove::<ShownShellScale>()
        .insert(DPI::from_dpi(192, 192));
    put_seat_state(
        &mut world,
        seat,
        DisplayScaling {
            shell: DisplayZoom::new(150).unwrap(),
            ..DisplayScaling::default()
        },
    );
    put_seat_state(
        &mut world,
        seat,
        DefaultPlacementBasis {
            source: DescriptSource {
                ghost_kv: BTreeMap::new(),
                shell_kv: BTreeMap::from([("seriko.dpi".to_owned(), "96".to_owned())]),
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

    assert_eq!(
        place(&mut world, window, RAW, PlaceCause::Resit).position,
        PointPx {
            x: SEAT_M1.x + 30,
            y: SEAT_M1.y - 60,
        },
        "k = 192 ÷ 96 × 150%"
    );
}

// 大きさの変化の一本道（`resize_window_to`）を通る座り直し。

/// 主モニタで `SIZE` のまま座った窓に、新しい大きさで足元の中央を作業領域の中央へ重ねた位置。
const GROWN: SizePx = SizePx { w: 300, h: 400 };
const SEAT_M1_GROWN: PointPx = PointPx { x: 810, y: 120 };
const BALLOON_OFFSET: PointPx = PointPx { x: -150, y: 50 };

fn seated_window(world: &mut World, seat: GhostSeatId, scope: usize, state: OsuwariSeat) -> Entity {
    let window = spawn_char(world, seat, scope, (SEAT_M1.x, SEAT_M1.y), Some(state));
    world.entity_mut(window).insert(fake_handle(0x1000 + scope));
    window
}

fn seated_rig(state: OsuwariSeat) -> (World, GhostSeatId, Entity) {
    let mut world = World::new();
    install_monitors(&mut world);
    let seat = new_seat(&mut world);
    let window = seated_window(&mut world, seat, 0, state);
    (world, seat, window)
}

fn attach_balloon(world: &mut World, window: Entity) -> Entity {
    let balloon = world
        .spawn((
            fake_handle(0x2000),
            window_pos_sized(
                SEAT_M1.x + BALLOON_OFFSET.x,
                SEAT_M1.y + BALLOON_OFFSET.y,
                100,
                80,
            ),
        ))
        .id();
    world.entity_mut(window).insert(BalloonFollow::new(
        balloon,
        OffsetBase::unpinned(BALLOON_OFFSET),
    ));
    balloon
}

fn at(p: PointPx) -> Point {
    Point { x: p.x, y: p.y }
}

#[test]
fn an_osuwari_window_resits_in_the_same_call_on_a_surface_switch_and_a_scale_change() {
    for route in [PlacementRoute::Resnap, PlacementRoute::DpiReproject] {
        let (mut world, _, window) = seated_rig(OsuwariSeat::new(OsuwariSpec::default()));

        assert!(
            resize_window_to(&mut world, window, GROWN, route),
            "{route:?}"
        );

        assert_eq!(position_of(&world, window), at(SEAT_M1_GROWN), "{route:?}");
        assert_eq!(
            state(&world, window).last_placed,
            Some(SEAT_M1_GROWN),
            "{route:?}"
        );
    }
}

#[test]
fn an_osuwari_window_that_has_not_changed_is_not_written() {
    let (mut world, _, window) = seated_rig(OsuwariSeat::new(OsuwariSpec::default()));

    assert!(!resize_window_to(
        &mut world,
        window,
        SIZE,
        PlacementRoute::Resnap
    ));
    assert_eq!(position_of(&world, window), at(SEAT_M1));
}

#[test]
fn the_transition_guard_does_not_pull_an_osuwari_window_back_on_screen() {
    let (mut world, _, window) = seated_rig(OsuwariSeat::new(OsuwariSpec {
        x: 5000,
        ..OsuwariSpec::default()
    }));

    assert!(resize_window_to(
        &mut world,
        window,
        GROWN,
        PlacementRoute::Resnap
    ));

    assert_eq!(
        position_of(&world, window),
        at(PointPx {
            x: SEAT_M1_GROWN.x + 5000,
            y: SEAT_M1_GROWN.y,
        }),
        "どの作業領域にも掛からない位置へそのまま置く"
    );
}

#[test]
fn the_balloon_follows_an_osuwari_window_that_resits() {
    let (mut world, _, window) = seated_rig(OsuwariSeat::new(OsuwariSpec::default()));
    let balloon = attach_balloon(&mut world, window);

    assert!(resize_window_to(
        &mut world,
        window,
        GROWN,
        PlacementRoute::Resnap
    ));

    assert_eq!(
        position_of(&world, balloon),
        Point {
            x: SEAT_M1_GROWN.x + BALLOON_OFFSET.x,
            y: SEAT_M1_GROWN.y + BALLOON_OFFSET.y,
        }
    );
}

fn spawn_partner(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    anchor: Anchor,
    pos: (i32, i32),
) -> Entity {
    world
        .spawn((
            GhostWindowMarker { seat },
            CharWindowMarker { scope },
            Anchored(anchor),
            window_pos_sized(pos.0, pos.1, SIZE.w, SIZE.h),
            fake_handle(0x3000 + scope),
        ))
        .id()
}

#[test]
fn a_sticky_parent_that_resits_moves_its_children_except_along_their_anchored_axes() {
    let (mut world, seat, parent) = seated_rig(OsuwariSeat::new(OsuwariSpec::default()));
    let bottom = spawn_partner(&mut world, seat, 1, Anchor::Bottom, (400, 1040 - SIZE.h));
    let free = spawn_partner(&mut world, seat, 2, Anchor::Free, (1200, 500));
    seed_sticky_descript(&mut world, seat, None);
    assert!(apply_set_sticky(
        &mut world,
        seat,
        &["0".into(), "1".into(), "2".into()]
    ));
    let (dx, dy) = (SEAT_M1_GROWN.x - SEAT_M1.x, SEAT_M1_GROWN.y - SEAT_M1.y);

    assert!(resize_window_to(
        &mut world,
        parent,
        GROWN,
        PlacementRoute::Resnap
    ));

    assert_eq!(
        position_of(&world, bottom),
        Point {
            x: 400 + dx,
            y: 1040 - SIZE.h,
        },
        "下端の子は縦に動かない"
    );
    assert_eq!(
        position_of(&world, free),
        Point {
            x: 1200 + dx,
            y: 500 + dy,
        }
    );
}

#[test]
fn a_window_hidden_by_rotation_is_written_by_the_same_path_and_does_not_move_when_shown() {
    let (mut world, _, window) = seated_rig(OsuwariSeat::new(OsuwariSpec::default()));
    world.entity_mut(window).insert(WindowHidden);

    assert!(resize_window_to(
        &mut world,
        window,
        GROWN,
        PlacementRoute::Resnap
    ));
    assert_eq!(position_of(&world, window), at(SEAT_M1_GROWN));

    world.entity_mut(window).remove::<WindowHidden>();
    assert!(!resize_window_to(
        &mut world,
        window,
        GROWN,
        PlacementRoute::Resnap
    ));
    assert_eq!(position_of(&world, window), at(SEAT_M1_GROWN));
}

#[test]
fn a_surface_move_returns_the_fixed_axis_and_does_not_remember_the_ratio() {
    let (mut world, _, window) = rig(x_movable());
    world.entity_mut(window).insert((
        fake_handle(0x1000),
        window_pos_sized(SEAT_M1.x, SEAT_M1.y, SIZE.w, SIZE.h),
    ));
    let _ = place(&mut world, window, SEAT_M1, PlaceCause::Resit);

    assert!(apply_char_shift(
        &mut world,
        window,
        (300, 50),
        ScaleRatio::ONE
    ));

    assert_eq!(
        position_of(&world, window),
        Point {
            x: SEAT_M1.x + 300,
            y: SEAT_M1.y
        }
    );
    assert_eq!(state(&world, window).ratio, AxisRatios::default());
}
