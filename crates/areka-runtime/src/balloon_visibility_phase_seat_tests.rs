//! ドラッグ中の判定が相の席の窓だけを数え、ほかの席の同じスコープの窓のドラッグで待ちを止めない檻。

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};
use bevy_ecs::world::World;
use wintf::ecs::WindowDragging;

use super::{observe_dragging, observe_shell_dragging};

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

#[test]
fn another_seats_dragged_windows_do_not_count_as_dragging() {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    world.spawn((
        BalloonWindowMarker { scope: 0 },
        GhostWindowMarker { seat: b },
        WindowDragging,
    ));
    world.spawn((
        CharWindowMarker { scope: 0 },
        GhostWindowMarker { seat: b },
        WindowDragging,
    ));

    assert_eq!(
        (
            observe_dragging(&mut world, Some(a)),
            observe_shell_dragging(&mut world, Some(a), &[0]),
            observe_dragging(&mut world, Some(b)),
            observe_shell_dragging(&mut world, Some(b), &[0]),
        ),
        (false, false, true, true),
        "(席 A のバルーン, 席 A のシェル, 席 B のバルーン, 席 B のシェル)"
    );
}
