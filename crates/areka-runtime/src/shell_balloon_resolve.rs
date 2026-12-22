//! シェル・バルーンの切替先の名前の解決と、インストールの控え。
//!
//! - 候補: シェルは今のゴーストに結び付いたシェルのエイリアスと `shell/` の下の全部（`menu,hidden` を含む）と、
//!   その後ろに最上位のシェル、バルーンは今のゴーストの中と根の目録（ゴーストの中が先）。
//!   今のものも候補に入る（自分自身への切替は作り直す）。
//! - 照合の順: `random`・`lastinstalled` を先に解き、次に `name` → フォルダ名（`same_folder_name`＝区別しない・`name` は区別する）。
//!   最上位のシェルは、ほかの候補がどちらにも合わないときだけ同じ順に照合する。
//!   メニューのフォルダの名指しはフォルダ名とだけ突き合わせる（特別な名前は解かない）。
//! - 控え: このプロセスで最後に入れたシェル・バルーン（プロセスの中だけ・ファイルへは書かない）。

use std::path::{Path, PathBuf};

use areka_ghost::catalog::{list_all_shells, list_shells};
use areka_ghost::catalog_roots::shells_for;
use areka_ghost::catalog_shells::{ShellTier, shell_tier};
use areka_ghost::{BasewareRoots, same_folder_name};
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

use super::skin_switch::{SkinKind, SkinSpec};

/// 切替先の候補 1 つ（目録の項目の写し）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinCandidate {
    /// シェル／バルーンのフォルダの絶対パス。
    pub dir: PathBuf,
    /// フォルダ名（目録の綴り）。
    pub folder: String,
    /// `descript.txt` の `name`（無ければ無し）。
    pub name: Option<String>,
    /// `menu,hidden` のシェルか（`random` の候補から外す・バルーンは常に偽）。
    pub hidden: bool,
    /// 最上位のシェルか（バルーンは常に偽）。
    pub shared: bool,
}

/// 切替先が決まらない理由（入口の `warn!(skin_switch_unknown)` の `reason` 欄）。
// 公開の `installed_for`・`resolve_skin_target` が名指すので開ける
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotFoundReason {
    /// 名前もフォルダ名も候補のどれにも一致しない。
    NoMatch,
    /// `random` だが候補が無く、今のものも目録に無い。
    RandomEmpty,
    /// `lastinstalled` だが、このプロセスで入れていない。
    LastInstalledNone,
    /// シェルの `lastinstalled` だが、最後に入れたシェルは今のゴーストのものではない。
    LastInstalledOtherGhost,
    /// `lastinstalled` だが、最後に入れたものが候補に無い。
    LastInstalledMissing,
    /// `lastinstalled` だが、最後に入れたものは同じフォルダ名の別の段のものに隠れている。
    LastInstalledHidden,
}

/// 最後に入れたもの。`shared` は最上位へ入れたシェルか（バルーンは常に偽）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledSkin {
    pub folder: String,
    pub shared: bool,
}

/// このプロセスで最後に入れたシェル（入れた先のゴーストのフォルダ名とシェルのフォルダ名）。
/// `ghost_folder` が `None` なら最上位へ入れたシェル。
///
/// プロセスの中だけ（`LastInstalledGhost` と同じ形）。入口は読むだけで、切替に使っても消さない。
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct LastInstalledShell {
    pub ghost_folder: Option<String>,
    pub folder: String,
}

/// このプロセスで最後に入れたバルーンのフォルダ名（目録の綴り・プロセスの中だけ）。
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct LastInstalledBalloon(pub String);

/// シェルのインストールの完了で控えを置き換える（最後の 1 件だけ残る）。
pub fn record_installed_shell(world: &mut World, ghost_folder: Option<String>, folder: String) {
    tracing::info!(
        event = "last_installed_shell_recorded",
        ghost = ?ghost_folder,
        folder = %folder,
        "最後に入れたシェルを控えた"
    );
    world.insert_resource(LastInstalledShell {
        ghost_folder,
        folder,
    });
}

/// バルーンのインストールの完了で控えを置き換える。
pub fn record_installed_balloon(world: &mut World, folder: String) {
    tracing::info!(
        event = "last_installed_balloon_recorded",
        folder = %folder,
        "最後に入れたバルーンを控えた"
    );
    world.insert_resource(LastInstalledBalloon(folder));
}

/// 今のゴースト（`ghost_dir`）の `shell/` の下の全シェル（隠しを含む・隠しには印）。
///
/// 隠しの印は「メニュー向けの列挙 `list_shells` に居ないこと」で付ける（目録の素性の型に欄を足さない）。
pub fn shell_candidates(ghost_dir: &Path) -> Vec<SkinCandidate> {
    let shown: Vec<String> = list_shells(ghost_dir)
        .into_iter()
        .map(|e| e.identity.folder)
        .collect();
    list_all_shells(ghost_dir)
        .into_iter()
        .map(|e| SkinCandidate {
            hidden: !shown.contains(&e.identity.folder),
            shared: false,
            dir: e.dir,
            folder: e.identity.folder,
            name: e.identity.name,
        })
        .collect()
}

/// 今のゴースト（`ghost_dir`）に結び付いたシェルのエイリアスと `shell/` の下の全シェルと、その後ろに
/// 最上位のシェル（隠しを含む・隠しと最上位には印）。
///
/// 前の段と同じ名前の後の段のシェルは隠れる。隠しの印は [`shell_candidates`] と同じく
/// 「メニュー向けの列挙に居ないこと」で付ける。
pub fn shell_candidates_in(roots: &BasewareRoots, ghost_dir: &Path) -> Vec<SkinCandidate> {
    let shown: Vec<String> = shells_for(roots, ghost_dir, false)
        .listed
        .into_iter()
        .map(|e| e.identity.folder)
        .collect();
    shells_for(roots, ghost_dir, true)
        .listed
        .into_iter()
        .map(|e| SkinCandidate {
            hidden: !shown.contains(&e.identity.folder),
            shared: shell_tier(roots, ghost_dir, &e.dir) == ShellTier::Shared,
            dir: e.dir,
            folder: e.identity.folder,
            name: e.identity.name,
        })
        .collect()
}

/// 今のゴースト（`ghost_dir`）の中の `balloon/` と根の `balloon/` の目録のバルーン（ゴーストの中が先・
/// 同じフォルダ名の根は隠れる）。
pub fn balloon_candidates(roots: &BasewareRoots, ghost_dir: &Path) -> Vec<SkinCandidate> {
    areka_ghost::catalog_roots::balloons_for(roots, ghost_dir)
        .listed
        .into_iter()
        .map(|e| SkinCandidate {
            dir: e.dir,
            folder: e.identity.folder,
            name: e.identity.name,
            hidden: false,
            shared: false,
        })
        .collect()
}

/// `lastinstalled` の控えを読む（読むだけ・消さない）。
///
/// シェルは控えのゴーストが今のゴースト（`ghost_dir` のフォルダ名・`same_folder_name`＝
/// インストールの記録と同じ比較）のときだけ返し、別のゴーストなら該当なし（ゴースト切替は
/// 起こさない）。最上位へ入れたシェルは、今のゴーストを見ずに返す。
pub fn installed_for(
    world: &World,
    kind: SkinKind,
    ghost_dir: &Path,
) -> Result<InstalledSkin, NotFoundReason> {
    match kind {
        SkinKind::Shell => {
            let memo = world
                .get_resource::<LastInstalledShell>()
                .ok_or(NotFoundReason::LastInstalledNone)?;
            let here = ghost_dir.file_name().and_then(|n| n.to_str());
            if let Some(memo_ghost) = memo.ghost_folder.as_deref()
                && !here.is_some_and(|here| same_folder_name(memo_ghost, here))
            {
                return Err(NotFoundReason::LastInstalledOtherGhost);
            }
            Ok(InstalledSkin {
                folder: memo.folder.clone(),
                shared: memo.ghost_folder.is_none(),
            })
        }
        SkinKind::Balloon => world
            .get_resource::<LastInstalledBalloon>()
            .map(|memo| InstalledSkin {
                folder: memo.0.clone(),
                shared: false,
            })
            .ok_or(NotFoundReason::LastInstalledNone),
    }
}

/// 純粋: 候補と指し方から切替先を決める。
///
/// `current`＝今のシェル／バルーンのフォルダ名、`installed`＝[`installed_for`] の答え（`lastinstalled`
/// のときだけ読む）、`pick`＝乱数（本番は `boot_resolve::pick_index`・候補が 1 つ以上のときだけ呼ぶ）。
/// `random`・`lastinstalled` は同名の候補より先に解く。`lastinstalled` の控えは候補のフォルダ名と
/// 最上位かの両方で突き合わせる。候補のフォルダ名はどれも `same_folder_name` で比べる（`name` は区別する）。fs・World は読まない。
pub fn resolve_skin_target(
    candidates: &[SkinCandidate],
    spec: &SkinSpec,
    current: Option<&str>,
    installed: Result<&InstalledSkin, NotFoundReason>,
    pick: impl FnOnce(usize) -> usize,
) -> Result<SkinCandidate, NotFoundReason> {
    let by_folder = |want: &str| {
        candidates
            .iter()
            .find(|c| same_folder_name(&c.folder, want))
    };
    let hit = match spec {
        SkinSpec::Folder(want) => by_folder(want),
        SkinSpec::Name(name) if name == "random" => {
            return pick_random(candidates, current, pick);
        }
        SkinSpec::Name(name) if name == "lastinstalled" => {
            let want = installed?;
            let hit = by_folder(&want.folder).ok_or(NotFoundReason::LastInstalledMissing)?;
            return if hit.shared == want.shared {
                Ok(hit.clone())
            } else {
                Err(NotFoundReason::LastInstalledHidden)
            };
        }
        SkinSpec::Name(want) => find_by_name_or_folder(candidates, want),
    };
    hit.cloned().ok_or(NotFoundReason::NoMatch)
}

/// 特別な名前（random・lastinstalled）を解かない「名前の一致 → フォルダ名の一致」。最上位でない候補の
/// どちらにも合わないときだけ、最上位の候補を同じ順に照合する。
///
/// `name` は大文字小文字を区別し、フォルダ名は `same_folder_name` で比べる。
pub fn find_by_name_or_folder<'a>(
    candidates: &'a [SkinCandidate],
    value: &str,
) -> Option<&'a SkinCandidate> {
    [false, true].into_iter().find_map(|shared| {
        let tier = || candidates.iter().filter(move |c| c.shared == shared);
        tier()
            .find(|c| c.name.as_deref() == Some(value))
            .or_else(|| tier().find(|c| same_folder_name(&c.folder, value)))
    })
}

/// `random`: 隠しと最上位と今のものを除いて 1 つ選ぶ。候補 0 なら今のもの。
fn pick_random(
    candidates: &[SkinCandidate],
    current: Option<&str>,
    pick: impl FnOnce(usize) -> usize,
) -> Result<SkinCandidate, NotFoundReason> {
    let is_current =
        |c: &SkinCandidate| current.is_some_and(|cur| same_folder_name(&c.folder, cur));
    let others: Vec<&SkinCandidate> = candidates
        .iter()
        .filter(|c| !c.hidden && !c.shared && !is_current(c))
        .collect();
    let chosen = if others.is_empty() {
        candidates
            .iter()
            .find(|c| is_current(c))
            .ok_or(NotFoundReason::RandomEmpty)?
    } else {
        others[pick(others.len())]
    };
    tracing::info!(
        event = "skin_switch_random_pick",
        to = %chosen.folder,
        candidates = others.len(),
        "random の切替先を選んだ"
    );
    Ok(chosen.clone())
}

#[cfg(test)]
#[path = "shell_balloon_resolve_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shared_shell_resolve_tests.rs"]
mod shared_shell_resolve_tests;
