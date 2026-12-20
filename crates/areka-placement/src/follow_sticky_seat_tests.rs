//! 2 つの席が同じスコープ番号の窓を持つ World で、組の相手探しが自分の席の窓だけを見る檻。

use bevy_ecs::prelude::*;
use wintf::ecs::Point;
use wintf::ecs::drag::DragConfig;
use wintf::ecs::window::drain_window_pos_commands;

use super::super::chain_finalize::ScriptPlaced;
use super::super::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};
use super::sticky_follow::{
    StickyStep, begin_char_drag, follow_partners_on_drag, follow_sticky_move,
};
use super::test_support::{
    fake_handle, point, position_of, single_monitor_snapshot, window_pos_sized,
};
use super::{Anchored, BalloonFollow, CharWindowMarker, OffsetBase};
use crate::resolver::{Anchor, PointPx};
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use crate::shared_test_support::events_with;
use crate::spawn::GhostWindowMarker;
use log_capture_kit::capture;

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn spawn_char(world: &mut World, seat: GhostSeatId, scope: usize, pos: (i32, i32)) -> Entity {
    let raw = 0x1000 + seat.get() as usize * 0x100 + scope * 0x10;
    let balloon = world
        .spawn((fake_handle(raw + 1), window_pos_sized(0, 0, 200, 100)))
        .id();
    world
        .spawn((
            GhostWindowMarker { seat },
            fake_handle(raw),
            window_pos_sized(pos.0, pos.1, 434, 687),
            CharWindowMarker { scope },
            Anchored(Anchor::Free),
            DragConfig::default(),
            BalloonFollow::new(balloon, OffsetBase::unpinned(PointPx { x: -412, y: -25 })),
        ))
        .id()
}

fn group(world: &mut World, seat: GhostSeatId) {
    seed_sticky_descript(world, seat, None);
    assert!(apply_set_sticky(world, seat, &["0".into(), "1".into()]));
}

struct TwoSeats {
    world: World,
    a: [Entity; 2],
    b: [Entity; 2],
    seat_a: GhostSeatId,
}

/// 席 B を先に据え、同じスコープ番号の窓を問い合わせで先に見つかる側に置く。
fn two_seats() -> TwoSeats {
    let mut world = World::new();
    world.insert_resource(single_monitor_snapshot());
    let (seat_b, seat_a) = (seat(&mut world, "B"), seat(&mut world, "A"));
    let b = [
        spawn_char(&mut world, seat_b, 0, (100, 100)),
        spawn_char(&mut world, seat_b, 1, (300, 100)),
    ];
    let a = [
        spawn_char(&mut world, seat_a, 0, (500, 200)),
        spawn_char(&mut world, seat_a, 1, (900, 150)),
    ];
    group(&mut world, seat_b);
    group(&mut world, seat_a);
    TwoSeats {
        world,
        a,
        b,
        seat_a,
    }
}

fn finish(world: World) {
    drop(world);
    let _residue = drain_window_pos_commands();
}

#[test]
fn a_drag_moves_only_the_partner_in_the_dragged_windows_seat() {
    let TwoSeats {
        mut world, a, b, ..
    } = two_seats();

    begin_char_drag(&mut world, a[0]);
    follow_partners_on_drag(&mut world, a[0], point(530, 215));

    assert_eq!(
        (position_of(&world, a[1]), position_of(&world, b[1])),
        (Point { x: 930, y: 165 }, Point { x: 300, y: 100 }),
        "(席 A の相手, 席 B の同じスコープの窓)"
    );
    finish(world);
}

#[test]
fn a_move_cue_moves_only_the_partner_in_its_seat() {
    let TwoSeats {
        mut world,
        a,
        b,
        seat_a,
    } = two_seats();

    follow_sticky_move(
        &mut world,
        seat_a,
        0,
        PointPx { x: 40, y: 0 },
        StickyStep::Final,
    );

    assert_eq!(
        (
            position_of(&world, a[1]),
            world.get::<ScriptPlaced>(a[1]).is_some(),
            position_of(&world, b[1]),
            world.get::<ScriptPlaced>(b[1]).is_some(),
        ),
        (
            Point { x: 940, y: 150 },
            true,
            Point { x: 300, y: 100 },
            false
        ),
        "(席 A の相手の位置, 印, 席 B の同じスコープの窓の位置, 印)"
    );
    finish(world);
}

#[test]
fn a_group_member_without_a_window_in_its_seat_is_absent_even_if_another_seat_has_one() {
    let mut world = World::new();
    let (seat_b, seat_a) = (seat(&mut world, "B"), seat(&mut world, "A"));
    spawn_char(&mut world, seat_b, 1, (300, 100));
    spawn_char(&mut world, seat_a, 0, (500, 200));
    seed_sticky_descript(&mut world, seat_a, None);

    let (accepted, events) =
        capture(|| apply_set_sticky(&mut world, seat_a, &["0".into(), "1".into()]));

    let absent: Vec<Option<String>> = events_with(&events, "sticky_member_absent")
        .iter()
        .map(|e| e.field("scope").map(str::to_owned))
        .collect();
    assert_eq!(
        (accepted, absent),
        (true, vec![Some("1".to_owned())]),
        "(受け付けた, 窓の無いスコープの記録)"
    );
    finish(world);
}
