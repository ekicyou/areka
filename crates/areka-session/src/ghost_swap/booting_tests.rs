//! 席のゴーストが起動の途中かを引く読み口のテスト。

use std::sync::{Arc, Mutex};

use areka_ghost::TalkGate;
use areka_kanade::talk::StartKind;
use dola::time::testing::at_ms;

use super::gate::tests::{start, world_at};
use super::gate::{bind_pending, enroll};
use super::*;
use crate::seat_roster::tests::seats;

fn world() -> World {
    world_at(&Arc::new(Mutex::new(at_ms(0))))
}

fn gate_at(world: &mut World, seat: GhostSeatId) -> Box<dyn TalkGate> {
    let gate = enroll(world).expect("置き場が在る");
    bind_pending(world, seat);
    gate
}

#[test]
fn a_bound_ghost_is_booting_until_its_first_script_and_again_after_a_reboot() {
    let mut world = world();
    let seat = seats(1)[0];

    let gate = gate_at(&mut world, seat);
    assert!(is_booting(&world, seat));
    let _ = gate.admit(&start(1, "A", StartKind::Replacing));
    assert!(!is_booting(&world, seat));

    let _rebooted = gate_at(&mut world, seat);
    assert!(is_booting(&world, seat));
}

#[test]
fn a_ghost_is_not_booting_after_the_boot_ended() {
    let mut world = world();
    let seat = seats(1)[0];
    let _gate = gate_at(&mut world, seat);

    boot_ended(&world, seat);

    assert!(!is_booting(&world, seat));
}

#[test]
fn a_seat_without_a_gate_or_a_world_without_the_board_is_not_booting() {
    let seat = seats(1)[0];

    assert!(!is_booting(&world(), seat));
    assert!(!is_booting(&World::new(), seat));
}

#[test]
fn mark_booting_for_test_makes_the_seat_booting() {
    let mut world = world();
    let [first, second] = [seats(2)[0], seats(2)[1]];

    mark_booting_for_test(&mut world, first);

    assert!(is_booting(&world, first));
    assert!(!is_booting(&world, second));
}
