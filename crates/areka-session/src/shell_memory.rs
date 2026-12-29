//! シェルの層の記憶の置き場を、起こす前と付け替える前に決める。

use std::path::{Path, PathBuf};

use areka_ghost::catalog_shells::{ShellTier, shell_tier};
use areka_ghost::shell_id::{shell_id, shell_memory_root};
use areka_ghost::{BasewareRoots, BootShell, same_root};
use bevy_ecs::world::World;

use areka_interface::boot_context::BootContext;

/// シェルの層の記憶の置き場。最上位のシェルなら、使い始めの記録 `shared_shell_in_use` を 1 件残す。
pub(crate) fn layer_root(world: &World, ghost_dir: &Path, shell_dir: &Path) -> PathBuf {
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

/// 起動の入口へ渡す、シェルの名前と記憶の置き場の組。ゴーストの中のシェル（フォルダ名）と既定のシェルは
/// 置き場を渡さない。
pub(crate) fn boot_shell<'a>(
    world: &World,
    ghost_root: &Path,
    shell: Option<&'a str>,
) -> BootShell<'a> {
    BootShell {
        name: shell,
        memory_root: shell
            .map(Path::new)
            .filter(|dir| dir.is_absolute())
            .map(|dir| layer_root(world, ghost_root, dir)),
    }
}

#[cfg(test)]
#[path = "shell_memory_tests.rs"]
mod tests;
