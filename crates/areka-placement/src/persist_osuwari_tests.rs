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

mod boot {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    use areka_sylphya::{Axis, PersistKey};
    use bevy_ecs::prelude::*;
    use log_capture_kit::{CapturedEvent, capture};
    use wintf::ecs::window::drain_window_pos_commands;
    use wintf::ecs::window::monitor::Monitor;
    use wintf::ecs::{Point, RectI, WindowHandle, WindowPos};

    use super::super::finalize_save_tests::Store;
    use crate::display_scaling::{DisplayScaling, DisplayScalingSeed};
    use crate::follow::{
        AnchorSource, Anchored, BalloonFollow, MonitorDpiEntry, MonitorDpiTable, MonitorId,
        MonitorSnapshot, OsuwariSeat, begin_descript_osuwari,
    };
    use crate::reseed::BalloonPlacementInputs;
    use crate::reset_pos::DefaultPlacementBasis;
    use crate::resolver::{Anchor, PointPx, RectPx, ScopeInput, ScopePlacement, SizePx};
    use crate::scope_add::{AddedScope, add_scope_windows};
    use crate::seat::GhostSeatId;
    use crate::seat_windows::{SeatWindowsSeed, seed_seat_windows_state};
    use crate::shared_test_support::{events_with, placement_sized};
    use crate::source::{DescriptSource, GhostTitles};
    use crate::spawn::{GhostWindows, ScopeOrigin};
    use crate::test_support::give_fake_handles;

    const SIZE: SizePx = SizePx { w: 200, h: 300 };
    const BALLOON_OFFSET: PointPx = PointPx { x: -150, y: 50 };
    const PRIMARY_WORK: RectPx = RectPx {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    /// 足元の中央を主モニタの作業領域の中央に重ねた位置。
    const SEAT_PRIMARY: Point = Point { x: 860, y: 220 };
    /// 足元の中央を 2 枚目のモニタ（右隣）の作業領域の中央に重ねた位置。
    const SEAT_SECOND: Point = Point { x: 2780, y: 220 };
    /// 2 枚目のモニタの上の記憶の立ち位置。
    const REMEMBERED_ON_SECOND: PointPx = PointPx { x: 3000, y: 500 };
    /// 主モニタの作業領域の左上（resolver の仮の位置）。
    const TEMPORARY: PointPx = PointPx { x: 0, y: 0 };

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
        RectPx {
            left,
            top,
            right,
            bottom,
        }
    }

    fn placement(scope: usize, at: PointPx, anchor: Anchor) -> ScopePlacement {
        ScopePlacement {
            anchor,
            ..placement_sized(
                scope,
                at,
                BALLOON_OFFSET,
                false,
                SIZE,
                SizePx { w: 223, h: 158 },
            )
        }
    }

    fn basis(shell: &[(&str, &str)]) -> DefaultPlacementBasis {
        DefaultPlacementBasis {
            source: DescriptSource {
                ghost_kv: BTreeMap::from([("kero.name".to_owned(), "k".to_owned())]),
                shell_kv: shell
                    .iter()
                    .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                    .collect(),
                shell_dir: PathBuf::from("shell/master"),
                titles: GhostTitles::from_scope_titles([
                    (0, "s".to_owned()),
                    (1, "k".to_owned()),
                    (5, "五".to_owned()),
                ]),
            },
            balloon: BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: Default::default(),
            },
            shiori_kv: BTreeMap::new(),
        }
    }

    fn monitors(world: &mut World) {
        world.insert_resource(MonitorSnapshot {
            work_areas: vec![PRIMARY_WORK, rect(1920, 0, 3840, 1040)],
        });
        world.insert_resource(MonitorDpiTable {
            entries: vec![
                MonitorDpiEntry {
                    bounds: rect(0, 0, 1920, 1080),
                    dpi: 96,
                    handle: 1,
                    is_primary: true,
                },
                MonitorDpiEntry {
                    bounds: rect(1920, 0, 3840, 1080),
                    dpi: 192,
                    handle: 2,
                    is_primary: false,
                },
            ],
        });
    }

    struct Booted {
        world: World,
        windows: GhostWindows,
        events: Vec<CapturedEvent>,
    }

    impl Booted {
        fn char(&self, scope: usize) -> Entity {
            self.windows.char_window(scope).unwrap()
        }

        fn position(&self, entity: Entity) -> Point {
            self.world
                .get::<WindowPos>(entity)
                .unwrap()
                .position
                .unwrap()
        }

        fn balloon_position(&self, scope: usize) -> Point {
            self.position(self.windows.balloon_window(scope).unwrap())
        }

        fn seat(&self, scope: usize) -> &OsuwariSeat {
            self.world
                .get::<OsuwariSeat>(self.char(scope))
                .expect("お座りの状態がある")
        }
    }

    /// 窓を作る閉包と同じ順（窓の entity を組む → 席の状態の種まき）で起動する。窓はまだ作られていない。
    fn boot(shell: &[(&str, &str)], placements: &[ScopePlacement], sticky: Option<&str>) -> Booted {
        let mut world = World::new();
        monitors(&mut world);
        let windows = crate::test_support::spawn_first_seat_windows(
            &mut world,
            placements,
            &GhostTitles::from_scope_titles([(0, "s".to_owned()), (1, "k".to_owned())]),
        );
        let events = capture(|| {
            seed_seat_windows_state(
                &mut world,
                GhostSeatId::FIRST,
                SeatWindowsSeed {
                    clamped: false,
                    default_basis: basis(shell),
                    sticky_window_raw: sticky,
                    balloon_dontmove: &BTreeSet::new(),
                    restored_scopes: &BTreeMap::new(),
                    balloon_settled: &BTreeMap::new(),
                    scaling: DisplayScalingSeed {
                        scaling: DisplayScaling::default(),
                        natives: BTreeMap::new(),
                    },
                    raise_on_talk: true,
                },
            )
        })
        .1;
        Booted {
            world,
            windows,
            events,
        }
    }

    fn both_osuwari() -> [(&'static str, &'static str); 2] {
        [
            ("sakura.seriko.alignmenttodesktop", "osuwari"),
            ("kero.seriko.alignmenttodesktop", "osuwari"),
        ]
    }

    fn after(seated: Point, offset: PointPx) -> Point {
        Point {
            x: seated.x + offset.x,
            y: seated.y + offset.y,
        }
    }

    /// descript がお座りなら、起動の窓は記憶の立ち位置でなくお座りの位置に作られ、バルーンも付いて決まる。
    /// 基準のモニタは記憶の立ち位置のモニタ、記憶が無ければ仮の位置の主モニタ。
    #[test]
    fn boot_sits_at_the_osuwari_seat_on_the_monitor_of_the_remembered_position() {
        let booted = boot(
            &both_osuwari(),
            &[
                placement(0, REMEMBERED_ON_SECOND, Anchor::Osuwari),
                placement(1, TEMPORARY, Anchor::Osuwari),
            ],
            None,
        );

        for scope in [0, 1] {
            assert!(
                booted
                    .world
                    .get::<WindowHandle>(booted.char(scope))
                    .is_none(),
                "窓はまだ作られていない"
            );
        }
        assert_eq!(booted.position(booted.char(0)), SEAT_SECOND);
        assert_eq!(booted.position(booted.char(1)), SEAT_PRIMARY);
        assert_eq!(
            booted.balloon_position(0),
            after(SEAT_SECOND, BALLOON_OFFSET)
        );
        assert_eq!(
            booted.balloon_position(1),
            after(SEAT_PRIMARY, BALLOON_OFFSET)
        );
        assert_eq!(booted.seat(0).monitor.map(|m| m.id), Some(MonitorId(2)));
        assert_eq!(booted.seat(1).monitor.map(|m| m.id), Some(MonitorId(1)));
        assert_eq!(
            booted.world.get::<AnchorSource>(booted.char(0)),
            Some(&AnchorSource {
                descript: Anchor::Osuwari,
                by_script: false,
            })
        );
        let started = events_with(&booted.events, "osuwari_started");
        assert_eq!(started.len(), 2, "{:?}", booted.events);
        assert!(
            started
                .iter()
                .all(|e| e.field("source") == Some("\"descript\""))
        );
    }

    /// 起動で読めなかった descript の項目を項目ごとに 1 行記録し、既定の値で座る。
    #[test]
    fn boot_logs_each_unreadable_descript_option() {
        let booted = boot(
            &[("sakura.seriko.alignmenttodesktop", "osuwari,--bogus=1")],
            &[placement(0, TEMPORARY, Anchor::Osuwari)],
            None,
        );

        assert_eq!(booted.position(booted.char(0)), SEAT_PRIMARY);
        let ignored = events_with(&booted.events, "osuwari_option_ignored");
        assert_eq!(ignored.len(), 1, "{:?}", booted.events);
        assert_eq!(ignored[0].field("option"), Some("bogus"));
    }

    /// 記憶はお座りを持たないので、前の起動で台本が始めたお座りは次の起動へ残らず、記憶の立ち位置のまま起きる。
    #[test]
    fn a_script_osuwari_of_the_previous_run_is_not_carried_over() {
        let store = Store::new();
        let mut first = boot(
            &[("seriko.alignmenttodesktop", "free")],
            &[placement(0, REMEMBERED_ON_SECOND, Anchor::Free)],
            None,
        );
        store.wire(&mut first.world);
        let c0 = first.char(0);
        give_fake_handles(&mut first.world, &first.windows);
        assert!(crate::follow::begin_osuwari(
            &mut first.world,
            GhostSeatId::FIRST,
            0,
            c0,
            Default::default(),
            true,
            &[],
        ));
        crate::persist::persist_unremembered_char_positions(&first.world, GhostSeatId::FIRST);
        let memory = store.load();
        assert!(
            memory.keys().all(|key| match key {
                PersistKey::WindowPos { scope, .. } | PersistKey::WindowAdjacent { scope } =>
                    *scope != 0,
                _ => true,
            }),
            "お座りの窓の記憶は書かれない: {memory:?}"
        );
        let _residue = drain_window_pos_commands();
        store.finish();

        let next = boot(
            &[("seriko.alignmenttodesktop", "free")],
            &[placement(0, REMEMBERED_ON_SECOND, Anchor::Free)],
            None,
        );

        assert_eq!(
            next.world.get::<Anchored>(next.char(0)),
            Some(&Anchored(Anchor::Free))
        );
        assert!(next.world.get::<OsuwariSeat>(next.char(0)).is_none());
        assert_eq!(
            next.position(next.char(0)),
            Point {
                x: REMEMBERED_ON_SECOND.x,
                y: REMEMBERED_ON_SECOND.y
            }
        );
        assert!(events_with(&next.events, "osuwari_started").is_empty());
    }

    /// descript で組の子にお座りが書かれた窓は、起動で状態の部品を付けるが座らず、記録は窓ごとに 1 回。
    #[test]
    fn a_sticky_child_with_descript_osuwari_gets_the_state_at_boot_without_sitting() {
        let mut booted = boot(
            &both_osuwari(),
            &[
                placement(0, TEMPORARY, Anchor::Osuwari),
                placement(1, REMEMBERED_ON_SECOND, Anchor::Osuwari),
            ],
            Some("0,1"),
        );

        assert_eq!(booted.position(booted.char(0)), SEAT_PRIMARY);
        assert_eq!(
            booted.position(booted.char(1)),
            Point {
                x: REMEMBERED_ON_SECOND.x,
                y: REMEMBERED_ON_SECOND.y
            },
            "組の子は座らない"
        );
        assert!(booted.seat(1).child_noted);
        let child = |events: &[CapturedEvent]| events_with(events, "osuwari_sticky_child").len();
        assert_eq!(child(&booted.events), 1, "{:?}", booted.events);

        let again = capture(|| begin_descript_osuwari(&mut booted.world, GhostSeatId::FIRST)).1;
        assert_eq!(child(&again), 0, "始めた窓は始め直さない: {again:?}");
        assert!(events_with(&again, "osuwari_started").is_empty());
    }

    /// 作る前のお座りの親が座ると、組の子（まだ作られていない）も同じ量だけ動き、バルーンも付いて動く。
    /// 子の吸着が縛る向きは動かさない。
    #[test]
    fn boot_moves_the_unborn_sticky_children_with_the_seated_parent() {
        const CHILD_AT: PointPx = PointPx { x: 400, y: 600 };
        const ON_BOTTOM: PointPx = PointPx { x: 400, y: 740 };
        let booted = boot(
            &[
                ("sakura.seriko.alignmenttodesktop", "osuwari"),
                ("kero.seriko.alignmenttodesktop", "free"),
                ("char2.seriko.alignmenttodesktop", "bottom"),
            ],
            &[
                placement(0, TEMPORARY, Anchor::Osuwari),
                placement(1, CHILD_AT, Anchor::Free),
                placement(2, ON_BOTTOM, Anchor::Bottom),
            ],
            Some("0,1,2"),
        );

        assert_eq!(booted.position(booted.char(0)), SEAT_PRIMARY);
        let delta = PointPx {
            x: SEAT_PRIMARY.x - TEMPORARY.x,
            y: SEAT_PRIMARY.y - TEMPORARY.y,
        };
        let free_child = booted.position(booted.char(1));
        assert_ne!(
            free_child,
            Point {
                x: CHILD_AT.x,
                y: CHILD_AT.y
            }
        );
        assert_eq!(
            free_child,
            after(
                Point {
                    x: CHILD_AT.x,
                    y: CHILD_AT.y
                },
                delta
            )
        );
        assert_eq!(
            booted.balloon_position(1),
            after(free_child, BALLOON_OFFSET)
        );
        assert!(
            booted.world.get::<WindowHandle>(booted.char(1)).is_none(),
            "子はまだ作られていない"
        );

        let bottom_child = booted.position(booted.char(2));
        assert_eq!(bottom_child.x, ON_BOTTOM.x + delta.x);
        assert_ne!(bottom_child.x, ON_BOTTOM.x);
        assert_eq!(
            bottom_child.y, ON_BOTTOM.y,
            "下端の吸着が縛る縦は動かさない"
        );
    }

    /// 作られた窓では大きさの変化の一本道で座る。
    #[test]
    fn a_created_window_sits_through_the_resize_path() {
        let mut world = World::new();
        monitors(&mut world);
        let windows = crate::test_support::spawn_first_seat_windows(
            &mut world,
            &[placement(0, TEMPORARY, Anchor::Osuwari)],
            &GhostTitles::from_scope_titles([(0, "s".to_owned())]),
        );
        give_fake_handles(&mut world, &windows);
        world.flush();
        crate::seat_windows::put_seat_state(&mut world, GhostSeatId::FIRST, basis(&both_osuwari()));

        begin_descript_osuwari(&mut world, GhostSeatId::FIRST);

        let c0 = windows.char_window(0).unwrap();
        let at = |e: Entity| world.get::<WindowPos>(e).unwrap().position.unwrap();
        assert_eq!(at(c0), SEAT_PRIMARY);
        let offset = world.get::<BalloonFollow>(c0).unwrap().offset();
        assert_eq!(
            at(windows.balloon_window(0).unwrap()),
            after(SEAT_PRIMARY, offset)
        );
        let _residue = drain_window_pos_commands();
    }

    /// 後から足した窓も descript のお座りに座り、その位置は記憶へ書かれない。
    #[test]
    fn an_added_window_with_descript_osuwari_sits_and_is_not_remembered() {
        let store = Store::new();
        let mut booted = boot(
            &[
                ("seriko.alignmenttodesktop", "free"),
                ("char5.seriko.alignmenttodesktop", "osuwari"),
            ],
            &[placement(0, TEMPORARY, Anchor::Free)],
            None,
        );
        store.wire(&mut booted.world);
        let primary = RectI {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        booted.world.spawn(Monitor {
            handle: 1,
            bounds: primary,
            work_area: RectI {
                bottom: PRIMARY_WORK.bottom,
                ..primary
            },
            dpi: 96,
            is_primary: true,
        });

        let (made, events) = capture(|| {
            add_scope_windows(
                &mut booted.world,
                GhostSeatId::FIRST,
                AddedScope {
                    scope: 5,
                    origin: ScopeOrigin::Named,
                    sizes: ScopeInput {
                        scope: 5,
                        char_size: SIZE,
                        balloon_size: SizePx { w: 223, h: 158 },
                    },
                    windowposition: None,
                    restored: Vec::new(),
                },
            )
        });
        let made = made.expect("足せる");

        let at = |e: Entity| booted.world.get::<WindowPos>(e).unwrap().position.unwrap();
        assert_eq!(at(made.char_window), SEAT_PRIMARY);
        let offset = booted
            .world
            .get::<BalloonFollow>(made.char_window)
            .unwrap()
            .offset();
        assert_eq!(at(made.balloon_window), after(SEAT_PRIMARY, offset));
        assert!(booted.world.get::<OsuwariSeat>(made.char_window).is_some());
        assert_eq!(
            events_with(&events, "osuwari_started").len(),
            1,
            "{events:?}"
        );
        let memory = store.load();
        assert!(
            !memory.contains_key(&PersistKey::WindowPos {
                scope: 5,
                axis: Axis::X
            }),
            "{memory:?}"
        );
        let _residue = drain_window_pos_commands();
        store.finish();
    }
}
