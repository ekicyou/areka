//! ゴーストのシェルを探す 3 段（エイリアス → ゴーストの中 → 根の最上位の `<根>/shell/`）と、最上位のシェルの目録。
//!
//! 前の段のフォルダ名は後の段の同じ名前を隠す。最上位は、どのゴーストからも使えるシェルの置き場で、
//! 走査する根を決める `holds_shared_shells` はここだけに持つ。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::catalog::{self, BasewareRoot, ShellEntry};
use crate::catalog_roots::{
    BasewareRoots, Hidden, ShellHidden, StoreKind, fold_key, merge, root_key, same_folder_name,
    same_root,
};

/// 最上位のシェル 1 つと、それを持つ根。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedShell {
    pub entry: ShellEntry,
    pub root: PathBuf,
}

/// 根の直下の `shell/` を最上位のシェルの置き場として扱うか。一時の置き場と、ゴーストのフォルダ
/// そのものが足された根（その `shell/` はゴーストのシェル）は除く。
pub fn holds_shared_shells(root: &BasewareRoot) -> bool {
    !root.is_temporary() && !catalog::is_ghost_dir(root.dir())
}

/// この根に読める最上位のシェルが 1 つでもあるか。
pub fn has_shared_shells(root: &BasewareRoot) -> bool {
    !scan_shared_shells(root).is_empty()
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

/// 根の並びをまたいだ最上位のシェルと `menu,hidden` か（根の順・根の中はフォルダ名の順）。
/// 上の根の同じフォルダ名に隠れたシェルは `hidden` に控える。
pub(crate) fn shared_shells(
    roots: &BasewareRoots,
    hidden: &mut Vec<Hidden>,
) -> Vec<(SharedShell, bool)> {
    merge(
        roots,
        StoreKind::Shell,
        Vec::new(),
        scan_shared_shells,
        |(s, _)| (&s.entry.identity.folder, &s.entry.dir),
        hidden,
    )
}

/// 上の根の同じフォルダ名に隠れた最上位のシェル（ゴーストとバルーンの目録は読まない）。
pub fn hidden_shared_shells(roots: &BasewareRoots) -> Vec<Hidden> {
    let mut hidden = Vec::new();
    shared_shells(roots, &mut hidden);
    hidden
}

fn scan_shared_shells(root: &BasewareRoot) -> Vec<(SharedShell, bool)> {
    if !holds_shared_shells(root) {
        return Vec::new();
    }
    catalog::subdirs(&root.shell_store())
        .into_iter()
        .filter_map(|(_, dir)| {
            let (entry, menu_hidden) = catalog::read_shell(&dir).ok()?;
            let root = root.dir().to_path_buf();
            Some((SharedShell { entry, root }, menu_hidden))
        })
        .collect()
}

/// あるゴーストのシェルの一覧と、前の段に隠れたシェル（根どうしの隠れは入れない）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostShells {
    pub listed: Vec<ShellEntry>,
    pub hidden: Vec<ShellHidden>,
}

/// エイリアスとゴーストの中のシェル（フォルダ名のバイト順）の後ろに、最上位のシェル（根の順・根の中は
/// フォルダ名のバイト順）を並べる。前の段の同じフォルダ名は後の段を隠す。ゴーストの中の `descript.txt` の
/// 無いフォルダと、`include_hidden` が偽のときに除く `menu,hidden` のシェルも、一覧に出さずに名前は取る。
pub fn shells_for(roots: &BasewareRoots, ghost_dir: &Path, include_hidden: bool) -> GhostShells {
    let ghost = catalog::folder_name(ghost_dir);
    let mut shells: Vec<(ShellEntry, bool)> = alias_shells(roots, &ghost).collect();
    let mut taken: HashMap<String, PathBuf> = shells
        .iter()
        .map(|(e, _)| (fold_key(&e.identity.folder), e.dir.clone()))
        .collect();
    let mut hidden = Vec::new();
    let mut hide = |entry: ShellEntry, by: &PathBuf| {
        hidden.push(ShellHidden {
            ghost: ghost.clone(),
            folder: entry.identity.folder,
            hidden: entry.dir,
            by: by.clone(),
        })
    };
    let inner = catalog::subdirs(&ghost_dir.join("shell"));
    for (folder, dir) in &inner {
        if let Ok(shell) = catalog::read_shell(dir) {
            match taken.get(&fold_key(folder)) {
                Some(by) => hide(shell.0, by),
                None => shells.push(shell),
            }
        }
    }
    for (folder, dir) in inner {
        taken.entry(fold_key(&folder)).or_insert(dir);
    }
    shells.sort_by(|(a, _), (b, _)| a.identity.folder.cmp(&b.identity.folder));
    for (shared, menu_hidden) in shared_shells(roots, &mut Vec::new()) {
        match taken.get(&fold_key(&shared.entry.identity.folder)) {
            Some(by) => hide(shared.entry, by),
            None => shells.push((shared.entry, menu_hidden)),
        }
    }
    let listed = shells
        .into_iter()
        .filter(|(_, menu_hidden)| include_hidden || !menu_hidden)
        .map(|(entry, _)| entry)
        .collect();
    GhostShells { listed, hidden }
}

/// ゴーストのフォルダ名に結び付いたシェルのエイリアスと `menu,hidden` か（表の順）。
fn alias_shells<'a>(
    roots: &'a BasewareRoots,
    ghost: &'a str,
) -> impl Iterator<Item = (ShellEntry, bool)> + 'a {
    roots
        .aliases()
        .shells
        .iter()
        .filter(move |a| same_folder_name(&a.ghost, ghost))
        .filter_map(|alias| {
            catalog::read_shell(&alias.dir)
                .inspect_err(|reason| {
                    tracing::debug!(
                        event = "alias_entry_unreadable",
                        path = %alias.dir.display(),
                        reason = *reason,
                        "エイリアスの先を読めないのでシェルの一覧から飛ばす"
                    );
                })
                .ok()
        })
}

/// ゴーストのシェルをフォルダ名（`same_folder_name`）で、`shells_for` と同じ段の順に 1 つ引く。
/// `menu,hidden` のシェルも引ける。同じ名前のある段で止まり、ゴーストの中のそのフォルダに
/// `descript.txt` が無ければ `None`。`folder` はパスとしてつながない。
pub fn find_shell(roots: &BasewareRoots, ghost_dir: &Path, folder: &str) -> Option<ShellEntry> {
    match find_own_shell(roots, ghost_dir, folder) {
        Some(own) => own.ok(),
        None => find_shared_shell(roots, folder).map(|s| s.entry),
    }
}

/// `find_shell` のうち、ゴーストのエイリアスとゴーストの中の段だけ。同じ名前のフォルダが無ければ `None`、
/// ゴーストの中に在ってシェルとして読めなければ `Some(Err)`。
pub(crate) fn find_own_shell(
    roots: &BasewareRoots,
    ghost_dir: &Path,
    folder: &str,
) -> Option<Result<ShellEntry, &'static str>> {
    let ghost = catalog::folder_name(ghost_dir);
    if let Some((entry, _)) =
        alias_shells(roots, &ghost).find(|(e, _)| same_folder_name(&e.identity.folder, folder))
    {
        return Some(Ok(entry));
    }
    catalog::subdirs(&ghost_dir.join("shell"))
        .into_iter()
        .find(|(name, _)| same_folder_name(name, folder))
        .map(|(_, dir)| catalog::shell_at(&dir, true))
}

/// シェルの見つかった段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellTier {
    Alias,
    Ghost,
    Shared,
}

/// シェルのフォルダの段。このゴーストのエイリアスでも、ゴーストの `shell/` の下でもないフォルダは `Shared`。
/// 綴りの比べ（`same_root` と同じ鍵・実体は見ない）。
pub fn shell_tier(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> ShellTier {
    let ghost = catalog::folder_name(ghost_dir);
    let is_alias = roots
        .aliases()
        .shells
        .iter()
        .any(|a| same_folder_name(&a.ghost, &ghost) && same_root(&a.dir, shell_dir));
    if is_alias {
        ShellTier::Alias
    } else if Path::new(&root_key(shell_dir)).starts_with(root_key(&ghost_dir.join("shell"))) {
        ShellTier::Ghost
    } else {
        ShellTier::Shared
    }
}

#[cfg(test)]
#[path = "catalog_shells_tests.rs"]
mod tests;
