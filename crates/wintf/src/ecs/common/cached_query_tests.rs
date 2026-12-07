use std::cell::Cell;

use bevy_ecs::prelude::*;

use super::{CachedQuery, with_cached_query};

#[derive(Component)]
struct Mark;

thread_local! {
    static MARKS: CachedQuery<Entity, With<Mark>> = const { Cell::new(None) };
}

fn count(world: &mut World) -> usize {
    with_cached_query(&MARKS, world, |q, world| q.iter(world).count())
}

#[test]
fn alternating_worlds_each_see_their_own_entities() {
    let mut a = World::new();
    let mut b = World::new();
    a.spawn(Mark);
    b.spawn(Mark);
    b.spawn(Mark);

    assert_eq!(count(&mut a), 1);
    assert_eq!(count(&mut b), 2);
    assert_eq!(count(&mut a), 1);
}

#[test]
fn entities_spawned_after_the_first_call_are_seen() {
    let mut world = World::new();
    world.spawn(Mark);
    assert_eq!(count(&mut world), 1);
    world.spawn((Mark, Name::new("new archetype")));
    assert_eq!(count(&mut world), 2);
}
