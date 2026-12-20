//! 閉鎖の受け付けの後・kanade が終了の要求を読む前の手伝いの死の拾い直し。

use areka_kanade::{KanadeStopCause, KanadeStopped};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use bevy_ecs::prelude::*;

use super::SeatClosing;
use crate::ghost_session::GhostSeats;

/// 故障の止まりを閉鎖として扱うか（4 つの条件がそろうときだけ真）。
pub(crate) fn treats_as_close(
    cause: &KanadeStopCause,
    closing: bool,
    gone_at_accept: bool,
    exited_now: bool,
) -> bool {
    matches!(cause, KanadeStopCause::Fault(_)) && closing && !gone_at_accept && exited_now
}

/// 止まりかけの席の故障の止まりを、条件がそろえば無言の閉鎖へ写し直す。
pub(crate) fn reclassify(
    world: &World,
    seat: GhostSeatId,
    stopped: KanadeStopped,
) -> KanadeStopped {
    let entry = world
        .get_resource::<SeatClosing>()
        .and_then(|c| c.closing.iter().find(|e| e.seat == seat))
        .map(|e| e.helper_gone_at_accept);
    let exited_now = helper_exited(world, seat);
    let (closing, gone_at_accept) = (entry.is_some(), entry.unwrap_or(false));
    if !treats_as_close(&stopped.cause, closing, gone_at_accept, exited_now) {
        return stopped;
    }
    if let KanadeStopCause::Fault(fault) = &stopped.cause {
        tracing::info!(
            event = "close_helper_exited",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            phase = "close_request_unread",
            kind = ?fault.kind,
            reason = %fault.reason,
            treated_as_close = true,
            "[seat_closing] 終了の要求を kanade が読む前に手伝いが終わった: 無言の閉鎖として扱う"
        );
    }
    silent_close(stopped)
}

fn silent_close(stopped: KanadeStopped) -> KanadeStopped {
    KanadeStopped {
        cause: KanadeStopCause::CloseSilent,
        handoff: stopped.handoff,
        closing_script: None,
    }
}

/// 席の SHIORI の手伝いの死が観測済みか（実行系の無い席は未観測）。
pub(crate) fn helper_exited(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(seat))
        .and_then(|session| session.runtime())
        .is_some_and(|runtime| runtime.shiori_probe().helper_exited())
}

#[cfg(test)]
#[path = "seat_closing_helper_exit_tests.rs"]
mod tests;
