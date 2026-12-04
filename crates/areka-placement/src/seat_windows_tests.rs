//! 席の entity の窓の正本の決定論の檻。

use super::*;
use crate::seat::{GhostSeatNames, forget_seat};
use crate::spawn::spawn_ghost_windows;
use crate::spawn::test_support::{titles, two_scope_placements};

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_string(),
        sakura_name: format!("{name}の本体"),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn windows_of(world: &mut World, seat: GhostSeatId) -> GhostWindows {
    spawn_ghost_windows(world, seat, &two_scope_placements(), &titles())
}

#[test]
fn windows_live_on_their_seat_entity() {
    let mut world = World::new();
    let a = seat(&mut world, "A");
    let b = seat(&mut world, "B");
    let gw_a = windows_of(&mut world, a);
    let gw_b = windows_of(&mut world, b);

    let read_a = seat_windows(&world, a).expect("席 A の窓の正本");
    let read_b = seat_windows(&world, b).expect("席 B の窓の正本");
    assert_eq!(read_a.char_window(0), gw_a.char_window(0));
    assert_eq!(read_b.char_window(0), gw_b.char_window(0));
    assert_ne!(read_a.char_window(0), read_b.char_window(0));
}

#[test]
fn removing_a_window_marker_drops_the_scope_from_its_own_seat_only() {
    let mut world = World::new();
    let a = seat(&mut world, "A");
    let b = seat(&mut world, "B");
    let gw_a = windows_of(&mut world, a);
    windows_of(&mut world, b);

    world.despawn(gw_a.char_window(1).unwrap());

    assert_eq!(
        seat_windows(&world, a)
            .unwrap()
            .scopes()
            .collect::<Vec<_>>(),
        vec![0]
    );
    assert_eq!(
        seat_windows(&world, b)
            .unwrap()
            .scopes()
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
}

#[test]
fn forgetting_a_seat_takes_its_windows_registry_with_it() {
    let mut world = World::new();
    let a = seat(&mut world, "A");
    let gw_a = windows_of(&mut world, a);

    forget_seat(&mut world, a);
    world.despawn(gw_a.char_window(0).unwrap());

    assert!(seat_windows(&world, a).is_none());
}

#[test]
fn windows_of_a_seat_without_its_entity_get_no_registry() {
    let mut world = World::new();
    let a = seat(&mut world, "A");
    forget_seat(&mut world, a);

    let gw = windows_of(&mut world, a);

    assert!(gw.char_window(0).is_some());
    assert!(seat_windows(&world, a).is_none());
    assert_eq!(world.resource::<GhostSeatIndex>().len(), 0);
}

#[test]
fn removing_one_seats_windows_leaves_the_other_seat() {
    let mut world = World::new();
    let a = seat(&mut world, "A");
    let b = seat(&mut world, "B");
    windows_of(&mut world, a);
    windows_of(&mut world, b);

    remove_seat_state::<GhostWindows>(&mut world, a);

    assert!(seat_windows(&world, a).is_none());
    assert!(seat_windows(&world, b).is_some());
}

#[test]
fn advancing_one_seats_epoch_leaves_the_other_seat() {
    let mut world = World::new();
    let a = seat(&mut world, "A");
    let b = seat(&mut world, "B");

    advance_seat_windows_epoch(&mut world, a);
    forget_seat(&mut world, b);

    assert_eq!(
        (seat_windows_epoch(&world, a), seat_windows_epoch(&world, b)),
        (Some(1), None)
    );
}

#[test]
fn seat_state_is_kept_per_seat() {
    use crate::chain_finalize::{ChainFinalizeStall, ChainFinalized};

    let mut world = World::new();
    let a = seat(&mut world, "A");
    let b = seat(&mut world, "B");
    put_seat_state(&mut world, a, ChainFinalized);
    seat_state_or_default::<ChainFinalizeStall>(&mut world, b)
        .expect("席 B の entity")
        .deferrals = 3;

    assert!(seat_state::<ChainFinalized>(&world, a).is_some());
    assert!(seat_state::<ChainFinalized>(&world, b).is_none());
    assert!(seat_state::<ChainFinalizeStall>(&world, a).is_none());
    assert_eq!(
        take_seat_state::<ChainFinalizeStall>(&mut world, b).map(|s| s.deferrals),
        Some(3)
    );
    assert!(seat_state::<ChainFinalizeStall>(&world, b).is_none());
}
