//! 根の最上位のシェル（`<根>/shell/`）の目録。
//!
//! ゴーストを問わず使えるシェルの置き場。走査する根を決める `holds_shared_shells` はここだけに持つ。

use std::path::PathBuf;

use crate::catalog::{self, BasewareRoot, ShellEntry};
use crate::catalog_roots::{BasewareRoots, same_folder_name};

/// 最上位のシェル 1 つと、それを持つ根。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedShell {
    pub entry: ShellEntry,
    pub root: PathBuf,
}

/// 根の直下の `shell/` を最上位のシェルの置き場として扱うか。一時の置き場と、ゴーストのフォルダ
/// そのものが足された根（その `shell/` はゴーストのシェル）は除く。
pub(crate) fn holds_shared_shells(root: &BasewareRoot) -> bool {
    !root.is_temporary() && !catalog::is_ghost_dir(root.dir())
}

/// 最上位のシェルをフォルダ名（`same_folder_name`）で 1 つ引く。根の並びの順で先の根が勝つ。
/// `menu,hidden` のシェルも引ける。
pub fn find_shared_shell(roots: &BasewareRoots, folder: &str) -> Option<SharedShell> {
    roots
        .present()
        .filter(|root| holds_shared_shells(root))
        .find_map(|root| {
            catalog::subdirs(&root.shell_store())
                .into_iter()
                .filter(|(name, _)| same_folder_name(name, folder))
                .find_map(|(_, dir)| catalog::shell_at(&dir, true).ok())
                .map(|entry| SharedShell {
                    entry,
                    root: root.dir().to_path_buf(),
                })
        })
}

#[cfg(test)]
#[path = "catalog_shells_tests.rs"]
mod tests;
