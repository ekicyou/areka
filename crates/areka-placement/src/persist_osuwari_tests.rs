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

mod shell_switch {
    use bevy_ecs::prelude::*;
    use log_capture_kit::{CapturedEvent, capture};
    use wintf::ecs::Point;

    use crate::diag::PlacementRoute;
    use crate::follow::{
        AnchorSource, Anchored, BalloonFollow, MonitorDpiEntry, MonitorDpiTable, OsuwariSeat,
        begin_osuwari, resit_osuwari,
    };
    use crate::osuwari_args::{OsuwariSpec, OsuwariTarget};
    use crate::reseed::test_support::{booted_world, new_shell, position_of};
    use crate::reseed::{BalloonPlacementInputs, apply_shell_descript};
    use crate::resolver::{Anchor, RectPx};
    use crate::seat::GhostSeatId;
    use crate::shared_test_support::events_with;
    use crate::spawn::GhostWindows;
    use crate::sticky_group_ledger::seed_sticky_descript;

    fn rig() -> (World, GhostWindows) {
        let (mut world, windows) = booted_world(96);
        world.insert_resource(MonitorDpiTable {
            entries: vec![MonitorDpiEntry {
                bounds: RectPx {
                    left: 0,
                    top: 0,
                    right: 3840,
                    bottom: 2160,
                },
                dpi: 96,
                handle: 1,
                is_primary: true,
            }],
        });
        (world, windows)
    }

    fn switch(
        world: &mut World,
        windows: &GhostWindows,
        extra: &[(&str, &str)],
    ) -> Vec<CapturedEvent> {
        let balloon = BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: Default::default(),
        };
        capture(|| apply_shell_descript(world, windows, &new_shell(extra), &balloon, &[])).1
    }

    fn source(world: &World, c: Entity) -> AnchorSource {
        *world.get::<AnchorSource>(c).unwrap()
    }

    /// 台本で始めたお座りはシェルの切り替えで止まり、新しい descript の向き（free）に従う。
    #[test]
    fn script_osuwari_stops_and_follows_the_new_descript() {
        let (mut world, windows) = rig();
        let c0 = windows.char_window(0).unwrap();
        assert!(begin_osuwari(
            &mut world,
            GhostSeatId::FIRST,
            0,
            c0,
            OsuwariSpec::default(),
            true,
            &[],
        ));

        let events = switch(&mut world, &windows, &[]);

        assert_eq!(world.get::<Anchored>(c0), Some(&Anchored(Anchor::Free)));
        assert!(
            world.get::<OsuwariSeat>(c0).is_none(),
            "お座りの状態が残った"
        );
        assert_eq!(
            source(&world, c0),
            AnchorSource {
                descript: Anchor::Free,
                by_script: false
            }
        );
        assert_eq!(
            events_with(&events, "osuwari_stopped").len(),
            1,
            "{events:?}"
        );
    }

    /// 台本で指定した辺はシェルの切り替えを越えて残る。
    #[test]
    fn script_edge_direction_survives_the_switch() {
        let (mut world, windows) = rig();
        let c0 = windows.char_window(0).unwrap();
        world.entity_mut(c0).insert((
            Anchored(Anchor::Top),
            AnchorSource {
                descript: Anchor::Bottom,
                by_script: true,
            },
        ));

        switch(&mut world, &windows, &[]);

        assert_eq!(world.get::<Anchored>(c0), Some(&Anchored(Anchor::Top)));
        assert_eq!(
            source(&world, c0),
            AnchorSource {
                descript: Anchor::Free,
                by_script: true
            }
        );
    }

    /// 新しい descript がお座りなら、読めない項目を 1 件ずつ記録してそのオプションで座る。
    /// もう一度切り替えると新しいオプションで始め直す。
    #[test]
    fn new_descript_osuwari_seats_and_restarts_with_new_options() {
        let (mut world, windows) = rig();
        let c0 = windows.char_window(0).unwrap();

        let events = switch(
            &mut world,
            &windows,
            &[(
                "seriko.alignmenttodesktop",
                "osuwari,--target=fix,--bogus=1",
            )],
        );

        assert_eq!(world.get::<Anchored>(c0), Some(&Anchored(Anchor::Osuwari)));
        assert_eq!(
            world.get::<OsuwariSeat>(c0).unwrap().spec.target,
            OsuwariTarget::Fix
        );
        assert_eq!(
            source(&world, c0),
            AnchorSource {
                descript: Anchor::Osuwari,
                by_script: false
            }
        );
        // 足元の中央が作業領域（3840x2100）の中央に来る。
        let seated = Point {
            x: 1920 - 217,
            y: 1050 - 687,
        };
        assert_eq!(position_of(&world, c0), seated);
        let offset = world.get::<BalloonFollow>(c0).unwrap().offset();
        assert_eq!(
            position_of(&world, windows.balloon_window(0).unwrap()),
            Point {
                x: seated.x + offset.x,
                y: seated.y + offset.y
            },
            "バルーンは座った位置に付いて動く"
        );
        let ignored = events_with(&events, "osuwari_option_ignored");
        assert_eq!(ignored.len(), 2, "スコープごとに 1 件: {events:?}");
        assert!(ignored.iter().all(|e| e.field("option") == Some("bogus")));

        switch(
            &mut world,
            &windows,
            &[("seriko.alignmenttodesktop", "osuwari,--xmove")],
        );

        let seat = world.get::<OsuwariSeat>(c0).unwrap();
        assert_eq!(
            seat.spec.target,
            OsuwariTarget::Active,
            "前のオプションを引き継がない"
        );
        assert!(seat.spec.xmove);
    }

    /// descript で組の子にお座りが書かれた窓は、新しい状態の部品を付けるが座らず、記録は窓ごとに 1 回。
    #[test]
    fn a_sticky_child_with_descript_osuwari_gets_the_state_without_sitting() {
        let (mut world, windows) = rig();
        seed_sticky_descript(&mut world, GhostSeatId::FIRST, Some("0,1"));
        let c1 = windows.char_window(1).unwrap();
        let before = position_of(&world, c1);

        let events = switch(
            &mut world,
            &windows,
            &[(
                "kero.seriko.alignmenttodesktop",
                "osuwari,--xmove,--bogus=1",
            )],
        );

        assert_eq!(world.get::<Anchored>(c1), Some(&Anchored(Anchor::Osuwari)));
        let seat = world.get::<OsuwariSeat>(c1).unwrap();
        assert!(seat.spec.xmove);
        assert_eq!((seat.last_placed, seat.child_noted), (None, true));
        assert_eq!(position_of(&world, c1), before, "座らない");
        assert_eq!(events_with(&events, "osuwari_started").len(), 0);
        assert_eq!(events_with(&events, "osuwari_option_ignored").len(), 1);

        let again =
            capture(|| resit_osuwari(&mut world, c1, false, PlacementRoute::AnchorChange)).1;
        let child = |events: &[CapturedEvent]| events_with(events, "osuwari_sticky_child").len();
        assert_eq!((child(&events), child(&again)), (1, 0), "{again:?}");
    }

    /// 台本のお座りの窓がシェルの切り替えで組の子になると、台本のお座りは止まり、新しいオプションの部品に替わる。
    #[test]
    fn script_osuwari_that_becomes_a_sticky_child_stops() {
        let (mut world, windows) = rig();
        seed_sticky_descript(&mut world, GhostSeatId::FIRST, None);
        let c1 = windows.char_window(1).unwrap();
        let spec = OsuwariSpec {
            target: OsuwariTarget::Fix,
            ..OsuwariSpec::default()
        };
        assert!(begin_osuwari(
            &mut world,
            GhostSeatId::FIRST,
            1,
            c1,
            spec,
            true,
            &[]
        ));
        let sat = position_of(&world, c1);
        seed_sticky_descript(&mut world, GhostSeatId::FIRST, Some("0,1"));

        let events = switch(
            &mut world,
            &windows,
            &[("kero.seriko.alignmenttodesktop", "osuwari,--ymove")],
        );

        let seat = world.get::<OsuwariSeat>(c1).unwrap();
        assert_eq!(
            (seat.spec.target.clone(), seat.spec.ymove, seat.last_placed),
            (OsuwariTarget::Active, true, None),
            "台本のオプションと座った位置を引き継がない"
        );
        assert_eq!(
            source(&world, c1),
            AnchorSource {
                descript: Anchor::Osuwari,
                by_script: false
            }
        );
        assert_eq!(position_of(&world, c1), sat, "組の子は動かない");
        assert_eq!(
            events_with(&events, "osuwari_stopped").len(),
            1,
            "{events:?}"
        );
    }
}
