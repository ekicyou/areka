//! 席の窓へ、交代モードの盤のとおりに隠す印を付け外しする。

use areka_interface::swap_board::{SwapBoard, lock};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::prelude::*;
use wintf::ecs::WindowHidden;
use wintf::ecs::world::TickWaker;

const SWAP_WINDOWS_TARGET: &str = "areka_session::ghost_swap::windows";

/// 席の窓のうち、印が今の状態（隠す・出す）と違う窓。
pub struct HiddenPlan {
    pub hidden: bool,
    pub stale: Vec<Entity>,
}

/// 盤を読み、付け外しの要る窓を並べる（盤が無ければ 1 枚も並べない）。
///
/// 門の無い席（SHIORI へ結べずに起きたゴースト）は交代の相手でないので隠さない。
pub fn plan(world: &World, seat: GhostSeatId) -> HiddenPlan {
    let (plan, kept_shown) = compute(world, seat);
    if kept_shown {
        tracing::debug!(
            target: SWAP_WINDOWS_TARGET,
            event = "ghost_swap_seat_kept_shown",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "no_gate",
            "[ghost_swap] 門の無い席は交代の相手でないので、窓を隠さない"
        );
    }
    plan
}

/// 付け外しの要る窓と、盤では隠す席なのに門が無いので出したままにするか。
fn compute(world: &World, seat: GhostSeatId) -> (HiddenPlan, bool) {
    let Some(swap) = world.get_resource::<SwapBoard>() else {
        let plan = HiddenPlan {
            hidden: false,
            stale: Vec::new(),
        };
        return (plan, false);
    };
    let (hidden, gated) = {
        let board = lock(&swap.0);
        (board.is_hidden(seat), board.key_at(seat).is_some())
    };
    let kept_shown = hidden && !gated;
    let hidden = hidden && gated;

    let stale = window_entities(world, seat)
        .filter(|&window| {
            world
                .get_entity(window)
                .is_ok_and(|w| w.contains::<WindowHidden>() != hidden)
        })
        .collect();
    (HiddenPlan { hidden, stale }, kept_shown)
}

/// 並べた窓へ [`WindowHidden`] を付けるか外す。1 枚でも変えたら次の刻みを起こす。
pub fn apply(world: &mut World, plan: &HiddenPlan) {
    for &window in &plan.stale {
        let mut window = world.entity_mut(window);
        if plan.hidden {
            window.insert(WindowHidden);
        } else {
            window.remove::<WindowHidden>();
        }
    }
    if !plan.stale.is_empty() {
        TickWaker::new().wake();
    }
}

/// 盤のとおりに印を付け外しする（何度呼んでも同じ・記録は残さない）。
pub fn sync_seat_windows(world: &mut World, seat: GhostSeatId) {
    let (plan, _) = compute(world, seat);
    apply(world, &plan);
}

/// 席の窓の全部（スコープごとのキャラクターとバルーン）。
pub fn window_entities(world: &World, seat: GhostSeatId) -> impl Iterator<Item = Entity> {
    seat_windows(world, seat)
        .into_iter()
        .flat_map(|windows| {
            windows
                .scopes()
                .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        })
        .flatten()
}

#[cfg(test)]
#[path = "seat_hidden_tests.rs"]
mod tests;
