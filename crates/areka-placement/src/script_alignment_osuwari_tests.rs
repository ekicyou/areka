//! 台本のお座りの語（[`super`]）を、本番と同じ窓の一式を組んだ画面なしの World で固定する。

use std::collections::BTreeMap;
use std::path::PathBuf;

use bevy_ecs::prelude::*;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::Point;

use super::super::follow::{
    AnchorSource, Anchored, MonitorDpiEntry, MonitorDpiTable, MonitorSnapshot, OsuwariSeat,
};
use super::super::osuwari_args::{OsuwariNoteReason, OsuwariSpec};
use super::super::resolver::{Anchor, PointPx, RectPx, ScopePlacement, SizePx};
use super::super::source::{DescriptSource, GhostTitles};
use super::*;
use crate::reseed::BalloonPlacementInputs;
use crate::reseed::test_support::position_of;
use crate::reset_pos::DefaultPlacementBasis;
use crate::seat::GhostSeatId;
use crate::seat_windows::SeatWindowsForTest as _;
use crate::seat_windows::put_seat_state;
use crate::shared_test_support::{events_with, placement_sized};
use crate::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};

const SEAT_ID: GhostSeatId = GhostSeatId::FIRST;
const WA: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};
const CHAR_SIZE: SizePx = SizePx { w: 200, h: 300 };
/// 足元の中央が作業領域の中央に来る位置。
const SEATED: Point = Point { x: 860, y: 220 };

/// descript が下（`bottom`）のスコープを `scopes` だけ持つ World。
fn world(scopes: usize) -> World {
    let mut world = World::new();
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![WA],
    });
    world.insert_resource(MonitorDpiTable {
        entries: vec![MonitorDpiEntry {
            bounds: RectPx { bottom: 1080, ..WA },
            dpi: 96,
            handle: 1,
            is_primary: true,
        }],
    });
    let placements: Vec<ScopePlacement> = (0..scopes)
        .map(|scope| ScopePlacement {
            anchor: Anchor::Bottom,
            ..placement_sized(
                scope,
                PointPx {
                    x: 100 + 300 * scope as i32,
                    y: 740,
                },
                PointPx { x: 10, y: 10 },
                true,
                CHAR_SIZE,
                SizePx { w: 100, h: 80 },
            )
        })
        .collect();
    let gw = crate::test_support::spawn_first_seat_windows(
        &mut world,
        &placements,
        &GhostTitles::from_scope_titles((0..scopes).map(|s| (s, s.to_string()))),
    );
    crate::test_support::give_fake_handles(&mut world, &gw);
    world
}

fn char_window(world: &World, scope: usize) -> Entity {
    world.first_seat_windows().char_window(scope).unwrap()
}

fn anchor(world: &World, scope: usize) -> Anchor {
    world.get::<Anchored>(char_window(world, scope)).unwrap().0
}

fn source(world: &World, scope: usize) -> AnchorSource {
    *world
        .get::<AnchorSource>(char_window(world, scope))
        .unwrap()
}

fn seat_spec(world: &World, scope: usize) -> Option<OsuwariSpec> {
    world
        .get::<OsuwariSeat>(char_window(world, scope))
        .map(|s| s.spec.clone())
}

fn script(world: &mut World, scope: u32, args: &[&str]) -> (bool, Vec<CapturedEvent>) {
    let word = parse_alignment_word(args);
    capture(|| apply_script_alignment(world, SEAT_ID, scope, &word))
}

/// スコープ 0 の descript を `value` にする。
fn descript_scope0(world: &mut World, value: &str) {
    put_seat_state(
        world,
        SEAT_ID,
        DefaultPlacementBasis {
            source: DescriptSource {
                ghost_kv: BTreeMap::new(),
                shell_kv: BTreeMap::from([(
                    "sakura.seriko.alignmenttodesktop".to_owned(),
                    value.to_owned(),
                )]),
                shell_dir: PathBuf::from("shell/master"),
                titles: GhostTitles::from_scope_titles([(0, "0".to_owned())]),
            },
            balloon: BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: Default::default(),
            },
            shiori_kv: BTreeMap::new(),
        },
    );
}

#[test]
fn osuwari_reads_the_options_after_it_with_spaces_around_items_trimmed() {
    let AlignmentWord::Osuwari { spec, notes } =
        parse_alignment_word(&["osuwari", " --xmove", " --x=1 ", "--bogus=2"])
    else {
        panic!("お座りの語として読んでいない");
    };
    assert_eq!(
        spec,
        OsuwariSpec {
            xmove: true,
            x: 1,
            ..OsuwariSpec::default()
        }
    );
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].option, "bogus");
    assert_eq!(notes[0].reason, OsuwariNoteReason::UnknownOption);
    assert_eq!(
        parse_alignment_word(&[" OSUWARI "]),
        AlignmentWord::Osuwari {
            spec: OsuwariSpec::default(),
            notes: Vec::new(),
        }
    );
}

#[test]
fn a_script_osuwari_without_options_seats_the_feet_at_the_work_area_centre() {
    let mut world = world(1);

    let (applied, events) = script(&mut world, 0, &["osuwari"]);

    assert!(applied);
    assert_eq!(anchor(&world, 0), Anchor::Osuwari);
    assert_eq!(
        source(&world, 0),
        AnchorSource {
            descript: Anchor::Bottom,
            by_script: true,
        }
    );
    assert_eq!(seat_spec(&world, 0), Some(OsuwariSpec::default()));
    assert_eq!(position_of(&world, char_window(&world, 0)), SEATED);
    let started = events_with(&events, "osuwari_started");
    assert_eq!(started.len(), 1, "{events:?}");
    assert_eq!(started[0].field("source"), Some("\"script\""));
}

#[test]
fn an_unreadable_script_option_is_logged_and_the_rest_still_seat() {
    let mut world = world(1);

    let (applied, events) = script(&mut world, 0, &["osuwari", "--bogus=1"]);

    assert!(applied);
    assert_eq!(position_of(&world, char_window(&world, 0)), SEATED);
    let ignored = events_with(&events, "osuwari_option_ignored");
    assert_eq!(ignored.len(), 1, "{events:?}");
    assert_eq!(ignored[0].field("option"), Some("bogus"));
}

#[test]
fn another_direction_stops_the_osuwari_and_applies_that_direction() {
    for (word, want) in [
        ("left", Anchor::Left),
        ("top", Anchor::Top),
        ("right", Anchor::Right),
        ("bottom", Anchor::Bottom),
        ("free", Anchor::Free),
        ("middle", Anchor::Free),
    ] {
        let mut world = world(1);
        assert!(script(&mut world, 0, &["osuwari"]).0);

        let (applied, events) = script(&mut world, 0, &[word]);

        assert!(applied, "{word}");
        assert_eq!(anchor(&world, 0), want, "{word}");
        assert_eq!(seat_spec(&world, 0), None, "{word}");
        assert_eq!(events_with(&events, "osuwari_stopped").len(), 1, "{word}");
        let at = position_of(&world, char_window(&world, 0));
        match want {
            Anchor::Left => assert_eq!(at.x, WA.left),
            Anchor::Top => assert_eq!(at.y, WA.top),
            Anchor::Right => assert_eq!(at.x, WA.right - CHAR_SIZE.w),
            Anchor::Bottom => assert_eq!(at.y, WA.bottom - CHAR_SIZE.h),
            Anchor::Free => assert_eq!(at, SEATED),
            Anchor::Osuwari => unreachable!(),
        }
    }
}

#[test]
fn default_after_a_script_osuwari_returns_to_the_descript_direction() {
    let mut world = world(1);
    assert!(script(&mut world, 0, &["osuwari"]).0);

    let (applied, events) = script(&mut world, 0, &["default"]);

    assert!(applied);
    assert_eq!(anchor(&world, 0), Anchor::Bottom);
    assert_eq!(seat_spec(&world, 0), None);
    assert!(!source(&world, 0).by_script);
    assert_eq!(
        position_of(&world, char_window(&world, 0)).y,
        WA.bottom - CHAR_SIZE.h
    );
    assert_eq!(events_with(&events, "osuwari_stopped").len(), 1);
}

#[test]
fn default_restarts_the_descript_osuwari_with_the_descript_options() {
    let mut world = world(1);
    descript_scope0(&mut world, "osuwari,--xmove");
    let window = char_window(&world, 0);
    world.entity_mut(window).insert(AnchorSource {
        descript: Anchor::Osuwari,
        by_script: true,
    });
    assert!(script(&mut world, 0, &["osuwari", "--x=50"]).0);
    assert_eq!(position_of(&world, window).x, SEATED.x + 50);

    let (applied, events) = script(&mut world, 0, &["default"]);

    assert!(applied);
    assert_eq!(anchor(&world, 0), Anchor::Osuwari);
    assert_eq!(
        source(&world, 0),
        AnchorSource {
            descript: Anchor::Osuwari,
            by_script: false,
        }
    );
    assert_eq!(
        seat_spec(&world, 0),
        Some(OsuwariSpec {
            xmove: true,
            ..OsuwariSpec::default()
        })
    );
    assert_eq!(position_of(&world, window), SEATED);
    let started = events_with(&events, "osuwari_started");
    assert_eq!(started.len(), 1, "{events:?}");
    assert_eq!(started[0].field("source"), Some("\"descript\""));
}

#[test]
fn specifying_osuwari_again_does_not_carry_the_previous_options() {
    let mut world = world(1);
    assert!(script(&mut world, 0, &["osuwari", "--x=50", "--xmove"]).0);
    assert_eq!(position_of(&world, char_window(&world, 0)).x, SEATED.x + 50);

    assert!(script(&mut world, 0, &["osuwari"]).0);

    assert_eq!(seat_spec(&world, 0), Some(OsuwariSpec::default()));
    assert_eq!(position_of(&world, char_window(&world, 0)), SEATED);
}

#[test]
fn the_sakura_and_the_kero_sit_and_stop_separately() {
    let mut world = world(2);
    let kero_at = position_of(&world, char_window(&world, 1));

    assert!(script(&mut world, 0, &["osuwari"]).0);
    assert_eq!(anchor(&world, 1), Anchor::Bottom);
    assert_eq!(seat_spec(&world, 1), None);
    assert_eq!(position_of(&world, char_window(&world, 1)), kero_at);

    assert!(script(&mut world, 1, &["osuwari"]).0);
    assert!(script(&mut world, 0, &["free"]).0);

    assert_eq!(anchor(&world, 0), Anchor::Free);
    assert_eq!(seat_spec(&world, 0), None);
    assert_eq!(anchor(&world, 1), Anchor::Osuwari);
    assert!(seat_spec(&world, 1).is_some());
}

#[test]
fn osuwari_on_a_sticky_child_is_not_applied_and_is_logged() {
    let mut world = world(2);
    seed_sticky_descript(&mut world, SEAT_ID, None);
    assert!(apply_set_sticky(
        &mut world,
        SEAT_ID,
        &["0".into(), "1".into()]
    ));
    let child_at = position_of(&world, char_window(&world, 1));

    let (applied, events) = script(&mut world, 1, &["osuwari"]);

    assert!(!applied);
    assert_eq!(anchor(&world, 1), Anchor::Bottom);
    assert_eq!(seat_spec(&world, 1), None);
    assert_eq!(position_of(&world, char_window(&world, 1)), child_at);
    let noted = events_with(&events, "osuwari_sticky_child");
    assert_eq!(noted.len(), 1, "{events:?}");
    assert_eq!(noted[0].field("source"), Some("\"script\""));
}
