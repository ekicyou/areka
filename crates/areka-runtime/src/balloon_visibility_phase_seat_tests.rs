//! ドラッグ中の判定が相の席の窓だけを数え、ほかの席の同じスコープの窓のドラッグで待ちを止めない檻。

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames, put_in_seat_map};
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};
use bevy_ecs::world::World;
use wintf::ecs::WindowDragging;

use super::{
    BalloonVisibilityState, observe_dragging, observe_hover_wiring, observe_shell_dragging,
};
use crate::balloon_hover::BalloonHover;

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
            observe_dragging(&mut world, a),
            observe_shell_dragging(&mut world, a, &[0]),
            observe_dragging(&mut world, b),
            observe_shell_dragging(&mut world, b, &[0]),
        ),
        (false, false, true, true),
        "(席 A のバルーン, 席 A のシェル, 席 B のバルーン, 席 B のシェル)"
    );
}

#[test]
fn another_seats_balloon_hover_does_not_count_as_hovered() {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "A"), seat(&mut world, "B"));
    let mut hovered = BalloonHover::default();
    hovered.set_balloon_hover(0);
    put_in_seat_map(&mut world, a, hovered);
    put_in_seat_map(&mut world, b, BalloonHover::default());

    let read = |seat| {
        observe_hover_wiring(&world, seat, &mut BalloonVisibilityState::default())
            .map(|h| h.is_balloon_hovered(0))
    };
    assert_eq!((read(a), read(b)), (Some(true), Some(false)));
}
