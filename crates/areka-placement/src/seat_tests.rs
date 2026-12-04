//! 席の表・席の entity・消し方の登録の決定論の檻。

use super::*;
use std::marker::PhantomData;
use std::rc::Rc;

struct Wiring(PhantomData<Rc<()>>);

fn forget_wiring(world: &mut World, seat: GhostSeatId) {
    if let Some(mut map) = world.get_non_send_mut::<GhostSeatMap<Wiring>>() {
        map.remove(seat);
    }
}

fn names(name: &str) -> GhostSeatNames {
    GhostSeatNames {
        name: name.to_string(),
        sakura_name: format!("{name}の本体"),
    }
}

fn world_with_wiring() -> World {
    let mut world = World::new();
    world.init_resource::<GhostSeatIndex>();
    world.init_resource::<GhostSeatForgetters>();
    world.insert_non_send(GhostSeatMap::<Wiring>::default());
    world
        .resource_mut::<GhostSeatForgetters>()
        .register(forget_wiring);
    world
}

fn seat_with_wiring(world: &mut World, name: &str) -> (GhostSeatId, Entity) {
    let (seat, entity) = GhostSeatIndex::allocate(world, names(name));
    world
        .non_send_mut::<GhostSeatMap<Wiring>>()
        .insert(seat, Wiring(PhantomData));
    (seat, entity)
}

#[test]
fn ids_start_at_one_and_follow_boot_order() {
    let mut world = world_with_wiring();
    let (a, entity_a) = seat_with_wiring(&mut world, "A");
    let (b, entity_b) = seat_with_wiring(&mut world, "B");

    assert_eq!(a.get(), 1);
    assert_eq!(b.get(), 2);
    assert_eq!(a.to_string(), "1");
    let index = world.resource::<GhostSeatIndex>();
    assert_eq!(index.in_boot_order().collect::<Vec<_>>(), vec![a, b]);
    assert_eq!(index.entity(a), Some(entity_a));
    assert_eq!(index.entity(b), Some(entity_b));
    assert_eq!(index.len(), 2);
    assert_eq!(world.get::<GhostSeat>(entity_b).map(|s| s.id), Some(b));
    let seat_names = world.get::<GhostSeatNames>(entity_a).unwrap();
    assert_eq!(seat_names.name, "A");
    assert_eq!(seat_names.sakura_name, "Aの本体");
}

#[test]
fn forgetting_one_seat_keeps_the_other_and_clears_every_store() {
    let mut world = world_with_wiring();
    let (a, entity_a) = seat_with_wiring(&mut world, "A");
    let (b, entity_b) = seat_with_wiring(&mut world, "B");

    forget_seat(&mut world, a);

    let index = world.resource::<GhostSeatIndex>();
    assert_eq!(index.entity(a), None);
    assert_eq!(index.in_boot_order().collect::<Vec<_>>(), vec![b]);
    assert_eq!(index.len(), 1);
    assert!(world.get_entity(entity_a).is_err());
    assert!(world.get::<GhostSeat>(entity_b).is_some());
    let map = world.non_send::<GhostSeatMap<Wiring>>();
    assert!(map.get(a).is_none());
    assert!(map.get(b).is_some());
}

#[test]
fn ids_are_not_reused_after_a_seat_is_forgotten() {
    let mut world = world_with_wiring();
    let (a, _) = seat_with_wiring(&mut world, "A");
    let (b, _) = seat_with_wiring(&mut world, "B");
    forget_seat(&mut world, b);
    forget_seat(&mut world, a);

    let (c, _) = seat_with_wiring(&mut world, "C");

    assert_eq!(c.get(), 3);
    assert_eq!(
        world
            .resource::<GhostSeatIndex>()
            .in_boot_order()
            .collect::<Vec<_>>(),
        vec![c]
    );
}

#[test]
fn forgetting_a_seat_twice_is_harmless() {
    let mut world = world_with_wiring();
    let (a, entity_a) = seat_with_wiring(&mut world, "A");
    forget_seat(&mut world, a);

    forget_seat(&mut world, a);

    assert!(world.get_entity(entity_a).is_err());
    assert_eq!(world.resource::<GhostSeatIndex>().len(), 0);
}

#[test]
fn seat_scope_reads_seat_and_scope_from_each_ghost_window() {
    use crate::spawn::spawn_ghost_windows;
    use crate::spawn::test_support::{titles, two_scope_placements};

    let mut world = World::new();
    let (a, _) = GhostSeatIndex::allocate(&mut world, names("A"));
    let (b, _) = GhostSeatIndex::allocate(&mut world, names("B"));
    let windows_a = spawn_ghost_windows(&mut world, a, &two_scope_placements(), &titles());
    let windows_b = spawn_ghost_windows(&mut world, b, &two_scope_placements(), &titles());

    for (seat, windows) in [(a, &windows_a), (b, &windows_b)] {
        for scope in [0, 1] {
            let char_window = windows
                .char_window(scope)
                .expect("スコープのキャラ窓がある");
            let balloon_window = windows
                .balloon_window(scope)
                .expect("スコープのバルーン窓がある");
            assert_eq!(seat_scope(&world, char_window), Some((seat, scope)));
            assert_eq!(seat_scope(&world, balloon_window), Some((seat, scope)));
        }
    }
}

#[test]
fn seat_scope_is_none_for_entities_that_are_not_scoped_ghost_windows() {
    use crate::spawn::GhostWindowMarker;

    let mut world = World::new();
    let (seat, seat_entity) = GhostSeatIndex::allocate(&mut world, names("A"));
    let unscoped = world.spawn(GhostWindowMarker { seat }).id();
    let plain = world.spawn_empty().id();
    world.despawn(plain);

    assert_eq!(seat_scope(&world, seat_entity), None);
    assert_eq!(seat_scope(&world, unscoped), None);
    assert_eq!(seat_scope(&world, plain), None);
}
