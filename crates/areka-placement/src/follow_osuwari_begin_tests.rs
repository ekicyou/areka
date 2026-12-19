//! お座りを始める・止める・座り直す書き手と、descript のオプションの読み直しを、画面なしの World で固定する。

use std::collections::BTreeMap;
use std::path::PathBuf;

use areka_emo_compose::ScaleRatio;
use bevy_ecs::prelude::*;
use log_capture_kit::capture;
use wintf::ecs::drag::DragConfig;
use wintf::ecs::window::ZOrderChainPlan;
use wintf::ecs::{Point, WindowPos};

use super::test_support::{fake_handle, position_of, rect, window_pos_sized};
use super::{
    AnchorSource, Anchored, AxisRatio, AxisRatios, CharWindowMarker, MonitorDpiEntry,
    MonitorDpiTable, MonitorSnapshot, OsuwariSeat, PlacementRoute, ShownShellScale,
    begin_char_drag, begin_osuwari, descript_osuwari_spec, end_osuwari, resit_osuwari,
};
use crate::osuwari_args::{OsuwariSpec, OsuwariTarget, parse_osuwari_tokens};
use crate::reseed::BalloonPlacementInputs;
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::Anchor;
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use crate::seat_windows::put_seat_state;
use crate::shared_test_support::events_with;
use crate::source::{DescriptSource, GhostTitles};
use crate::spawn::GhostWindowMarker;
use crate::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};

/// 主モニタの作業領域の中央に、200×300 の窓の足元の中央を重ねた位置。
const SEAT: Point = Point { x: 860, y: 220 };
const START: Point = Point { x: 100, y: 100 };

fn rig() -> (World, GhostSeatId) {
    let mut world = World::new();
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![rect(0, 0, 1920, 1040)],
    });
    world.insert_resource(MonitorDpiTable {
        entries: vec![MonitorDpiEntry {
            bounds: rect(0, 0, 1920, 1080),
            dpi: 96,
            handle: 1,
            is_primary: true,
        }],
    });
    let names = GhostSeatNames {
        name: "G".to_owned(),
        sakura_name: String::new(),
    };
    let seat = GhostSeatIndex::allocate(&mut world, names).0;
    (world, seat)
}

fn spawn_char(world: &mut World, seat: GhostSeatId, scope: usize) -> Entity {
    world
        .spawn((
            GhostWindowMarker { seat },
            CharWindowMarker { scope },
            Anchored(Anchor::Free),
            AnchorSource {
                descript: Anchor::Bottom,
                by_script: true,
            },
            window_pos_sized(START.x, START.y, 200, 300),
            ShownShellScale(ScaleRatio::ONE),
            fake_handle(0x1000 + scope),
            DragConfig {
                move_window: true,
                ..DragConfig::default()
            },
        ))
        .id()
}

fn begin(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    window: Entity,
    spec: OsuwariSpec,
) -> bool {
    begin_osuwari(world, seat, scope, window, spec, true, &[])
}

fn anchor_of(world: &World, window: Entity) -> (Anchor, AnchorSource) {
    (
        world.get::<Anchored>(window).unwrap().0,
        *world.get::<AnchorSource>(window).unwrap(),
    )
}

fn x_movable() -> OsuwariSpec {
    OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    }
}

/// 覚えた比率の位置（x = 300）に窓を置いておく。
fn remember_ratio_at_300(world: &mut World, window: Entity) {
    world.get_mut::<OsuwariSeat>(window).unwrap().ratio.x = Some(AxisRatio {
        offset: 300,
        range: 1720,
    });
    world.get_mut::<WindowPos>(window).unwrap().position = Some(Point { x: 300, y: SEAT.y });
}

#[test]
fn beginning_seats_the_window_and_writes_the_anchor_its_source_and_the_drag_writer() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);

    let (begun, events) = capture(|| begin(&mut world, seat, 0, window, OsuwariSpec::default()));

    assert!(begun);
    assert_eq!(position_of(&world, window), SEAT);
    assert_eq!(
        anchor_of(&world, window),
        (
            Anchor::Osuwari,
            AnchorSource {
                descript: Anchor::Bottom,
                by_script: true,
            }
        )
    );
    assert!(!world.get::<DragConfig>(window).unwrap().move_window);
    let started = events_with(&events, "osuwari_started");
    assert_eq!(started.len(), 1, "{events:?}");
    assert_eq!(started[0].field("source"), Some("\"script\""));
    assert!(started[0].field("options").is_some());
}

#[test]
fn a_descript_begin_makes_osuwari_its_descript_direction() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);

    assert!(begin_osuwari(
        &mut world,
        seat,
        0,
        window,
        OsuwariSpec::default(),
        false,
        &[]
    ));

    assert_eq!(
        anchor_of(&world, window).1,
        AnchorSource {
            descript: Anchor::Osuwari,
            by_script: false,
        }
    );
}

#[test]
fn specifying_again_drops_the_remembered_ratio_and_returns_to_the_default_seat() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);
    assert!(begin(&mut world, seat, 0, window, x_movable()));
    remember_ratio_at_300(&mut world, window);

    assert!(begin(&mut world, seat, 0, window, x_movable()));

    assert_eq!(position_of(&world, window), SEAT);
    assert_eq!(
        world.get::<OsuwariSeat>(window).unwrap().ratio,
        AxisRatios::default()
    );
}

#[test]
fn resitting_keeps_the_ratio_unless_told_to_clear_it() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);
    assert!(begin(&mut world, seat, 0, window, x_movable()));
    remember_ratio_at_300(&mut world, window);

    assert!(!resit_osuwari(
        &mut world,
        window,
        false,
        PlacementRoute::Resnap
    ));
    assert_eq!(position_of(&world, window), Point { x: 300, y: SEAT.y });

    assert!(resit_osuwari(
        &mut world,
        window,
        true,
        PlacementRoute::Resnap
    ));
    assert_eq!(position_of(&world, window), SEAT);
}

#[test]
fn stopping_removes_the_state_rewrites_the_anchor_and_logs() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);
    assert!(begin(&mut world, seat, 0, window, OsuwariSpec::default()));

    let (_, events) = capture(|| end_osuwari(&mut world, window, Anchor::Free, true));

    assert!(world.get::<OsuwariSeat>(window).is_none());
    assert_eq!(
        anchor_of(&world, window),
        (
            Anchor::Free,
            AnchorSource {
                descript: Anchor::Bottom,
                by_script: true,
            }
        )
    );
    assert!(world.get::<DragConfig>(window).unwrap().move_window);
    assert_eq!(position_of(&world, window), SEAT, "止めても窓は動かさない");
    let stopped = events_with(&events, "osuwari_stopped");
    assert_eq!(stopped.len(), 1, "{events:?}");
    assert!(
        ["seat", "ghost", "scope"]
            .iter()
            .all(|name| stopped[0].field(name).is_some())
    );
}

#[test]
fn the_sakura_and_the_kero_begin_and_stop_separately() {
    let (mut world, seat) = rig();
    let sakura = spawn_char(&mut world, seat, 0);
    let kero = spawn_char(&mut world, seat, 1);

    assert!(begin(&mut world, seat, 0, sakura, OsuwariSpec::default()));
    assert_eq!(world.get::<Anchored>(kero).unwrap().0, Anchor::Free);
    assert!(world.get::<OsuwariSeat>(kero).is_none());
    assert_eq!(position_of(&world, kero), START);

    assert!(begin(&mut world, seat, 1, kero, OsuwariSpec::default()));
    end_osuwari(&mut world, sakura, Anchor::Free, true);

    assert!(world.get::<OsuwariSeat>(sakura).is_none());
    assert!(world.get::<OsuwariSeat>(kero).is_some());
    assert_eq!(world.get::<Anchored>(kero).unwrap().0, Anchor::Osuwari);
}

#[test]
fn a_target_other_than_fix_logs_that_no_target_is_searched_on_every_begin() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);

    let (_, events) = capture(|| {
        for _ in 0..2 {
            assert!(begin(&mut world, seat, 0, window, OsuwariSpec::default()));
        }
        assert!(begin(
            &mut world,
            seat,
            0,
            window,
            OsuwariSpec {
                target: OsuwariTarget::Fix,
                ..OsuwariSpec::default()
            }
        ));
    });

    let searched = events_with(&events, "osuwari_no_target_search");
    assert_eq!(searched.len(), 2, "{events:?}");
}

#[test]
fn each_unreadable_option_is_logged_once_with_its_name_and_value() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);
    let (spec, notes) = parse_osuwari_tokens(&["--bogus=1", "--interval=abc"]);
    assert_eq!(notes.len(), 2);

    let (_, events) = capture(|| {
        assert!(begin_osuwari(
            &mut world, seat, 0, window, spec, true, &notes
        ))
    });

    let ignored = events_with(&events, "osuwari_option_ignored");
    assert_eq!(ignored.len(), 2, "{events:?}");
    for (event, note) in ignored.iter().zip(&notes) {
        assert_eq!(event.field("option"), Some(note.option.as_str()));
        assert_eq!(event.field("value"), Some(note.value.as_str()));
    }
}

#[test]
fn beginning_and_stopping_leave_the_z_order_alone() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);
    let before = world.get::<WindowPos>(window).unwrap().zorder;

    assert!(begin(&mut world, seat, 0, window, OsuwariSpec::default()));
    end_osuwari(&mut world, window, Anchor::Free, true);

    assert_eq!(world.get::<WindowPos>(window).unwrap().zorder, before);
    assert!(world.get_resource::<ZOrderChainPlan>().is_none());
}

#[test]
fn a_sticky_child_is_not_begun_and_is_logged() {
    let (mut world, seat) = rig();
    let _parent = spawn_char(&mut world, seat, 0);
    let child = spawn_char(&mut world, seat, 1);
    seed_sticky_descript(&mut world, seat, None);
    assert!(apply_set_sticky(
        &mut world,
        seat,
        &["0".into(), "1".into()]
    ));

    let (begun, events) = capture(|| begin(&mut world, seat, 1, child, OsuwariSpec::default()));

    assert!(!begun);
    assert!(world.get::<OsuwariSeat>(child).is_none());
    assert_eq!(world.get::<Anchored>(child).unwrap().0, Anchor::Free);
    assert_eq!(events_with(&events, "osuwari_sticky_child").len(), 1);
    assert!(events_with(&events, "osuwari_started").is_empty());
}

#[test]
fn an_unknown_size_defers_the_seat_but_still_begins() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);
    world.get_mut::<WindowPos>(window).unwrap().size = None;

    let (begun, events) = capture(|| begin(&mut world, seat, 0, window, OsuwariSpec::default()));

    assert!(begun);
    assert_eq!(position_of(&world, window), START);
    assert!(world.get::<OsuwariSeat>(window).is_some());
    let deferred = events_with(&events, "osuwari_seat_deferred");
    assert_eq!(deferred.len(), 1, "{events:?}");
    assert_eq!(deferred[0].field("reason"), Some("\"char_size_unknown\""));
}

#[test]
fn the_descript_options_are_read_again_without_a_record() {
    let (mut world, seat) = rig();
    put_seat_state(
        &mut world,
        seat,
        DefaultPlacementBasis {
            source: DescriptSource {
                ghost_kv: BTreeMap::new(),
                shell_kv: BTreeMap::from([
                    (
                        "sakura.seriko.alignmenttodesktop".to_owned(),
                        "osuwari,--xmove,--bogus=1".to_owned(),
                    ),
                    (
                        "kero.seriko.alignmenttodesktop".to_owned(),
                        "bottom".to_owned(),
                    ),
                ]),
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

    let (specs, events) =
        capture(|| [0, 1, 7].map(|scope| descript_osuwari_spec(&world, seat, scope)));

    assert_eq!(specs, [Some(x_movable()), None, None]);
    assert!(events_with(&events, "osuwari_option_ignored").is_empty());
}

#[test]
fn a_dragged_window_begins_but_is_seated_only_after_the_drag() {
    let (mut world, seat) = rig();
    let window = spawn_char(&mut world, seat, 0);
    begin_char_drag(&mut world, window);

    let (begun, events) = capture(|| begin(&mut world, seat, 0, window, OsuwariSpec::default()));

    assert!(begun);
    assert_eq!(world.get::<Anchored>(window).unwrap().0, Anchor::Osuwari);
    assert!(world.get::<OsuwariSeat>(window).is_some());
    assert_eq!(position_of(&world, window), START);
    let deferred = events_with(&events, "osuwari_seat_deferred");
    assert_eq!(deferred.len(), 1, "{events:?}");
    assert_eq!(deferred[0].field("reason"), Some("\"dragging\""));
}
