//! 席の窓・マウスの知らせ・バルーンを、交代モードの今の状態に合わせる。

use areka_input::MouseWiring;
use areka_interface::swap_board::{SwapBoard, lock};
use areka_placement::seat::{GhostSeatId, in_seat_map_mut, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::prelude::*;
use wintf::ecs::world::TickWaker;
use wintf::ecs::{WindowHandle, WindowHidden};

use super::seats;

/// 席の窓の全部を今の状態どおりに隠すか出す（何度呼んでも同じ・刻みの `UISetup` より前に呼ぶ）。
///
/// 隠す時は、先にマウスの知らせを閉じてバルーンを畳む。出した後にマウスの知らせを開く。
/// 門の無い席（SHIORI へ結べずに起きたゴースト）は交代の相手でないので隠さない。
pub(crate) fn sync_seat(world: &mut World, seat: GhostSeatId) {
    let Some(swap) = world.get_resource::<SwapBoard>() else {
        return;
    };
    let (hidden, gated) = {
        let board = lock(&swap.0);
        (board.is_hidden(seat), board.key_at(seat).is_some())
    };
    if hidden && !gated {
        tracing::debug!(
            event = "ghost_swap_seat_kept_shown",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "no_gate",
            "[ghost_swap] 門の無い席は交代の相手でないので、窓を隠さない"
        );
    }
    let hidden = hidden && gated;

    let stale: Vec<Entity> = window_entities(world, seat)
        .filter(|&window| {
            world
                .get_entity(window)
                .is_ok_and(|w| w.contains::<WindowHidden>() != hidden)
        })
        .collect();

    if hidden {
        set_muted(world, seat, true);
        // OS の窓になる前の窓には、畳むバルーンがまだ出ていない。
        if stale
            .iter()
            .any(|&window| world.entity(window).contains::<WindowHandle>())
        {
            areka_input::user_break::fold_balloons(world, seat);
        }
        for &window in &stale {
            world.entity_mut(window).insert(WindowHidden);
        }
    } else {
        for &window in &stale {
            world.entity_mut(window).remove::<WindowHidden>();
        }
        set_muted(world, seat, false);
    }
    if !stale.is_empty() {
        TickWaker::new().wake();
    }
}

/// 席の全部を [`sync_seat`] する（入り切りの直後に呼ぶ）。
pub(super) fn sync_all(world: &mut World) {
    for seat in seats(world) {
        sync_seat(world, seat);
    }
}

/// 席の窓の全部（スコープごとのキャラクターとバルーン）。
pub(super) fn window_entities(world: &World, seat: GhostSeatId) -> impl Iterator<Item = Entity> {
    seat_windows(world, seat)
        .into_iter()
        .flat_map(|windows| {
            windows
                .scopes()
                .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        })
        .flatten()
}

fn set_muted(world: &mut World, seat: GhostSeatId, muted: bool) {
    if let Some(mouse) = in_seat_map_mut::<MouseWiring>(world, seat) {
        mouse.set_muted(muted);
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
pub(super) mod tests;
