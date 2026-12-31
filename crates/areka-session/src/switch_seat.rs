//! 切り替え・読み直し・呼び出しの受信端と最中の印を席の表に置く手続き（起動から席を据えるまでの預かりと、席の消し方）。

use std::sync::mpsc::Receiver;

use areka_placement::seat::{GhostSeatId, put_in_seat_map, seat_ghost_name, take_from_seat_map};
use areka_runtime::call_cue::CallRequestRaw;
use areka_runtime::change_cue::ChangeRequestRaw;
use areka_runtime::reload_args::ScriptReload;
use areka_runtime::reload_cue::{ReloadRx, wire_reload_rx};
use areka_runtime::skin_switch::{SkinRequestRaw, SkinSwitchInFlight, SkinSwitchStage};
use bevy_ecs::world::World;

use crate::ghost_call_progress::CallRx;
use crate::ghost_session::ghost_seats::UnseatingGhost;
use crate::ghost_switch::{ChangeRx, wire_change_rx};
use crate::shell_balloon_switch::{SwitchRx, wire_switch_rx};
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadStage};
use areka_interface::switch_in_flight::{SwitchInFlight, SwitchStage, WelcomeAttempt};

/// 起動は席を据えるより先に走るので、起動で作った受信端は席を据えるまでここで預かる。
struct PendingSwitchLines {
    change: Receiver<ChangeRequestRaw>,
    switch: Receiver<SkinRequestRaw>,
    reload: Receiver<ScriptReload>,
    call: Receiver<CallRequestRaw>,
}

/// 起動で作った受信端を預ける（前に預けた分は落ちる）。
pub(crate) fn hold_switch_lines(
    world: &mut World,
    change: Receiver<ChangeRequestRaw>,
    switch: Receiver<SkinRequestRaw>,
    reload: Receiver<ScriptReload>,
    call: Receiver<CallRequestRaw>,
) {
    world.insert_non_send(PendingSwitchLines {
        change,
        switch,
        reload,
        call,
    });
}

/// 預かった受信端をその席の表へ移す（席の前の受信端は置き換わって落ちる・ほかの席には触らない）。
pub(crate) fn bind_pending_switch_lines(world: &mut World, seat: GhostSeatId) {
    let Some(lines) = world.remove_non_send::<PendingSwitchLines>() else {
        return;
    };
    warn_dropped_requests(world, seat);
    wire_change_rx(world, seat, lines.change);
    wire_switch_rx(world, seat, lines.switch);
    wire_reload_rx(world, seat, lines.reload);
    put_in_seat_map(world, seat, CallRx(lines.call));
    crate::other_ghost_line::bind(world, seat);
}

/// 据え直す席の前の受信端に汲んでいない要求が残っていれば、捨てる数を記録する。
///
/// 古い要求は新しい受信端へ移せない（送出端は前の台本の受け口だけが持つ）。
fn warn_dropped_requests(world: &mut World, seat: GhostSeatId) {
    let change =
        take_from_seat_map::<ChangeRx>(world, seat).map_or(0, |rx| rx.0.try_iter().count());
    let skin = take_from_seat_map::<SwitchRx>(world, seat).map_or(0, |rx| rx.0.try_iter().count());
    let reload = take_from_seat_map::<ReloadRx>(world, seat).map_or(0, |rx| rx.try_iter().count());
    let call = take_from_seat_map::<CallRx>(world, seat).map_or(0, |rx| rx.0.try_iter().count());
    if change + skin + reload + call > 0 {
        tracing::warn!(
            event = "switch_requests_dropped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            change,
            skin,
            reload,
            call,
            "据え直す席の切り替え・読み直しの受信端に汲んでいない要求が残っていたので捨てました"
        );
    }
}

/// 席の受信端と最中の印を、捨てる仕掛かりを記録してから全部消す（席の消し方として登録する）。
pub(crate) fn forget_switch_seat(world: &mut World, seat: GhostSeatId) {
    let ghost = |world: &World, own: Option<&str>| {
        own.filter(|n| !n.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                world
                    .get_resource::<UnseatingGhost>()
                    .map_or_else(String::new, |g| g.0.clone())
            })
    };
    if let Some(work) = take_from_seat_map::<ReloadInFlight>(world, seat) {
        let stage = match work.stage {
            ReloadStage::AwaitingDestroy { .. } => "awaiting_destroy",
            ReloadStage::Switching { .. } => "switching",
            ReloadStage::Skins { .. } => "skins",
        };
        drop_work(seat, &ghost(world, Some(&work.ghost)), "reload", stage, 0);
    }
    if let Some(work) = take_from_seat_map::<SwitchInFlight>(world, seat) {
        let own = work.prev.name.as_deref();
        let name = ghost(world, own);
        let stage = match work.stage {
            SwitchStage::SendOff => "send_off",
            SwitchStage::Welcoming {
                attempt: WelcomeAttempt::Target,
            } => "welcoming_target",
            SwitchStage::Welcoming {
                attempt: WelcomeAttempt::Default,
            } => "welcoming_default",
            SwitchStage::CopyWait => "copy_wait",
        };
        drop_work(seat, &name, "switch", stage, 0);
    }
    if let Some(work) = take_from_seat_map::<SkinSwitchInFlight>(world, seat) {
        let stage = match work.stage {
            SkinSwitchStage::Waiting { .. } => "waiting",
            SkinSwitchStage::Committed { .. } => "committed",
        };
        drop_work(seat, &ghost(world, None), "skin", stage, 0);
    }
    let change =
        take_from_seat_map::<ChangeRx>(world, seat).map_or(0, |rx| rx.0.try_iter().count());
    let skin = take_from_seat_map::<SwitchRx>(world, seat).map_or(0, |rx| rx.0.try_iter().count());
    let reload = take_from_seat_map::<ReloadRx>(world, seat).map_or(0, |rx| rx.try_iter().count());
    let call = take_from_seat_map::<CallRx>(world, seat).map_or(0, |rx| rx.0.try_iter().count());
    for (kind, unread) in [
        ("change_request", change),
        ("skin_request", skin),
        ("reload_request", reload),
        ("call_request", call),
    ] {
        if unread > 0 {
            drop_work(seat, &ghost(world, None), kind, "unread", unread);
        }
    }
    crate::switch_copy::forget(world, seat);
}

fn drop_work(seat: GhostSeatId, ghost: &str, kind: &str, stage: &str, unread: usize) {
    tracing::info!(
        event = "seat_work_dropped",
        seat = %seat,
        ghost,
        kind,
        stage,
        unread,
        "降りる席の切り替え・読み直しの仕掛かりを捨てました"
    );
}

#[cfg(test)]
#[path = "switch_seat_tests.rs"]
mod tests;
