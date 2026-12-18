//! お座りの窓の位置を記憶へ書かない門の決定論テスト。

use crate::seat_windows::SeatWindowsForTest as _;
use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::prelude::*;

use super::finalize_save_tests::{Store, old_memory_rig};
use super::{char_pos_entries, persist_entries, persist_unremembered_char_positions};
use crate::follow::Anchored;
use crate::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use crate::seat::GhostSeatId;
use crate::shared_test_support::placement_sized;
use crate::source::GhostTitles;

fn placement(scope: usize, x: i32) -> ScopePlacement {
    ScopePlacement {
        anchor: Anchor::Bottom,
        ..placement_sized(
            scope,
            PointPx { x, y: 400 },
            PointPx { x: -200, y: 0 },
            false,
            SizePx { w: 400, h: 600 },
            SizePx { w: 223, h: 158 },
        )
    }
}

fn world_with_store(store: &Store) -> World {
    let mut world = World::new();
    crate::test_support::spawn_first_seat_windows(
        &mut world,
        &[placement(0, 1000), placement(1, 600)],
        &GhostTitles::from_scope_titles([(0, "s0".to_string()), (1, "s1".to_string())]),
    );
    store.wire(&mut world);
    world
}

fn anchor_to(world: &mut World, scope: usize, anchor: Anchor) {
    let window = world
        .first_seat_windows()
        .char_window(scope)
        .expect("char 窓がある");
    world.entity_mut(window).insert(Anchored(anchor));
}

fn seat_down(world: &mut World, scope: usize) {
    anchor_to(world, scope, Anchor::Osuwari);
}

type Loaded = std::collections::HashMap<PersistKey, String>;

fn value_of(loaded: &Loaded, key: PersistKey) -> Option<&str> {
    loaded.get(&key).map(String::as_str)
}

fn x_of(loaded: &Loaded, scope: u32) -> Option<&str> {
    value_of(
        loaded,
        PersistKey::WindowPos {
            scope,
            axis: Axis::X,
        },
    )
}

fn y_of(loaded: &Loaded, scope: u32) -> Option<&str> {
    value_of(
        loaded,
        PersistKey::WindowPos {
            scope,
            axis: Axis::Y,
        },
    )
}

fn mark_of(loaded: &Loaded, scope: u32) -> Option<&str> {
    value_of(loaded, PersistKey::WindowAdjacent { scope })
}

/// お座りの窓の鍵だけが落ち、お座りでない窓の鍵は書かれ、お座りの窓の前の記憶は消えない。
#[test]
fn only_osuwari_window_keys_drop_and_previous_memory_stays() {
    let store = Store::new();
    let mut world = world_with_store(&store);
    let seat = GhostSeatId::FIRST;
    persist_entries(
        &world,
        seat,
        char_pos_entries(1, PointPx { x: 111, y: 222 }),
    );
    assert_eq!(x_of(&store.load(), 1), Some("111"), "前の記憶");

    seat_down(&mut world, 0);
    let mut batch = char_pos_entries(0, PointPx { x: 5, y: 6 });
    batch.extend(char_pos_entries(1, PointPx { x: 777, y: 888 }));
    persist_entries(&world, seat, batch);
    let loaded = store.load();
    assert_eq!(x_of(&loaded, 0), None, "お座りの窓の位置は書かれない");
    assert_eq!(y_of(&loaded, 0), None, "お座りの窓の位置は書かれない");
    assert_eq!(x_of(&loaded, 1), Some("777"), "お座りでない窓は書かれる");
    assert_eq!(y_of(&loaded, 1), Some("888"), "お座りでない窓は書かれる");

    seat_down(&mut world, 1);
    persist_entries(&world, seat, char_pos_entries(1, PointPx { x: 999, y: 1 }));
    let loaded = store.load();
    assert_eq!(
        (x_of(&loaded, 1), y_of(&loaded, 1)),
        (Some("777"), Some("888")),
        "お座りになった窓の鍵は落ち、前に記憶していた位置が残る"
    );
    store.finish();
}

/// 束の窓がお座りの窓だけなら、そのスコープの隣り合いの印も書かれない（無ければ無いまま・前の印は残る）。
#[test]
fn seated_only_batch_writes_no_adjacency_mark_and_keeps_the_previous_one() {
    let store = Store::new();
    let mut world = world_with_store(&store);
    let seat = GhostSeatId::FIRST;

    seat_down(&mut world, 1);
    persist_entries(&world, seat, char_pos_entries(1, PointPx { x: 5, y: 6 }));
    let loaded = store.load();
    assert_eq!(
        mark_of(&loaded, 1),
        None,
        "印が無ければ無いまま: {loaded:?}"
    );
    assert_eq!((x_of(&loaded, 1), y_of(&loaded, 1)), (None, None));

    anchor_to(&mut world, 1, Anchor::Bottom);
    persist_entries(
        &world,
        seat,
        vec![(PersistKey::WindowAdjacent { scope: 1 }, "none".to_string())],
    );
    seat_down(&mut world, 1);
    persist_entries(&world, seat, char_pos_entries(1, PointPx { x: 5, y: 6 }));
    let loaded = store.load();
    assert_eq!(
        mark_of(&loaded, 1),
        Some("none"),
        "前の印が残る: {loaded:?}"
    );
    assert_eq!((x_of(&loaded, 1), y_of(&loaded, 1)), (None, None));
    store.finish();
}

/// 並べ終えた時点の保存でも、お座りの窓の古い記憶へ隣り合いの印を書き足さない。
#[test]
fn finalize_save_adds_no_mark_to_seated_old_memory() {
    let (mut rig, before) = old_memory_rig();
    seat_down(&mut rig.world, 1);

    persist_unremembered_char_positions(&rig.world, GhostSeatId::FIRST);
    let after = rig.load();
    assert_eq!(mark_of(&after, 1), None, "印を書き足さない: {after:?}");
    assert_eq!(after, before, "記憶は前後で同じ");
    rig.finish();
}
