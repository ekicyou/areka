//! 交代モードの間、席を持たない注文と後始末の宛先が表示中の席になることのテスト。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_placement::seat::forget_seat;

use super::*;
use crate::ghost_quit::QuitSeat;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_seats_shutdown::lead_seat;
use crate::ghost_session::ghost_seats::orderless_target_seat;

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
    let _ = lock(&world.resource::<GhostSwap>().board).suspend();
    assert_eq!(targets(&world), (Some(b), Some(b), Some(b)));

    forget_seat(&mut world, b);
    assert_eq!(targets(&world), (None, Some(a), Some(a)));
}

#[test]
fn closing_everyone_while_off_keeps_the_earliest_seat() {
    let (world, [a, _, _]) = three();
    let _ = lock(&world.resource::<GhostSwap>().board).suspend();
    assert_eq!(targets(&world), (None, Some(a), Some(a)));
}
