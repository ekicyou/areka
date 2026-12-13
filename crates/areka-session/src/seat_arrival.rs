//! 起き終わりの控え（呼ばれた席・切り替わった席・表示を替えるために起こした席）と、呼び出しの起動の途中かの問い。

use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, in_seat_map, put_in_seat_map, seat_ghost_name,
    take_from_seat_map,
};
use bevy_ecs::world::World;

use crate::ghost_session::GhostSeats;
use crate::other_ghost_notice::{arrived_refs, changed_refs, send_get, send_to_recipients};
use crate::seat_closing::{StopHow, is_closing};
use areka_ghost::same_folder_name;

/// 起き終わりに周りへ知らせる控え（起きた席の表に 1 席 1 つ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArrivalPending {
    /// 呼び出しで起きた席。
    Called {
        caller: GhostSeatId,
        caller_folder: String,
    },
    /// 切り替わった席（既定への戻しを含む）。
    Changed {
        prev: GhostFace,
        script: Option<String>,
    },
    /// 交代モードの間の切り替えで起こした席（頼んだゴーストも周りの 1 体として知らせる）。
    Booted,
}

/// ゴーストの顔（周りへの知らせの Reference の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GhostFace {
    pub sakura_name: String,
    pub name: String,
    /// シェルのフォルダ名。
    pub shell_folder: String,
}

/// 席が呼ばれて起動の台詞を終えていないか。
pub(crate) fn is_call_booting(world: &World, seat: GhostSeatId) -> bool {
    matches!(
        in_seat_map::<ArrivalPending>(world, seat),
        Some(ArrivalPending::Called { .. })
    )
}

/// 起動の台詞を終えた席の控えを使い切り、呼んだ側と周りへ知らせる（控えの無い席では何もしない）。
pub(crate) fn on_boot_talk_ended(world: &mut World, seat: GhostSeatId, script: Option<String>) {
    let Some(pending) = take_from_seat_map::<ArrivalPending>(world, seat) else {
        return;
    };
    let face = seat_face(world, seat);
    match pending {
        ArrivalPending::Called {
            caller,
            caller_folder,
        } => {
            let refs = arrived_refs(&face, script.as_deref());
            match caller_skip_reason(world, caller, &caller_folder) {
                None => {
                    send_get(world, caller, "OnGhostCallComplete", refs.clone());
                }
                Some(reason) => tracing::info!(
                    event = "ghost_call_complete_skipped",
                    reason,
                    caller = %caller,
                    caller_folder = %caller_folder,
                    seat = %seat,
                    ghost = %face.name,
                    "[seat_arrival] 呼んだゴーストが居ない・変わった・止まりかけなので OnGhostCallComplete を送らない（周りへは送る）"
                ),
            }
            send_to_recipients(world, &[caller, seat], "OnOtherGhostBooted", refs);
        }
        ArrivalPending::Changed {
            prev,
            script: prev_script,
        } => {
            let refs = changed_refs(&prev, prev_script.as_deref(), &face, script.as_deref());
            send_to_recipients(world, &[seat], "OnOtherGhostChanged", refs);
        }
        ArrivalPending::Booted => {
            let refs = arrived_refs(&face, script.as_deref());
            send_to_recipients(world, &[seat], "OnOtherGhostBooted", refs);
        }
    }
}

fn caller_skip_reason(world: &World, caller: GhostSeatId, folder: &str) -> Option<&'static str> {
    let session = world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(caller));
    let Some(session) = session else {
        return Some("caller_gone");
    };
    let same = session
        .ghost_dir()
        .file_name()
        .is_some_and(|name| same_folder_name(&name.to_string_lossy(), folder));
    if !same {
        Some("caller_changed")
    } else if is_closing(world, caller) {
        Some("caller_closing")
    } else {
        None
    }
}

pub(crate) fn seat_face(world: &World, seat: GhostSeatId) -> GhostFace {
    let names = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
        .and_then(|entity| world.get::<GhostSeatNames>(entity));
    let shell_folder = world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(seat))
        .and_then(|session| session.current_shell_folder());
    GhostFace {
        sakura_name: names.map(|n| n.sakura_name.clone()).unwrap_or_default(),
        name: names.map(|n| n.name.clone()).unwrap_or_default(),
        shell_folder: shell_folder.unwrap_or_default(),
    }
}

/// 席でゴーストを起こし直したときの控えの置き換え（呼ばれた席のほかの古い控えは捨て、`next` を置く）。
///
/// 起動の台詞の途中で切替の相へ入った起動には kanade が `BootTalkEnded` を送らないので、その控えを次の起動の
/// `BootTalkEnded` に使わせない。呼ばれた席の控えは残す（呼ばれた席への切替は入口で断る）。
pub(crate) fn on_seat_booted(world: &mut World, seat: GhostSeatId, next: Option<ArrivalPending>) {
    if is_call_booting(world, seat) {
        return;
    }
    if let Some(stale) = take_from_seat_map::<ArrivalPending>(world, seat) {
        tracing::debug!(
            event = "arrival_dropped",
            seat = %seat,
            stale = ?stale,
            "[seat_arrival] 前の起動の台詞を終える前に起こし直した——古い控えは周りへ知らせずに捨てる"
        );
    }
    if let Some(next) = next {
        put_in_seat_map(world, seat, next);
    }
}

/// 呼ばれて起動の台詞を終えていない席が止まったら、控えを使い切り呼べなかったと記録する（そういう席だったか）。
pub(crate) fn take_stopped_call(world: &mut World, seat: GhostSeatId, how: StopHow) -> bool {
    if !is_call_booting(world, seat) {
        return false;
    }
    let Some(ArrivalPending::Called { caller, .. }) =
        take_from_seat_map::<ArrivalPending>(world, seat)
    else {
        return false;
    };
    tracing::warn!(
        event = "ghost_call_failed",
        reason = "stopped_before_boot_talk_end",
        how = ?how,
        caller = %caller,
        seat = %seat,
        ghost = %seat_ghost_name(world, seat),
        "[seat_arrival] 呼ばれたゴーストが起動の台詞を終える前に止まった——既定へ戻さず降ろす・呼べなかった"
    );
    true
}

/// 席を忘れるときに起き終わりの控えを捨てる（呼ばれた席の控えが残っていれば呼べなかった）。
pub(crate) fn forget_arrival(world: &mut World, seat: GhostSeatId) {
    match take_from_seat_map::<ArrivalPending>(world, seat) {
        Some(ArrivalPending::Called { caller, .. }) => tracing::warn!(
            event = "ghost_call_failed",
            reason = "stopped_before_boot_talk_end",
            caller = %caller,
            seat = %seat,
            ghost = %crate::ghost_session::ghost_seats::unseating_ghost_name(world),
            "[seat_arrival] 呼ばれたゴーストが起動の台詞を終える前に止まった——呼べなかった"
        ),
        Some(ArrivalPending::Changed { .. } | ArrivalPending::Booted) => tracing::debug!(
            event = "arrival_dropped",
            seat = %seat,
            ghost = %crate::ghost_session::ghost_seats::unseating_ghost_name(world),
            "[seat_arrival] 席が起動の台詞を終える前に忘れられた——周りへは知らせない"
        ),
        None => {}
    }
}

#[cfg(test)]
#[path = "seat_arrival_tests.rs"]
mod tests;
