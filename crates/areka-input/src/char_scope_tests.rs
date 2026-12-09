//! キャラ窓の印から scope を引く `char_scope` が、上限までの採番で引き、越えたら `None` になる。

use super::*;
use areka_placement::scope_set::MAX_WINDOW_SCOPE;

fn scope_of_marker(scope: usize) -> Option<u32> {
    let mut world = World::new();
    let window = world.spawn(CharWindowMarker { scope }).id();
    char_scope(&world, window)
}

#[test]
fn scope_two_window_yields_two() {
    assert_eq!(scope_of_marker(2), Some(2));
}

#[test]
fn window_at_cap_yields_its_scope() {
    assert_eq!(
        scope_of_marker(MAX_WINDOW_SCOPE as usize),
        Some(MAX_WINDOW_SCOPE)
    );
}

#[test]
fn over_cap_window_yields_none_without_panic() {
    assert_eq!(scope_of_marker(MAX_WINDOW_SCOPE as usize + 1), None);
    assert_eq!(scope_of_marker(usize::MAX), None);
}

#[test]
fn window_without_marker_yields_none() {
    let mut world = World::new();
    let window = world.spawn_empty().id();
    assert_eq!(char_scope(&world, window), None);
}
