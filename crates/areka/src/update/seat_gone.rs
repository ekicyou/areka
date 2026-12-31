//! 降りる席あての更新の仕掛かりを捨てて記録する席の消し方。

use areka_placement::seat::GhostSeatId;
use areka_session::ghost_session::ghost_seats::unseating_ghost_name;
use bevy_ecs::world::World;

use super::desk::{Stage, with_desk};

/// 席の表から消えた席あての預かりと読み直しの後送りを捨てて記録する。走っている依頼は止めずに
/// 宛先を記録し、その結果は窓口が後で捨てる（`update_tail_dropped`）。更新の仕掛かりはどれも席を
/// 持つので、席が 1 つも残らないときに捨てる席なしの分は無い。
pub(crate) fn forget_update_seat(world: &mut World, seat: GhostSeatId) {
    let ghost = unseating_ghost_name(world).to_owned();
    with_desk(world, |desk| {
        if desk.held.take_if(|(s, ..)| *s == seat).is_some() {
            drop_work(seat, &ghost, "update_request", "held");
        }
        if desk.order_seat != Some(seat) {
            return;
        }
        if let Some((_, tail)) = desk.after_switch.take() {
            tracing::info!(
                event = "seat_work_dropped",
                seat = %seat,
                ghost,
                kind = "update_tail",
                stage = "after_switch",
                unread = tail.len(),
                "[update] 降りる席あての読み直しの後送りの列を捨てました"
            );
        }
        let stage = match desk.stage {
            Stage::Idle => return,
            Stage::AwaitingExec => "awaiting_exec",
            Stage::Running => "running",
        };
        tracing::info!(
            event = "seat_work_dropped",
            seat = %seat,
            ghost,
            kind = "update_order",
            stage,
            unread = 1,
            "[update] 降りる席あての更新は背景で走り続け、その結果は届いた所で捨てます"
        );
    });
}

fn drop_work(seat: GhostSeatId, ghost: &str, kind: &str, stage: &str) {
    tracing::info!(
        event = "seat_work_dropped",
        seat = %seat,
        ghost,
        kind,
        stage,
        unread = 1,
        "[update] 降りる席あての更新の仕掛かりを捨てました"
    );
}

#[cfg(test)]
#[path = "seat_gone_tests.rs"]
mod tests;
