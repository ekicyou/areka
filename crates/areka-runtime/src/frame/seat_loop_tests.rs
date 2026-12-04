use std::sync::mpsc;

use areka_placement::seat::{
    GhostSeatIndex, GhostSeatNames, forget_seat, in_seat_map, put_in_seat_map,
};
use bevy_ecs::world::World;

use super::super::RuntimeWiring;
use super::super::test_support::{headless_wiring_with, zero_clock};
use super::for_each_wired_seat;

/// 相の間に席が降りたら結線を戻さず、降りなければ同じ席へ戻す。
#[test]
fn a_seat_forgotten_during_its_phases_does_not_get_its_wiring_back() {
    let mut world = World::new();
    let names = || GhostSeatNames {
        name: String::new(),
        sakura_name: String::new(),
    };
    let (kept, _) = GhostSeatIndex::allocate(&mut world, names());
    let (gone, _) = GhostSeatIndex::allocate(&mut world, names());
    for seat in [kept, gone] {
        put_in_seat_map(
            &mut world,
            seat,
            headless_wiring_with(mpsc::channel().1, zero_clock()),
        );
    }

    let mut visited = Vec::new();
    for_each_wired_seat(&mut world, |_, seat, world| {
        visited.push(seat);
        if seat == gone {
            forget_seat(world, seat);
        }
    });

    assert_eq!(
        (
            visited,
            in_seat_map::<RuntimeWiring>(&world, kept).is_some(),
            in_seat_map::<RuntimeWiring>(&world, gone).is_some(),
        ),
        (vec![kept, gone], true, false)
    );
}
