//! 起動の入口へ渡す、シェルの名前と記憶の置き場の組を作る。

use std::path::Path;

use areka_ghost::BootShell;
use areka_runtime::shell_memory::layer_root;
use bevy_ecs::world::World;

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
