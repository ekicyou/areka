//! 合成シェルが借りる相手（ほかのシェル）のフォルダを探す。読むだけで、ゴーストは起こさない。

use std::path::{Path, PathBuf};

use crate::catalog::{self, ShellEntry};
use crate::catalog_roots::{BasewareRoots, find_ghost, same_folder_name, same_root};
use crate::catalog_shells::{
    ShellTier, find_own_shell, find_shared_shell, holds_shared_shells, shell_tier,
};

/// 借りる側のシェルが属する入れ物。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LenderHome {
    /// ゴーストのフォルダ。
    Ghost(PathBuf),
    /// 根の最上位の `shell/`。
    Shared,
}

/// 見つかった相手。`home` は相手自身の入れ物（相手の相手を探す基準）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundLender {
    pub entry: ShellEntry,
    pub tier: LenderTier,
    pub home: LenderHome,
}

/// 相手の見つかった段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LenderTier {
    Alias,
    Home,
    Shared,
    OtherGhost,
}

/// 見つからなかった相手。`searched` は探したフォルダ（探した順）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LenderMiss {
    pub searched: Vec<PathBuf>,
    pub reason: LenderMissReason,
}

/// 相手が見つからない理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LenderMissReason {
    /// 書かれた名前のゴーストが無い。
    NoGhost,
    /// 書かれた名前のシェルのフォルダが無い。
    NoShell,
    /// 書かれた名前のフォルダは在るが、`descript.txt` が無いか読めない。
    NoDescript,
}

/// `shell_dir` のシェルが属する入れ物。エイリアスのシェルは、登録先のゴースト（`ghost_dir`）に属する。
pub fn lender_home(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> LenderHome {
    match shell_tier(roots, ghost_dir, shell_dir) {
        ShellTier::Alias | ShellTier::Ghost => LenderHome::Ghost(ghost_dir.to_path_buf()),
        ShellTier::Shared => LenderHome::Shared,
    }
}

/// 相手をフォルダ名（`same_folder_name`）で 1 つ引く。`menu,hidden` のシェルも引ける。
/// `ghost` が在れば、そのゴーストのエイリアスと `shell/` の中だけを探す。
pub fn find_lender(
    roots: &BasewareRoots,
    home: &LenderHome,
    ghost: Option<&str>,
    shell: &str,
) -> Result<FoundLender, LenderMiss> {
    let ghost_dir = match (ghost, home) {
        (Some(name), _) => match find_ghost(roots, name) {
            Some(found) => Some(found.dir),
            None => {
                return Err(LenderMiss {
                    searched: roots.ghost_stores(),
                    reason: LenderMissReason::NoGhost,
                });
            }
        },
        (None, LenderHome::Ghost(dir)) => Some(dir.clone()),
        (None, LenderHome::Shared) => None,
    };

    let mut searched = Vec::new();
    let mut unreadable = false;
    if let Some(dir) = ghost_dir {
        match find_own_shell(roots, &dir, shell) {
            Some(Ok(entry)) => {
                let tier = match (shell_tier(roots, &dir, &entry.dir), home) {
                    (ShellTier::Alias, _) => LenderTier::Alias,
                    (_, LenderHome::Ghost(own)) if same_root(own, &dir) => LenderTier::Home,
                    _ => LenderTier::OtherGhost,
                };
                return Ok(FoundLender {
                    entry,
                    tier,
                    home: LenderHome::Ghost(dir),
                });
            }
            own => unreadable = own.is_some(),
        }
        searched.push(dir.join("shell"));
    }
    if ghost.is_none() && !unreadable {
        if let Some(shared) = find_shared_shell(roots, shell) {
            return Ok(FoundLender {
                entry: shared.entry,
                tier: LenderTier::Shared,
                home: LenderHome::Shared,
            });
        }
        let stores = roots
            .present()
            .filter(|root| holds_shared_shells(root))
            .map(|root| root.shell_store());
        searched.extend(stores);
        unreadable = searched
            .iter()
            .flat_map(|store| catalog::subdirs(store))
            .any(|(name, _)| same_folder_name(&name, shell));
    }
    let reason = if unreadable {
        LenderMissReason::NoDescript
    } else {
        LenderMissReason::NoShell
    };
    Err(LenderMiss { searched, reason })
}

#[cfg(test)]
#[path = "catalog_lender_tests.rs"]
mod tests;
