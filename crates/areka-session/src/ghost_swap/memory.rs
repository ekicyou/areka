//! 交代モードの入り切りの記憶の読み書き（App の範囲の 1 つの鍵）。

use std::path::Path;

use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, save_scope};
use bevy_ecs::world::World;

use super::{GhostSwap, lock};
use crate::boot_resolve::{app_roots, read_last};
use crate::ghost_session::GhostSeats;
use crate::ghost_session::ghost_seats::app_scope_writer_seat;
use areka_interface::boot_context::BootContext;

/// 入の値（切は空文字）。
const ON: &str = "on";

/// 覚えていた交代モードの入り切りを、起動前に記憶から直に読む（知らない値は記録して切とみなす）。
pub fn read_remembered(app_profile_dir: &Path) -> bool {
    let value = read_last(
        PersistScope::App,
        &app_roots(app_profile_dir),
        PersistKey::GhostSwapMode,
    );
    match value.as_deref() {
        Some(ON) => true,
        None | Some("") => false,
        Some(value) => {
            tracing::warn!(
                event = "ghost_swap_memory_unknown",
                value,
                "[ghost_swap] 交代モードの記憶が知らない値なので、切として起動します"
            );
            false
        }
    }
}

/// 覚えていた入り切りを据える（1 体目を起こす前に呼ぶ）。
pub fn set_remembered(world: &mut World, on: bool) {
    if !on {
        return;
    }
    let Some(swap) = world.get_resource::<GhostSwap>() else {
        tracing::warn!(
            event = "ghost_swap_memory_unused",
            reason = "not_installed",
            "[ghost_swap] 交代モードの置き場が無いので、覚えていた入を使えません"
        );
        return;
    };
    lock(&swap.board).enter_remembered();
    tracing::info!(
        event = "ghost_swap_remembered",
        "[ghost_swap] 覚えていた交代モードで始める"
    );
}

/// 今の入り切りを覚える。
///
/// 書くのは App の範囲の書き手の席。その席に実行系が無い間だけ、置き場へ直に書く。
pub(super) fn remember(world: &mut World, on: bool) {
    let value = if on { ON } else { "" };
    let entries = vec![(PersistKey::GhostSwapMode, value.to_owned())];
    let runtime = app_scope_writer_seat(world)
        .and_then(|seat| world.get_non_send::<GhostSeats>()?.get(seat))
        .and_then(|session| session.runtime());
    if let Some(runtime) = runtime {
        runtime
            .sylphya_publisher()
            .persist_put(PersistScope::App, entries);
        return;
    }
    let Some(ctx) = world.get_resource::<BootContext>() else {
        tracing::debug!(
            event = "ghost_swap_memory_unwritten",
            on,
            reason = "no_boot_context",
            "[ghost_swap] 起動の文脈が無いので、交代モードの入り切りを覚えない"
        );
        return;
    };
    let roots = app_roots(&ctx.app_profile_dir);
    if let PersistOutcome::Degraded(failure) =
        save_scope(PersistScope::App, &roots, &fs_backend(), entries)
    {
        crate::write_failure::fatal(world, failure);
    }
}

#[cfg(test)]
#[path = "memory_tests.rs"]
mod tests;
