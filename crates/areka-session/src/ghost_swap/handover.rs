//! 切り替え・「呼ぶ」による表示の切り替えの予約と、席が居なくなった時の始末（表示を替えるのは進行役）。

use areka_ghost::BasewareRoots;
use areka_kanade::ChangeOrigin;
use areka_placement::seat::{GhostSeatId, in_seat_map, seat_ghost_name};
use bevy_ecs::world::World;
use wintf::ecs::world::TickWaker;

use super::{displayed_seat, gate};
use crate::ghost_call::{
    CallInFlight, CallPurpose, CallRequest, CallTarget, CallVerdict, start_call,
};
use crate::ghost_session::ghost_seats::unseating_ghost_name;
use crate::ghost_session::seat_running;
use crate::ghost_switch::{GhostSpec, SwitchVerdict};
use areka_interface::swap_board::board::{HandoverRefusal, Mode, SwitchCause};
use areka_interface::swap_board::{SwapBoard, is_hidden, lock};
use areka_interface::switch_in_flight::SwitchTarget;

/// 表示中の席 `from` の求めで、ほかの席 `to` で動いているゴーストへの表示の切り替えを予約する。
///
/// 待ち行列より先に、表示中のゴーストのトークの切れ目で替わる（相手が起動の途中なら、起動の台本が届くか
/// 起動を終えてから）。断った理由は記録するが、交代モードが入でない時（`ModeOff`）だけは記録せずに返す
/// （呼び手が普通のモードの断りへ進む）。
pub(crate) fn to_running(
    world: &World,
    from: GhostSeatId,
    to: GhostSeatId,
    cause: SwitchCause,
) -> Result<(), HandoverRefusal> {
    let swap = world
        .get_resource::<SwapBoard>()
        .ok_or(HandoverRefusal::ModeOff)?;
    let asked = {
        let mut board = lock(&swap.0);
        if board.mode() != Mode::On {
            return Err(HandoverRefusal::ModeOff);
        }
        if board.displayed_seat() != Some(from) {
            Err(HandoverRefusal::NotDisplayed)
        } else if let (Some(_), Some(key)) = (board.key_at(from), board.key_at(to)) {
            board.request_handover(key, cause).map(|old| {
                let replaced = old.map(|(key, cause)| (board.seat_of(key), cause));
                (replaced, board.is_booting(key))
            })
        } else {
            Err(HandoverRefusal::NoGate)
        }
    };
    let (replaced, booting) =
        asked.inspect_err(|&refusal| refused(world, from, Some(to), cause, refusal))?;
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
        booting,
        "[ghost_swap] 表示の切り替えを予約した（相手が起動の途中なら、起動の台本が届くか起動を終えるまで替えない）"
    );
    TickWaker::new().wake();
    Ok(())
}

/// 表示中の席 `from` の求めで、起きていないゴースト `target` を隠れたまま起こし、表示の切り替えを予約する。
///
/// 写しを待つ間と起こす間は、表示中のゴーストが出たままになる。起こせなければ表示を替えない。
pub(crate) fn to_sleeping(
    world: &mut World,
    from: GhostSeatId,
    target: SwitchTarget,
    origin: ChangeOrigin,
    roots: &BasewareRoots,
) -> SwitchVerdict {
    if in_seat_map::<CallInFlight>(world, from).is_some() {
        tracing::warn!(
            event = "ghost_switch_busy",
            seat = %from,
            ghost = seat_ghost_name(world, from),
            to = %target.folder,
            reason = "call_in_flight",
            "ほかのゴーストを起こす途中に切替要求が届いた——重ねずに無視する"
        );
        return SwitchVerdict::Busy;
    }
    let request = CallRequest {
        ghost: GhostSpec::Folder(target.folder.clone()),
        raise_event: false,
        origin,
    };
    let target = CallTarget {
        dir: target.dir,
        folder: target.folder,
        name: target.name,
        sakura_name: None,
    };
    let purpose = CallPurpose::GhostSwap;
    match start_call(world, from, target, request, purpose, roots) {
        CallVerdict::Accepted | CallVerdict::Booted(_) => SwitchVerdict::DisplaySwitched,
        _ => SwitchVerdict::BootFailed,
    }
}

/// 席 `from` の求めで表示を替えられない理由（交代モードが入で、`from` が表示中なら `None`）。
pub(crate) fn cannot_hand_over(world: &World, from: GhostSeatId) -> Option<&'static str> {
    let Some(swap) = world.get_resource::<SwapBoard>() else {
        return Some("mode_left");
    };
    let board = lock(&swap.0);
    match board.mode() {
        Mode::Off => Some("mode_left"),
        Mode::Suspended { .. } => Some("closing"),
        Mode::On => (board.displayed_seat() != Some(from)).then_some("not_displayed"),
    }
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
            .get_resource::<SwapBoard>()
            .is_some_and(|swap| lock(&swap.0).is_closing(running))
}

/// 隠れている席からの求めなら、記録して真を返す（起きていない相手を起こす前に呼ぶ）。
pub(crate) fn refuse_hidden(world: &World, from: GhostSeatId, cause: SwitchCause) -> bool {
    let hidden = is_hidden(world, from);
    if hidden {
        refused(world, from, None, cause, HandoverRefusal::NotDisplayed);
    }
    hidden
}

/// 断った理由の、記録に載せる語。
pub(crate) fn refusal_reason(refusal: HandoverRefusal) -> &'static str {
    match refusal {
        HandoverRefusal::ModeOff => "mode_off",
        HandoverRefusal::TargetStopped => "target_stopped",
        HandoverRefusal::AlreadyDisplayed => "already_displayed",
        HandoverRefusal::NotDisplayed => "not_displayed",
        HandoverRefusal::NoGate => "no_gate",
    }
}

fn refused(
    world: &World,
    from: GhostSeatId,
    to: Option<GhostSeatId>,
    cause: SwitchCause,
    refusal: HandoverRefusal,
) {
    let reason = refusal_reason(refusal);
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
    let Some(swap) = world.get_resource::<SwapBoard>() else {
        return;
    };
    let removed = lock(&swap.0).vacate(seat);
    gate::record_removed(&removed, Some(seat), unseating_ghost_name(world));
    TickWaker::new().wake();
}

#[cfg(test)]
#[path = "handover_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
#[path = "handover_boot_tests.rs"]
mod boot_tests;
