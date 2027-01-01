//! 2 つ目の areka からの頼みを扱う、World の側の部品。

use std::path::Path;
use std::sync::Arc;

use areka_ghost::catalog_roots::list_ghosts;
use areka_interface::boot_context::BootContext;
use areka_interface::seat_ghost::seat_ghost;
use areka_interface::swap_board::board::SwitchCause;
use areka_interface::swap_board::is_hidden;
use areka_kanade::ChangeOrigin;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_user_data::fold_case;
use bevy_ecs::prelude::*;

use crate::boot_guard::inbox::Inbox;
use crate::boot_guard::name::settle;
use crate::boot_guard::wire::GhostPoint;
use crate::ghost_call::{CallRequest, CallVerdict, request_ghost_call};
use crate::ghost_session::ghost_seats::{front_seat, seat_running};
use crate::ghost_swap::{handover, operation};
use crate::ghost_switch::{GhostSpec, resolve_switch_target};
use crate::seat_closing::{is_closing, whole_app_ending};

/// World に置く、届いた頼みの箱（見張りを持つ areka だけ）。
#[derive(Resource, Clone)]
pub struct BootDoor(pub Arc<Inbox>);

/// アプリ全体の終わりが始まっているかを箱へ写す（箱が無ければ何もしない）。
pub fn sync_door(world: &World) {
    let Some(BootDoor(inbox)) = world.get_resource::<BootDoor>() else {
        return;
    };
    let ending = whole_app_ending(world);
    let seated = world
        .get_resource::<GhostSeatIndex>()
        .is_some_and(|index| index.in_boot_order().next().is_some());
    // 最後の席を外してから終了を指示するまでの間に、閉じた箱を開かない。
    if !ending && !seated {
        return;
    }
    for ask in inbox.set_closing(ending) {
        tracing::warn!(
            event = "boot_request_dropped",
            reason = "closing",
            ask = ?ask,
            progress = "not_taken",
            "[boot_handoff] areka が終わるので、受け取っていない頼みを捨てます"
        );
    }
}

/// 受け取ったゴーストの指定を扱った結果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhostServed {
    /// もう動いていて見えている（呼び手がこの席を手前に出す）。
    Running(GhostSeatId),
    /// 交代モードで隠れていたので、表示の切り替えを頼んだ。
    DisplaySwitched(GhostSeatId),
    /// 呼び出しを受け付けた。
    Called { folder: String },
    /// 見つからないか、呼べない。
    NotServed { reason: &'static str },
}

/// 先頭の席が、待てば呼べる操作（呼び出し・切り替え・見た目の切り替え・読み直し）の途中か（記録は残さない）。
pub fn call_blocked(world: &World) -> bool {
    front_seat(world).is_some_and(|seat| operation(world, seat).is_some())
}

/// 指定のゴーストが動いている席（動いていないか、見つからなければ `None`。何も頼まない）。
pub fn running_seat(world: &World, point: &GhostPoint) -> Option<GhostSeatId> {
    match find(world, point)? {
        Found::Running(seat) => Some(seat),
        Found::Stored(_) => None,
    }
}

/// 受け取ったゴーストの指定を、動いている席か、先頭のゴーストからの呼び出しへ結び付ける。
pub fn serve_ghost_point(world: &mut World, point: &GhostPoint) -> GhostServed {
    match find(world, point) {
        Some(Found::Running(seat)) => show(world, seat),
        Some(Found::Stored(folder)) => call(world, folder),
        None => GhostServed::NotServed {
            reason: "not_found",
        },
    }
}

/// 指定から見つけたゴースト。
enum Found {
    Running(GhostSeatId),
    /// 動いていない（置き場の並びのフォルダ名）。
    Stored(String),
}

fn find(world: &World, point: &GhostPoint) -> Option<Found> {
    if let GhostPoint::Path(path) = point
        && let Some(seat) = seat_at(world, path)
    {
        return Some(Found::Running(seat));
    }
    let folder = listed_folder(world, point)?;
    Some(match seat_running(world, &folder, None) {
        Some(seat) => Found::Running(seat),
        None => Found::Stored(folder),
    })
}

/// フォルダ `path` のゴーストが動いている席（置き場の外から起こしたゴーストも見つかる）。
fn seat_at(world: &World, path: &Path) -> Option<GhostSeatId> {
    let want = place_key(path);
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .find(|&seat| {
            seat_ghost(world, seat).is_some_and(|ghost| place_key(ghost.ghost_dir()) == want)
        })
}

/// 置き場の並びから探したゴーストのフォルダ名。
fn listed_folder(world: &World, point: &GhostPoint) -> Option<String> {
    let roots = &world.get_resource::<BootContext>()?.roots;
    let entries = list_ghosts(roots);
    let spec = match point {
        GhostPoint::Name(name) => GhostSpec::Name(name.clone()),
        GhostPoint::Path(path) => {
            let want = place_key(path);
            if let Some(entry) = entries.iter().find(|e| place_key(&e.dir) == want) {
                return Some(entry.identity.folder.clone());
            }
            // 利用者ごとの置き場へ写したゴーストは、並びに写しだけが載る。
            let settled = settle(path);
            let store = place_key(settled.parent()?);
            if !roots.ghost_stores().iter().any(|s| place_key(s) == store) {
                return None;
            }
            GhostSpec::Folder(settled.file_name()?.to_string_lossy().into_owned())
        }
    };
    resolve_switch_target(&entries, &spec).map(|hit| hit.folder)
}

/// 同じ場所を指す綴りなら同じになる値。
fn place_key(path: &Path) -> String {
    fold_case(settle(path).as_os_str())
}

/// 動いている席を見せる（交代モードで隠れていれば、表示の切り替えを頼む）。
fn show(world: &World, seat: GhostSeatId) -> GhostServed {
    if is_closing(world, seat) {
        return GhostServed::NotServed { reason: "closing" };
    }
    if !is_hidden(world, seat) {
        return GhostServed::Running(seat);
    }
    let Some(front) = front_seat(world) else {
        return NO_FRONT_SEAT;
    };
    match handover::to_running(world, front, seat, SwitchCause::GhostCall) {
        Ok(()) => GhostServed::DisplaySwitched(seat),
        Err(refusal) => GhostServed::NotServed {
            reason: handover::refusal_reason(refusal),
        },
    }
}

/// 先頭のゴーストから、メニューの「他のゴーストを呼ぶ」と同じに呼ぶ。
fn call(world: &mut World, folder: String) -> GhostServed {
    let Some(front) = front_seat(world) else {
        return NO_FRONT_SEAT;
    };
    let request = CallRequest {
        ghost: GhostSpec::Folder(folder.clone()),
        raise_event: true,
        origin: ChangeOrigin::Manual,
    };
    let reason = match request_ghost_call(world, front, request) {
        CallVerdict::Accepted | CallVerdict::Booted(_) => return GhostServed::Called { folder },
        CallVerdict::Failed { reason } | CallVerdict::CallerUnavailable { reason } => reason,
        CallVerdict::Busy => "busy",
        CallVerdict::NoContext => "no_context",
        CallVerdict::NotFound => "not_found",
        CallVerdict::RunningInOtherSeat { .. } | CallVerdict::DisplaySwitched => {
            "running_in_other_seat"
        }
        CallVerdict::NotDisplayed => "not_displayed",
    };
    GhostServed::NotServed { reason }
}

const NO_FRONT_SEAT: GhostServed = GhostServed::NotServed {
    reason: "no_front_seat",
};

#[cfg(test)]
#[path = "boot_handoff_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "boot_handoff_ghost_tests.rs"]
mod ghost_tests;
