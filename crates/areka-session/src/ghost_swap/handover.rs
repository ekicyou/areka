//! 切り替え・「呼ぶ」による表示の切り替えの予約と、席が居なくなった時の始末（表示を替えるのは進行役）。

use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use bevy_ecs::world::World;
use wintf::ecs::world::TickWaker;

use super::board::{HandoverRefusal, Mode, SwitchCause};
use super::{GhostSwap, displayed_seat, gate, is_hidden, lock};
use crate::ghost_session::ghost_seats::unseating_ghost_name;
use crate::ghost_session::seat_running;

/// 表示中の席 `from` の求めで、ほかの席 `to` で動いているゴーストへの表示の切り替えを予約する。
///
/// 待ち行列より先に、表示中のゴーストのトークの切れ目で替わる。断った理由は記録するが、交代モードが
/// 入でない時（`ModeOff`）だけは記録せずに返す（呼び手が普通のモードの断りへ進む）。
pub(crate) fn to_running(
    world: &World,
    from: GhostSeatId,
    to: GhostSeatId,
    cause: SwitchCause,
) -> Result<(), HandoverRefusal> {
    let swap = world
        .get_resource::<GhostSwap>()
        .ok_or(HandoverRefusal::ModeOff)?;
    let asked = {
        let mut board = lock(&swap.board);
        if board.mode() != Mode::On {
            return Err(HandoverRefusal::ModeOff);
        }
        if board.displayed_seat() != Some(from) {
            Err(HandoverRefusal::NotDisplayed)
        } else if let (Some(_), Some(key)) = (board.key_at(from), board.key_at(to)) {
            board
                .request_handover(key, cause)
                .map(|old| old.map(|(key, cause)| (board.seat_of(key), cause)))
        } else {
            Err(HandoverRefusal::NoGate)
        }
    };
    let replaced = asked.inspect_err(|&refusal| refused(world, from, Some(to), cause, refusal))?;
    if let Some((seat, cause)) = replaced {
        let ghost = seat.map_or("", |seat| seat_ghost_name(world, seat));
        gate::record_handover_removed(cause, seat, ghost, "replaced");
    }
    tracing::info!(
        event = "ghost_swap_switch_reserved",
        seat = from.get(),
        ghost = seat_ghost_name(world, from),
        to_seat = to.get(),
        to_ghost = seat_ghost_name(world, to),
        cause = ?cause,
        "[ghost_swap] 表示の切り替えを予約した"
    );
    TickWaker::new().wake();
    Ok(())
}

/// 特別な名前の候補に残すか（`own_counts` は `caller` の席で動いているものを残すか）。
///
/// 交代モードの間は、ほかの席で動いている隠れたゴーストも残す。止まりかけの席のゴーストは外す。
pub fn name_candidate(world: &World, folder: &str, caller: GhostSeatId, own_counts: bool) -> bool {
    let Some(running) = seat_running(world, folder, own_counts.then_some(caller)) else {
        return true;
    };
    running != caller
        && displayed_seat(world).is_some()
        && !world
            .get_resource::<GhostSwap>()
            .is_some_and(|swap| lock(&swap.board).is_closing(running))
}

/// 隠れている席からの求めなら、記録して真を返す（起きていない相手を起こす前に呼ぶ）。
pub(crate) fn refuse_hidden(world: &World, from: GhostSeatId, cause: SwitchCause) -> bool {
    let hidden = is_hidden(world, from);
    if hidden {
        refused(world, from, None, cause, HandoverRefusal::NotDisplayed);
    }
    hidden
}

fn refused(
    world: &World,
    from: GhostSeatId,
    to: Option<GhostSeatId>,
    cause: SwitchCause,
    refusal: HandoverRefusal,
) {
    let reason = match refusal {
        HandoverRefusal::ModeOff => "mode_off",
        HandoverRefusal::TargetStopped => "target_stopped",
        HandoverRefusal::AlreadyDisplayed => "already_displayed",
        HandoverRefusal::NotDisplayed => "not_displayed",
        HandoverRefusal::NoGate => "no_gate",
    };
    tracing::info!(
        event = "ghost_swap_switch_refused",
        seat = from.get(),
        ghost = seat_ghost_name(world, from),
        to_seat = to.map(GhostSeatId::get),
        to_ghost = to.map_or("", |to| seat_ghost_name(world, to)),
        cause = ?cause,
        reason,
        "[ghost_swap] 表示の切り替えの求めを断った"
    );
}

/// 降りた席の鍵を退かせ、待っていた台本と予約を外して記録する（席の消し方として登録する）。
///
/// 実行系の後始末は背景で後から終わるので、門が落ちるのを待つと、降りた席を次の 1 体に選びうる。
pub(crate) fn forget_seat(world: &mut World, seat: GhostSeatId) {
    let Some(swap) = world.get_resource::<GhostSwap>() else {
        return;
    };
    let removed = lock(&swap.board).vacate(seat);
    gate::record_removed(&removed, Some(seat), unseating_ghost_name(world));
    TickWaker::new().wake();
}

#[cfg(test)]
#[path = "handover_tests.rs"]
mod tests;
