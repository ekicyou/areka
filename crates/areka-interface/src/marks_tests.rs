use bevy_ecs::prelude::World;

use super::{BusyMarks, is_busy};

#[test]
fn a_word_is_raised_and_lowered_on_its_own() {
    let mut marks = BusyMarks::default();
    marks.set("a", true);
    marks.set("a", true);
    marks.set("b", true);
    marks.set("a", false);
    assert!(!marks.is_raised("a"));
    assert!(marks.is_raised("b"));
}

#[test]
fn a_world_without_the_marks_is_not_busy() {
    let mut world = World::new();
    assert!(!is_busy(&world, "a"));
    let mut marks = BusyMarks::default();
    marks.set("a", true);
    world.insert_resource(marks);
    assert!(is_busy(&world, "a"));
}
