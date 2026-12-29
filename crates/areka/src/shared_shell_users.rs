//! 更新や上書きで変わった最上位のシェルを、使っている席ごとに記録する。

use std::path::Path;

use areka_ghost::catalog_shells::{ShellTier, holds_shared_shells, shell_tier};
use areka_ghost::{same_folder_name, same_root};
use areka_interface::boot_context::BootContext;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name};
use areka_session::ghost_session::GhostSeats;
use bevy_ecs::world::World;

/// 変わった最上位のシェル `shell_dir` と同じフォルダ名の最上位のシェルを使っている席ごとに、info
/// `shared_shell_changed` を 1 件残す（`except` の席は除く）。最上位のシェルでなければ何もしない。
pub(crate) fn log_shared_shell_users(
    world: &World,
    shell_dir: &Path,
    cause: &'static str,
    except: Option<GhostSeatId>,
) {
    let (Some(ctx), Some(seats), Some(index)) = (
        world.get_resource::<BootContext>(),
        world.get_non_send::<GhostSeats>(),
        world.get_resource::<GhostSeatIndex>(),
    ) else {
        return;
    };
    let (Some(store), Some(folder)) = (shell_dir.parent(), shell_dir.file_name()) else {
        return;
    };
    let is_top = ctx
        .roots
        .roots()
        .iter()
        .any(|root| same_root(&root.shell_store(), store) && holds_shared_shells(root));
    if !is_top {
        return;
    }
    let folder = folder.to_string_lossy();
    for (seat, session) in seats.in_boot_order(index) {
        // 書ける根へ写した直後は席が元のフォルダを指しているので、パスでなく名前と段で比べる。
        let uses = session.runtime().is_some_and(|runtime| {
            let used = &runtime.mount().shell.dir;
            used.file_name()
                .is_some_and(|name| same_folder_name(&name.to_string_lossy(), &folder))
                && shell_tier(&ctx.roots, session.ghost_dir(), used) == ShellTier::Shared
        });
        if uses && Some(seat) != except {
            tracing::info!(
                event = "shared_shell_changed",
                cause,
                dir = %shell_dir.display(),
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                "[shared_shell_users] このゴーストが使っている最上位のシェルが変わりました（次の起動・切り替え・読み直しから効きます）"
            );
        }
    }
}

#[cfg(test)]
#[path = "shared_shell_users_tests.rs"]
mod tests;
