//! 交代モードの間、席を持たない注文と後始末の宛先・先頭のゴーストが表示中の席になることのテスト。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_placement::seat::forget_seat;

use super::*;
use crate::ghost_quit::QuitSeat;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_seats_shutdown::lead_seat;
use crate::ghost_session::ghost_seats::{front_seat, orderless_target_seat};
use areka_interface::seat_closing::{CloseScope, SeatClosing};

fn three() -> (World, [GhostSeatId; 3]) {
    let mut world = World::new();
    install(&mut world);
    let seats = ["A", "B", "C"].map(|name| {
        let (kanade, _rx) = mpsc::channel();
        let (_tx, notices) = mpsc::channel();
        add_seat_for_test(
            &mut world,
            SeatFixture {
                name: name.to_owned(),
                sakura_name: String::new(),
                ghost_dir: PathBuf::from(format!("ghost/{name}")),
                kanade,
                notices,
                scopes: vec![0],
            },
        )
    });
    (world, seats)
}

fn targets(
    world: &World,
) -> (
    Option<GhostSeatId>,
    Option<GhostSeatId>,
    Option<GhostSeatId>,
) {
    (
        displayed_seat(world),
        orderless_target_seat(world),
        lead_seat(world),
    )
}

#[test]
fn while_on_both_destinations_follow_the_displayed_seat_and_its_changes() {
    let (mut world, [_, b, c]) = three();
    enter_for_test(&mut world, b);
    assert_eq!(targets(&world), (Some(b), Some(b), Some(b)));

    enter_for_test(&mut world, c);
    assert_eq!(targets(&world), (Some(c), Some(c), Some(c)));
}

#[test]
fn the_seat_that_began_the_ending_stays_the_lead_seat() {
    let (mut world, [a, b, _]) = three();
    enter_for_test(&mut world, b);
    world.insert_resource(QuitSeat(a));
    assert_eq!(lead_seat(&world), Some(a));
}

#[test]
fn while_off_destinations_are_the_earliest_seat() {
    let (world, [a, _, _]) = three();
    assert_eq!(targets(&world), (None, Some(a), Some(a)));
}

#[test]
fn a_displayed_seat_already_vacated_falls_back_to_the_earliest_remaining() {
    let (mut world, [a, b, _]) = three();
    enter_for_test(&mut world, b);
    forget_seat(&mut world, b);
    assert_eq!(targets(&world), (None, Some(a), Some(a)));
}

#[test]
fn closing_everyone_while_on_keeps_the_displayed_seat_until_it_is_gone() {
    let (mut world, [a, b, _]) = three();
    enter_for_test(&mut world, b);
    let _ = lock(&world.resource::<SwapBoard>().0).suspend();
    assert_eq!(targets(&world), (Some(b), Some(b), Some(b)));

    forget_seat(&mut world, b);
    assert_eq!(targets(&world), (None, Some(a), Some(a)));
}

#[test]
fn closing_everyone_while_off_keeps_the_earliest_seat() {
    let (world, [a, _, _]) = three();
    let _ = lock(&world.resource::<SwapBoard>().0).suspend();
    assert_eq!(targets(&world), (None, Some(a), Some(a)));
}

fn close(world: &mut World, seat: GhostSeatId) {
    world
        .get_resource_or_init::<SeatClosing>()
        .accept(seat, CloseScope::One, false);
}

#[test]
fn while_off_the_front_is_the_earliest_seat_that_is_not_closing() {
    let (mut world, [a, b, c]) = three();
    assert_eq!(front_seat(&world), Some(a));

    close(&mut world, a);
    assert_eq!(front_seat(&world), Some(b));
    assert_eq!(
        orderless_target_seat(&world),
        Some(a),
        "注文の宛先は変わらない"
    );

    close(&mut world, b);
    close(&mut world, c);
    assert_eq!(front_seat(&world), None);
}

/// 隠れた席は、表示中の席が止まりかけでも、もう降りていても、先頭のゴーストにならない。
#[test]
fn while_on_the_front_is_only_the_displayed_seat() {
    let (mut world, [_, b, c]) = three();
    enter_for_test(&mut world, b);
    assert_eq!(front_seat(&world), Some(b));

    close(&mut world, b);
    assert_eq!(front_seat(&world), None);

    forget_seat(&mut world, b);
    assert_eq!(front_seat(&world), None);

    enter_for_test(&mut world, c);
    assert_eq!(front_seat(&world), Some(c));
}
