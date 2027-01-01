//! `--option callghost` の起動の後の呼び出し（最初の刻みで 1 回だけ）。

use areka_kanade::ChangeOrigin;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_session::ghost_call::{CallRequest, request_ghost_call};
use areka_session::ghost_session::ghost_seats::{orderless_target_seat, seat_running};
use areka_session::ghost_switch::GhostSpec;
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

/// 起動の後に呼ぶゴーストのフォルダ名（起動の前の道が `callghost` で決めたときだけ置かれる）。
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct StartupCallGhost(pub String);

/// 資源を取って、起動の席から呼ぶ（[`call_installed`]）。資源が無ければ何もしない。
pub(crate) fn run(world: &mut World) {
    let Some(StartupCallGhost(folder)) = world.remove_resource::<StartupCallGhost>() else {
        return;
    };
    let Some(caller) = orderless_target_seat(world) else {
        tracing::warn!(
            event = "startup_callghost_no_caller",
            folder = %folder,
            "[install] 起動の席が無いので callghost のゴーストを呼びません"
        );
        return;
    };
    call_installed(world, caller, folder);
}

/// 入れたゴースト（フォルダ名）を `caller` の席から `OnGhostCalling` なしで呼ぶ（もう動いていれば呼ばない）。
pub(crate) fn call_installed(world: &mut World, caller: GhostSeatId, folder: String) {
    if let Some(seat) = seat_running(world, &folder, None) {
        tracing::info!(
            event = "startup_callghost_already_running",
            folder = %folder,
            seat = %seat,
            "[install] callghost のゴーストはもう動いているので呼びません"
        );
        return;
    }
    let verdict = request_ghost_call(
        world,
        caller,
        CallRequest {
            ghost: GhostSpec::Folder(folder.clone()),
            raise_event: false,
            origin: ChangeOrigin::Automatic,
        },
    );
    tracing::info!(
        event = "startup_callghost_requested",
        caller = %caller,
        ghost = seat_ghost_name(world, caller),
        folder = %folder,
        verdict = ?verdict,
        "[install] 起動の席から callghost のゴーストの呼び出しを求めました（受け付けたかは verdict）"
    );
}

#[cfg(test)]
#[path = "startup_call_tests.rs"]
mod tests;
