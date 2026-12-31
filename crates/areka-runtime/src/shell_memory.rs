//! シェルの層の記憶の置き場を、起こす前と付け替える前に決める。

use std::path::{Path, PathBuf};

use areka_ghost::catalog_shells::{ShellTier, shell_tier};
use areka_ghost::shell_id::{shell_id, shell_memory_root};
use areka_ghost::{BasewareRoots, same_root};
use areka_interface::boot_context::BootContext;
use bevy_ecs::world::World;

/// 記録の出所（移す前からの名前を保つ）。
const LOG_TARGET: &str = "areka_session::shell_memory";

/// シェルの層の記憶の置き場。最上位のシェルなら、使い始めの記録 `shared_shell_in_use` を 1 件残す。
pub fn layer_root(world: &World, ghost_dir: &Path, shell_dir: &Path) -> PathBuf {
    let no_roots = BasewareRoots::new(Vec::new());
    let roots = world
        .get_resource::<BootContext>()
        .map_or(&no_roots, |ctx| &ctx.roots);
    let memory = shell_memory_root(roots, ghost_dir, shell_dir);
    let tier = shell_tier(roots, ghost_dir, shell_dir);
    if tier == ShellTier::Shared {
        let id = shell_id(shell_dir);
        let root = roots.roots().iter().find(|root| {
            shell_dir
                .parent()
                .is_some_and(|store| same_root(&root.shell_store(), store))
        });
        tracing::info!(
            target: LOG_TARGET,
            event = "shared_shell_in_use",
            ghost_dir = %ghost_dir.display(),
            dir = %shell_dir.display(),
            root = %root.map_or(Path::new(""), |root| root.dir()).display(),
            tier = ?tier,
            id = %id.value,
            id_source = ?id.source,
            memory = %memory.display(),
            "[shell_memory] 最上位のシェルを使い始めます（記憶はゴーストの側に置きます・root が空なら今の根の並びに無いフォルダ）"
        );
    }
    memory
}
