//! 窓の entity から席と席の入力の結線を引く口と、席を据えるまでの入力の結線の預かり。

use std::collections::HashSet;

use bevy_ecs::prelude::*;

use areka_placement::seat::{
    GhostSeatId, forget_in_seat_map, in_seat_map, put_in_seat_map, seat_scope,
};

use areka_runtime::balloon_hover::BalloonHover;

use super::MouseWiring;
use super::balloon::{BalloonWiring, ChoiceSelectionInbox};
use super::choice_drain::ChoiceForwarder;
use super::shell_box::ShellBoxHover;
use super::user_break::UserBreakWiring;

/// 窓の（席・スコープ・席の結線）。窓に席の印が無い・席に結線が無いときは記録して `None`。
pub fn seat_wiring<T: 'static>(world: &World, entity: Entity) -> Option<(GhostSeatId, usize, &T)> {
    let Some((seat, scope)) = seat_scope(world, entity) else {
        warn_unresolved::<T>(None, entity);
        return None;
    };
    let Some(wiring) = in_seat_map::<T>(world, seat) else {
        warn_unresolved::<T>(Some(seat), entity);
        return None;
    };
    Some((seat, scope, wiring))
}

fn warn_unresolved<T>(seat: Option<GhostSeatId>, entity: Entity) {
    tracing::warn!(
        event = "input_seat_unresolved",
        seat = ?seat,
        entity = ?entity,
        wiring = std::any::type_name::<T>(),
        "窓から席の入力の結線を引けない: 入力を捨てる"
    );
}

/// 窓ごとに 1 度だけ記録した窓（移動のたび・毎フレームに同じ警告を出さない）。
#[derive(Default)]
struct WarnedWindows(HashSet<Entity>);

/// 窓の席に `T` の結線が無いことを、窓ごとに 1 度だけ記録する。
pub(crate) fn warn_unresolved_once<T>(world: &mut World, entity: Entity) {
    if !world.contains_non_send::<WarnedWindows>() {
        world.insert_non_send(WarnedWindows::default());
    }
    if world.non_send_mut::<WarnedWindows>().0.insert(entity) {
        warn_unresolved::<T>(seat_scope(world, entity).map(|(seat, _)| seat), entity);
    }
}

/// 起動は席を据えるより先に走るので、起動で作った入力の結線は席を据えるまでここで預かる。
#[derive(Default)]
pub(crate) struct PendingSeatInput {
    pub(crate) mouse: Option<MouseWiring>,
    pub(crate) balloon: Option<(BalloonWiring, ChoiceSelectionInbox)>,
    pub(crate) forwarder: Option<ChoiceForwarder>,
    pub(crate) user_break: Option<UserBreakWiring>,
}

pub(crate) fn pending(world: &mut World) -> Mut<'_, PendingSeatInput> {
    if !world.contains_non_send::<PendingSeatInput>() {
        world.insert_non_send(PendingSeatInput::default());
    }
    world.non_send_mut::<PendingSeatInput>()
}

/// 預かった入力の結線をその席の表へ移す（ほかの席の結線には触らない）。
pub fn bind_pending_input(world: &mut World, seat: GhostSeatId) {
    let Some(pending) = world.remove_non_send::<PendingSeatInput>() else {
        return;
    };
    if let Some(mouse) = pending.mouse {
        put_in_seat_map(world, seat, mouse);
    }
    if let Some((balloon, inbox)) = pending.balloon {
        put_in_seat_map(world, seat, balloon);
        put_in_seat_map(world, seat, inbox);
        put_in_seat_map(world, seat, BalloonHover::default());
        put_in_seat_map(world, seat, ShellBoxHover::default());
    }
    if let Some(forwarder) = pending.forwarder {
        put_in_seat_map(world, seat, forwarder);
    }
    if let Some(user_break) = pending.user_break {
        put_in_seat_map(world, seat, user_break);
    }
}

/// 席の入力の結線を全部消す（席の消し方として登録する）。
pub fn forget_seat_input(world: &mut World, seat: GhostSeatId) {
    forget_in_seat_map::<MouseWiring>(world, seat);
    forget_in_seat_map::<BalloonWiring>(world, seat);
    forget_in_seat_map::<ChoiceSelectionInbox>(world, seat);
    forget_in_seat_map::<BalloonHover>(world, seat);
    forget_in_seat_map::<ShellBoxHover>(world, seat);
    forget_in_seat_map::<ChoiceForwarder>(world, seat);
    forget_in_seat_map::<UserBreakWiring>(world, seat);
}

#[cfg(test)]
#[path = "seat_route_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "seat_route_pair_tests.rs"]
mod pair_tests;
