//! 1 スコープぶんの窓づくり関数が、起動の窓と同じ部品を持つことの檻。

use bevy_ecs::prelude::*;
use wintf::ecs::Window;

use super::test_support::{n_scope_placements, n_titles};
use super::{ScopeOrigin, spawn_scope_windows};

fn component_names(world: &World, e: Entity) -> Vec<String> {
    let mut names: Vec<String> = world
        .inspect_entity(e)
        .expect("entity")
        .map(|(_, c)| c.name().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn scope_made_by_extracted_fn_has_same_parts_as_boot_window() {
    let mut world = World::new();
    let placements = n_scope_placements(4);
    let titles = n_titles(4);
    let boot = crate::test_support::spawn_first_seat_windows(&mut world, &placements[..3], &titles);
    let seat = crate::test_support::ensure_first_seat(&mut world);

    let made = spawn_scope_windows(
        &mut world,
        seat,
        &placements[3],
        titles.title(3),
        ScopeOrigin::Named,
    );

    assert_eq!(made.origin, ScopeOrigin::Named);
    assert_eq!(boot.origin(2), Some(ScopeOrigin::Declared));
    assert_eq!(made.default_char_pos, Some(placements[3].char_pos));
    assert_eq!(
        component_names(&world, made.char_window),
        component_names(&world, boot.char_window(2).unwrap())
    );
    assert_eq!(
        component_names(&world, made.balloon_window),
        component_names(&world, boot.balloon_window(2).unwrap())
    );
    assert_eq!(world.get::<Window>(made.char_window).unwrap().title, "窓3");
    assert_eq!(
        world.get::<Window>(made.balloon_window).unwrap().title,
        "窓3"
    );
}

#[test]
fn add_scope_puts_one_scope_into_the_table() {
    let mut world = World::new();
    let placements = n_scope_placements(3);
    let titles = n_titles(3);
    let mut gw =
        crate::test_support::spawn_first_seat_windows(&mut world, &placements[..2], &titles);
    let seat = crate::test_support::ensure_first_seat(&mut world);

    let made = spawn_scope_windows(
        &mut world,
        seat,
        &placements[2],
        titles.title(2),
        ScopeOrigin::Named,
    );
    assert_eq!(gw.add_scope(2, made), None);

    assert_eq!(gw.scopes().collect::<Vec<_>>(), vec![0, 1, 2]);
    assert_eq!(gw.char_window(2), Some(made.char_window));
    assert_eq!(gw.origin(2), Some(ScopeOrigin::Named));
}
