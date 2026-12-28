//! 合成シェルが借りる相手のフォルダを、根の並びで探す口（`ShellLocator` の実装）。

use std::path::Path;
use std::sync::LazyLock;

use areka_emo_present::shell_locator::{
    LentTier, LocateMiss, LocatedShell, NoLocator, ShellHome, ShellLocator,
};
use areka_ghost::BasewareRoots;
use areka_ghost::catalog_lender::{
    LenderHome, LenderMissReason, LenderTier, find_lender, lender_home,
};
use areka_ghost::catalog_roots::root_key;
use areka_parsers::shell::LenderName;

type ResolveRoots = Box<dyn FnOnce() -> BasewareRoots + Send>;

/// 根の並びで相手を探す口。根は最初に尋ねられた時に 1 度だけ求める。
pub struct RootsShellLocator {
    roots: LazyLock<BasewareRoots, ResolveRoots>,
}

impl RootsShellLocator {
    /// `resolve` は根の並びを求める関数。
    pub fn new(resolve: impl FnOnce() -> BasewareRoots + Send + 'static) -> Self {
        Self {
            roots: LazyLock::new(Box::new(resolve)),
        }
    }
}

/// 起動の測りと表示・シェルの差し替えが使う口。根の並びが無ければ何も見つけない。
pub fn boot_locator(roots: Option<BasewareRoots>) -> Box<dyn ShellLocator> {
    match roots {
        Some(roots) => Box::new(RootsShellLocator::new(move || roots)),
        None => Box::new(NoLocator),
    }
}

impl ShellLocator for RootsShellLocator {
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome) {
        let home = lender_home(&self.roots, ghost_dir, shell_dir);
        (root_key(shell_dir), shell_home(home))
    }

    fn locate(&self, home: &ShellHome, name: &LenderName) -> Result<LocatedShell, LocateMiss> {
        let home = match home {
            ShellHome::Ghost(dir) => LenderHome::Ghost(dir.clone()),
            ShellHome::Shared => LenderHome::Shared,
            unknown => {
                tracing::error!(
                    event = "shell_home_unknown",
                    home = ?unknown,
                    "知らない入れ物なので最上位だけを探す"
                );
                LenderHome::Shared
            }
        };
        match find_lender(&self.roots, &home, name.ghost(), name.shell()) {
            Ok(found) => Ok(LocatedShell {
                key: root_key(&found.entry.dir),
                dir: found.entry.dir,
                tier: match found.tier {
                    LenderTier::Alias => LentTier::Alias,
                    LenderTier::Home => LentTier::Home,
                    LenderTier::Shared => LentTier::Shared,
                    LenderTier::OtherGhost => LentTier::OtherGhost,
                },
                home: shell_home(found.home),
            }),
            Err(miss) => Err(LocateMiss {
                searched: miss.searched,
                reason: match miss.reason {
                    LenderMissReason::NoGhost => "no_ghost",
                    LenderMissReason::NoShell => "no_shell",
                    LenderMissReason::NoDescript => "no_descript",
                },
            }),
        }
    }
}

fn shell_home(home: LenderHome) -> ShellHome {
    match home {
        LenderHome::Ghost(dir) => ShellHome::Ghost(dir),
        LenderHome::Shared => ShellHome::Shared,
        unknown => {
            tracing::error!(
                event = "shell_home_unknown",
                home = ?unknown,
                "知らない入れ物なので最上位に属するとみなす"
            );
            ShellHome::Shared
        }
    }
}

#[cfg(test)]
#[path = "shell_locator_tests.rs"]
mod tests;
