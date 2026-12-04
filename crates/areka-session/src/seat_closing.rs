//! 席の止まりの判定（終了の指示の受け付け）。

use areka_input::MouseWiring;
use areka_kanade::CloseReason;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, in_seat_map_mut, seat_ghost_name};
use bevy_ecs::prelude::*;

use crate::app_exit::FirstExit;

/// 止まりかけの席へ送った指示が 1 体（`User`）か全体（`UserAll`）か。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseScope {
    One,
    All,
}

#[derive(Debug)]
struct AllClose {
    seat: GhostSeatId,
    scope: u32,
}

/// 止まりかけの席と、すべて終了・アプリの終わりの最中（UI スレッドの Resource）。
#[derive(Resource, Default, Debug)]
pub struct SeatClosing {
    closing: Vec<(GhostSeatId, CloseScope)>,
    all: Option<AllClose>,
    app_ending: bool,
}

impl SeatClosing {
    fn contains(&self, seat: GhostSeatId) -> bool {
        self.closing.iter().any(|&(s, _)| s == seat)
    }
}

/// メニューの「終了」・窓への Alt+F4 の受け付け。
pub fn request_close(world: &mut World, seat: GhostSeatId, scope: u32) {
    let Some(index) = world.get_resource::<GhostSeatIndex>() else {
        tracing::debug!(
            event = "close_judge_unavailable",
            seat = %seat,
            scope,
            "[seat_closing] 席の表が無い: 1 体の終了の指示をそのまま送る"
        );
        send(world, seat, CloseReason::User { scope });
        return;
    };
    let others_open = index
        .in_boot_order()
        .any(|other| other != seat && !is_closing(world, other));
    if let Some(why) = refusal(world, seat) {
        tracing::info!(
            event = "close_request_duplicate",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            scope,
            why,
            "[seat_closing] 重なった終了の指示を捨てる"
        );
        return;
    }
    let reason = if others_open {
        CloseReason::User { scope }
    } else {
        CloseReason::UserAll { scope }
    };
    if send(world, seat, reason) {
        accept(world, seat, reason, scope);
    }
}

/// メニューの「すべて終了」の受け付け。止まりかけでない席へ起きた順に同じスコープで送る。
pub fn request_close_all(world: &mut World, seat: GhostSeatId, scope: u32) {
    if let Some(why) = refusal_all(world) {
        let first = world
            .get_resource::<SeatClosing>()
            .and_then(|c| c.all.as_ref());
        tracing::info!(
            event = "close_all_duplicate",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            scope,
            why,
            first_seat = ?first.map(|a| a.seat),
            first_scope = ?first.map(|a| a.scope),
            "[seat_closing] 重なった「すべて終了」を捨てる"
        );
        return;
    }
    world.get_resource_or_init::<SeatClosing>().all = Some(AllClose { seat, scope });
    let open: Vec<GhostSeatId> = match world.get_resource::<GhostSeatIndex>() {
        Some(index) => index
            .in_boot_order()
            .filter(|&s| !is_closing(world, s))
            .collect(),
        None => vec![seat],
    };
    let reason = CloseReason::UserAll { scope };
    for target in open {
        if send(world, target, reason) {
            accept(world, target, reason, scope);
        }
    }
}

/// 席が止まりかけか。
pub fn is_closing(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<SeatClosing>()
        .is_some_and(|c| c.contains(seat))
}

/// アプリの終わりの最中を立てる（OS のセッションの終了を捌く前に呼ぶ）。
pub fn begin_app_ending(world: &mut World) {
    world.get_resource_or_init::<SeatClosing>().app_ending = true;
}

pub(crate) fn forget_closing_seat(world: &mut World, seat: GhostSeatId) {
    if let Some(mut closing) = world.get_resource_mut::<SeatClosing>() {
        closing.closing.retain(|&(s, _)| s != seat);
    }
}

fn app_ending(world: &World) -> bool {
    world.contains_resource::<FirstExit>()
        || world
            .get_resource::<SeatClosing>()
            .is_some_and(|c| c.app_ending)
}

fn refusal_all(world: &World) -> Option<&'static str> {
    if app_ending(world) {
        Some("app_ending")
    } else if world
        .get_resource::<SeatClosing>()
        .is_some_and(|c| c.all.is_some())
    {
        Some("close_all")
    } else {
        None
    }
}

fn refusal(world: &World, seat: GhostSeatId) -> Option<&'static str> {
    if is_closing(world, seat) {
        Some("closing")
    } else {
        refusal_all(world)
    }
}

fn send(world: &mut World, seat: GhostSeatId, reason: CloseReason) -> bool {
    let Some(wiring) = in_seat_map_mut::<MouseWiring>(world, seat) else {
        tracing::warn!(
            event = "close_no_mouse_wiring",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            reason = ?reason,
            "[seat_closing] MouseWiring が無い: 終了の指示を送らず止まりかけに数えない"
        );
        return false;
    };
    wiring.send_close_request(reason);
    true
}

fn accept(world: &mut World, seat: GhostSeatId, reason: CloseReason, scope: u32) {
    let how = if reason.is_all() {
        CloseScope::All
    } else {
        CloseScope::One
    };
    world
        .get_resource_or_init::<SeatClosing>()
        .closing
        .push((seat, how));
    tracing::info!(
        event = "close_request_accepted",
        seat = %seat,
        ghost = %seat_ghost_name(world, seat),
        scope,
        all = reason.is_all(),
        "[seat_closing] 終了の指示を送り止まりかけに数えた"
    );
}

#[cfg(test)]
#[path = "seat_closing_tests.rs"]
mod tests;
