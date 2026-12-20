// お座りの窓への `\![move]` のテスト。
//
// 主モニタ 1 枚の headless World で scope1 を座らせ、`apply_move_directive` を駆動する。

use areka_emo_compose::ScaleRatio;
use areka_placement::follow::{
    AxisRatio, MonitorDpiEntry, MonitorDpiTable, MonitorSnapshot, OsuwariSeat, ShownShellScale,
    begin_osuwari,
};
use areka_placement::osuwari_args::OsuwariSpec;
use areka_placement::resolver::{Anchor, PointPx, RectPx, SizePx};
use areka_placement::seat::GhostSeatId;
use areka_placement::source::GhostTitles;
use areka_placement::test_support::give_fake_handles;
use bevy_ecs::prelude::*;
use wintf::ecs::WindowHandle;

use super::apply_move_directive;
use crate::move_cue::apply_move_tests::{directive_for_scope1, placement, pos_of};

/// 300×434 の窓の足元の中央を作業領域 (0,0)-(1920,1040) の中央に重ねた位置。
const SEAT: (i32, i32) = (960 - 150, 520 - 434);

fn seated(spec: OsuwariSpec) -> (World, Entity) {
    let mut world = World::new();
    let gw = areka_placement::test_support::spawn_first_seat_windows(
        &mut world,
        &[
            placement(
                0,
                PointPx { x: 1000, y: 300 },
                SizePx { w: 400, h: 687 },
                Anchor::Free,
                false,
            ),
            placement(
                1,
                PointPx { x: 200, y: 500 },
                SizePx { w: 300, h: 434 },
                Anchor::Free,
                false,
            ),
        ],
        &GhostTitles::from_scope_titles([(0, "a".to_string()), (1, "b".to_string())]),
    );
    give_fake_handles(&mut world, &gw);
    let work = RectPx {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![work],
    });
    world.insert_resource(MonitorDpiTable {
        entries: vec![MonitorDpiEntry {
            bounds: RectPx {
                bottom: 1080,
                ..work
            },
            dpi: 96,
            handle: 1,
            is_primary: true,
        }],
    });
    let window = gw.char_window(1).unwrap();
    world
        .entity_mut(window)
        .insert(ShownShellScale(ScaleRatio::ONE));
    assert!(begin_osuwari(
        &mut world,
        GhostSeatId::FIRST,
        1,
        window,
        spec,
        true,
        &[]
    ));
    assert_eq!(at(&world, window), SEAT);
    (world, window)
}

fn at(world: &World, e: Entity) -> (i32, i32) {
    let p = pos_of(world, e);
    (p.x, p.y)
}

fn script_move(world: &mut World, tokens: &[&str]) -> bool {
    apply_move_directive(
        world,
        GhostSeatId::FIRST,
        &directive_for_scope1(tokens),
        ScaleRatio::ONE,
    )
}

fn seat_of(world: &World, e: Entity) -> &OsuwariSeat {
    world.get::<OsuwariSeat>(e).unwrap()
}

#[test]
fn a_move_toward_an_axis_that_cannot_move_returns_to_the_seat_in_the_same_call() {
    let (mut world, window) = seated(OsuwariSpec::default());

    assert!(script_move(&mut world, &["--X=10", "--Y=20"]));

    assert_eq!(at(&world, window), SEAT);
    assert_eq!(seat_of(&world, window).ratio.x, None);
    assert_eq!(seat_of(&world, window).ratio.y, None);
}

#[test]
fn a_move_along_a_movable_axis_clamps_into_range_and_remembers_the_ratio() {
    let (mut world, window) = seated(OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    });

    // 範囲 0..=1620 の左から 3/4。
    assert!(script_move(&mut world, &["--X=1215", "--Y=20"]));
    assert_eq!(at(&world, window), (1215, SEAT.1));
    assert_eq!(
        seat_of(&world, window).ratio.x,
        Some(AxisRatio {
            offset: 1215,
            range: 1620
        })
    );
    assert_eq!(
        seat_of(&world, window).last_placed,
        Some(PointPx { x: 1215, y: SEAT.1 })
    );

    // 範囲の外へは端で止まる。
    assert!(script_move(&mut world, &["--X=5000"]));
    assert_eq!(at(&world, window), (1620, SEAT.1));
}

#[test]
fn a_refused_write_keeps_the_ratio_and_the_last_position() {
    let (mut world, window) = seated(OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    });
    let before = seat_of(&world, window).clone();
    world.entity_mut(window).remove::<WindowHandle>();

    assert!(!script_move(&mut world, &["--X=1215"]));

    assert_eq!(at(&world, window), SEAT);
    assert_eq!(seat_of(&world, window).ratio, before.ratio);
    assert_eq!(seat_of(&world, window).last_placed, before.last_placed);
}

#[test]
fn resolving_returns_the_seat_commit_without_settling_and_landing_settles_it() {
    let (mut world, window) = seated(OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    });
    let before = seat_of(&world, window).clone();

    let dest = super::resolve_move_destination(
        &mut world,
        GhostSeatId::FIRST,
        &directive_for_scope1(&["--X=1215"]),
        ScaleRatio::ONE,
    )
    .unwrap();
    assert_eq!(dest.to, PointPx { x: 1215, y: SEAT.1 });
    assert!(dest.commit.is_some());
    assert_eq!(at(&world, window), SEAT);
    assert_eq!(seat_of(&world, window).ratio, before.ratio);
    assert_eq!(seat_of(&world, window).last_placed, before.last_placed);

    assert!(super::land_move(
        &mut world,
        GhostSeatId::FIRST,
        &dest,
        areka_placement::follow::StickyStep::Final
    ));
    assert_eq!(at(&world, window), (1215, SEAT.1));
    assert_eq!(
        seat_of(&world, window).last_placed,
        Some(PointPx { x: 1215, y: SEAT.1 })
    );
}
