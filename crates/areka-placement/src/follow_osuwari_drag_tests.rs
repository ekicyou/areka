//! お座りの窓のドラッグ（動かせる範囲・比率・カーソルのモニタ・記憶へ書かないこと）を、画面なしの World で固定する。

use areka_emo_compose::ScaleRatio;
use areka_sylphya::PersistKey;
use bevy_ecs::prelude::*;
use wintf::ecs::Point;
use wintf::ecs::drag::DraggingState;
use wintf::ecs::pointer::Phase;
use wintf::ecs::window::WindowId;

use super::test_support::{
    SylphyaRig, drag_end_event_at, drag_event_at, dragging_state, fake_handle, position_of, rect,
    window_pos_sized,
};
use super::{
    AxisRatio, MonitorDpiEntry, MonitorDpiTable, MonitorId, MonitorSnapshot, OsuwariSeat,
    PlacementRoute, SeatTarget, SeatedOn, ShownShellScale, begin_char_drag, begin_osuwari,
    end_osuwari, on_char_drag, on_char_drag_end, resit_osuwari, resize_window_to,
};
use crate::osuwari_args::OsuwariSpec;
use crate::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use crate::seat::GhostSeatId;
use crate::shared_test_support::placement_sized;
use crate::source::GhostTitles;
use crate::test_support::spawn_first_seat_windows;

/// 主モニタの作業領域の中央に、200×300 の窓の足元の中央を重ねた位置。
const SEAT: Point = Point { x: 860, y: 220 };
const GRAB: (i32, i32) = (900, 400);

fn monitor(left: i32, handle: isize, is_primary: bool) -> MonitorDpiEntry {
    MonitorDpiEntry {
        bounds: rect(left, 0, left + 1920, 1080),
        dpi: 96,
        handle,
        is_primary,
    }
}

fn rig(monitors: usize) -> World {
    let mut world = World::new();
    let lefts = [0, 1920];
    world.insert_resource(MonitorSnapshot {
        work_areas: lefts[..monitors]
            .iter()
            .map(|&left| rect(left, 0, left + 1920, 1040))
            .collect(),
    });
    world.insert_resource(MonitorDpiTable {
        entries: lefts[..monitors]
            .iter()
            .enumerate()
            .map(|(i, &left)| monitor(left, i as isize + 1, i == 0))
            .collect(),
    });
    world
}

fn seated(world: &mut World, spec: OsuwariSpec) -> Entity {
    let placement = ScopePlacement {
        anchor: Anchor::Bottom,
        ..placement_sized(
            0,
            PointPx { x: 100, y: 100 },
            PointPx { x: -200, y: 0 },
            false,
            SizePx { w: 200, h: 300 },
            SizePx { w: 200, h: 100 },
        )
    };
    let windows = spawn_first_seat_windows(
        world,
        &[placement],
        &GhostTitles::from_scope_titles([(0, "s0".to_string())]),
    );
    let window = windows.char_window(0).expect("char 窓がある");
    world.entity_mut(window).insert((
        window_pos_sized(100, 100, 200, 300),
        fake_handle(0x1000),
        ShownShellScale(ScaleRatio::ONE),
    ));
    assert!(begin_osuwari(
        world,
        GhostSeatId::FIRST,
        0,
        window,
        spec,
        true,
        &[]
    ));
    assert_eq!(position_of(world, window), SEAT);
    window
}

fn x_movable() -> OsuwariSpec {
    OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    }
}

fn grab(world: &mut World, window: Entity) {
    begin_char_drag(world, window);
    world
        .entity_mut(window)
        .insert(dragging_state((SEAT.x, SEAT.y), GRAB));
}

fn drag_to(world: &mut World, window: Entity, cursor: (i32, i32)) -> Point {
    let ev = Phase::Bubble(drag_event_at(window, GRAB, cursor));
    assert!(!on_char_drag(world, window, window, &ev));
    position_of(world, window)
}

fn release_at(world: &mut World, window: Entity, cursor: (i32, i32)) -> Point {
    let ev = Phase::Bubble(drag_end_event_at(window, cursor));
    assert!(!on_char_drag_end(world, window, window, &ev));
    world.entity_mut(window).remove::<DraggingState>();
    position_of(world, window)
}

fn ratio_x(world: &World, window: Entity) -> Option<AxisRatio> {
    world.get::<OsuwariSeat>(window).unwrap().ratio.x
}

fn resize(world: &mut World, window: Entity, w: i32) {
    assert!(resize_window_to(
        world,
        window,
        SizePx { w, h: 300 },
        PlacementRoute::MoveCue
    ));
}

#[test]
fn dragging_stops_at_the_edge_of_the_movable_range() {
    let mut world = rig(1);
    let window = seated(&mut world, x_movable());
    grab(&mut world, window);

    assert_eq!(
        drag_to(&mut world, window, (10, 400)),
        Point { x: 0, y: SEAT.y }
    );
    assert_eq!(
        drag_to(&mut world, window, (1900, 400)),
        Point { x: 1720, y: SEAT.y }
    );
}

#[test]
fn the_axis_that_cannot_move_stays_at_the_seat() {
    let mut world = rig(1);
    let window = seated(&mut world, x_movable());
    grab(&mut world, window);

    assert_eq!(
        drag_to(&mut world, window, (700, 900)),
        Point { x: 660, y: SEAT.y }
    );
    assert_eq!(
        release_at(&mut world, window, (700, 50)),
        Point { x: 660, y: SEAT.y }
    );
}

#[test]
fn the_ratio_is_remembered_and_kept_across_a_surface_switch() {
    let mut world = rig(1);
    let window = seated(&mut world, x_movable());
    grab(&mut world, window);
    drag_to(&mut world, window, (340, 400));
    assert_eq!(
        release_at(&mut world, window, (340, 400)),
        Point { x: 300, y: SEAT.y }
    );
    let remembered = Some(AxisRatio {
        offset: 300,
        range: 1720,
    });
    assert_eq!(ratio_x(&world, window), remembered);

    resize(&mut world, window, 400);

    // 300 / 1720 の比率を幅 1520 の範囲で四捨五入した位置。
    assert_eq!(position_of(&world, window), Point { x: 265, y: SEAT.y });
    assert_eq!(ratio_x(&world, window), remembered);
}

#[test]
fn a_size_change_alone_does_not_remember_the_ratio_again() {
    let mut world = rig(1);
    let window = seated(&mut world, x_movable());
    grab(&mut world, window);
    release_at(&mut world, window, (340, 400));
    let remembered = ratio_x(&world, window);

    resize(&mut world, window, 400);
    resize(&mut world, window, 200);

    assert_eq!(ratio_x(&world, window), remembered);
    assert_eq!(position_of(&world, window), Point { x: 300, y: SEAT.y });
}

#[test]
fn releasing_on_another_monitor_seats_the_window_on_that_monitor() {
    let mut world = rig(2);
    let window = seated(&mut world, OsuwariSpec::default());
    let on_second = Point {
        x: 1920 + SEAT.x,
        y: SEAT.y,
    };
    grab(&mut world, window);

    assert_eq!(drag_to(&mut world, window, (2800, 400)), on_second);
    assert_eq!(release_at(&mut world, window, (2800, 400)), on_second);
    let kept = world.get::<OsuwariSeat>(window).unwrap().monitor.unwrap();
    assert_eq!(kept.id, MonitorId(2));

    resize(&mut world, window, 400);

    assert_eq!(
        position_of(&world, window),
        Point {
            x: 1920 + 760,
            y: SEAT.y
        }
    );
}

fn put_target(world: &mut World, window: Entity, left: i32, right: i32) {
    world.get_mut::<OsuwariSeat>(window).unwrap().target = Some(SeatTarget {
        id: WindowId(500),
        frame: rect(left, 400, right, 900),
    });
}

/// 相手の矩形の縦の中央に足元を重ねた高さ。
const ON_TARGET_Y: i32 = 350;

#[test]
fn dragging_stays_inside_the_target_and_remembers_the_ratio_there() {
    let mut world = rig(1);
    let window = seated(&mut world, x_movable());
    put_target(&mut world, window, 400, 1000);
    grab(&mut world, window);

    assert_eq!(
        drag_to(&mut world, window, (100, 400)),
        Point {
            x: 400,
            y: ON_TARGET_Y
        }
    );
    assert_eq!(
        drag_to(&mut world, window, (1900, 400)),
        Point {
            x: 800,
            y: ON_TARGET_Y
        }
    );
    assert_eq!(
        release_at(&mut world, window, (540, 400)),
        Point {
            x: 500,
            y: ON_TARGET_Y
        }
    );
    assert_eq!(
        ratio_x(&world, window),
        Some(AxisRatio {
            offset: 100,
            range: 400,
        })
    );
}

#[test]
fn a_target_that_changes_during_a_drag_takes_over_from_the_next_drag_step() {
    let mut world = rig(1);
    let window = seated(&mut world, x_movable());
    put_target(&mut world, window, 400, 1000);
    grab(&mut world, window);
    let before = drag_to(&mut world, window, (540, 400));

    put_target(&mut world, window, 1200, 1800);
    assert!(!resit_osuwari(
        &mut world,
        window,
        false,
        PlacementRoute::Resnap
    ));
    assert_eq!(
        position_of(&world, window),
        before,
        "ドラッグの間は座り直さない"
    );

    let on_new = Point {
        x: 1200,
        y: ON_TARGET_Y,
    };
    assert_eq!(drag_to(&mut world, window, (560, 400)), on_new);
    assert_eq!(release_at(&mut world, window, (560, 400)), on_new);
    let seat = world.get::<OsuwariSeat>(window).unwrap();
    assert_eq!(seat.seated, SeatedOn::Target);
}

#[test]
fn a_target_lost_during_a_drag_leaves_the_window_on_the_monitor_under_the_cursor() {
    let mut world = rig(2);
    let window = seated(&mut world, OsuwariSpec::default());
    put_target(&mut world, window, 400, 1000);
    grab(&mut world, window);
    drag_to(&mut world, window, (700, 400));

    world.get_mut::<OsuwariSeat>(window).unwrap().target = None;

    assert_eq!(
        drag_to(&mut world, window, (2800, 400)),
        Point {
            x: 1920 + SEAT.x,
            y: SEAT.y,
        }
    );
    let kept = world.get::<OsuwariSeat>(window).unwrap().monitor.unwrap();
    assert_eq!(kept.id, MonitorId(2));
}

#[test]
fn the_end_of_a_drag_writes_nothing_to_memory() {
    let store = SylphyaRig::fake();
    let mut world = rig(1);
    store.wire(&mut world);
    let window = seated(&mut world, x_movable());
    grab(&mut world, window);

    release_at(&mut world, window, (340, 400));

    let has_pos = |saved: &[(PersistKey, String)]| {
        saved
            .iter()
            .any(|(key, _)| matches!(key, PersistKey::WindowPos { scope: 0, .. }))
    };
    let saved = store.saved();
    assert!(!has_pos(&saved), "{saved:?}");

    // 同じ窓のお座りを止めると、同じドラッグの終わりが位置を書く。
    end_osuwari(&mut world, window, Anchor::Bottom, true);
    grab(&mut world, window);
    release_at(&mut world, window, (340, 400));
    let saved = store.saved();
    assert!(has_pos(&saved), "{saved:?}");
    store.close();
}
