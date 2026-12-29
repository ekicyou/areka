//! 席の窓・マウスの知らせ・バルーンを、交代モードの今の状態に合わせる。

use areka_input::MouseWiring;
use areka_interface::swap_board::SwapBoard;
use areka_placement::seat::{GhostSeatId, in_seat_map_mut};
use areka_runtime::seat_hidden;
use bevy_ecs::prelude::*;
use wintf::ecs::WindowHandle;

use super::seats;

/// 席の窓の全部を今の状態どおりに隠すか出す（何度呼んでも同じ・刻みの `UISetup` より前に呼ぶ）。
///
/// 隠す時は、先にマウスの知らせを閉じてバルーンを畳む。出した後にマウスの知らせを開く。
pub(crate) fn sync_seat(world: &mut World, seat: GhostSeatId) {
    if !world.contains_resource::<SwapBoard>() {
        return;
    }
    let plan = seat_hidden::plan(world, seat);
    if plan.hidden {
        set_muted(world, seat, true);
        // OS の窓になる前の窓には、畳むバルーンがまだ出ていない。
        if plan
            .stale
            .iter()
            .any(|&window| world.entity(window).contains::<WindowHandle>())
        {
            areka_input::user_break::fold_balloons(world, seat);
        }
        seat_hidden::apply(world, &plan);
    } else {
        seat_hidden::apply(world, &plan);
        set_muted(world, seat, false);
    }
}

/// 席の全部を [`sync_seat`] する（入り切りの直後に呼ぶ）。
pub(super) fn sync_all(world: &mut World) {
    for seat in seats(world) {
        sync_seat(world, seat);
    }
}

fn set_muted(world: &mut World, seat: GhostSeatId, muted: bool) {
    if let Some(mouse) = in_seat_map_mut::<MouseWiring>(world, seat) {
        mouse.set_muted(muted);
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
pub(super) mod tests;
