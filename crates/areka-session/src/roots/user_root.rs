//! プロセスに 1 つの形と、写す判断。
//!
//! 形は [`layout`] が 1 回だけ決めて覚える（`exe_location` と同じ型）。写す判断 [`plan_copy`] は
//! 並びの印（`RootMark::UserRoot`）・実行ファイルのフォルダ・種類・フォルダだけから決め、何も書かない。
//! 写すのは [`copy_for_write`] だけ（すべてのフックが通る 1 つの口）。入れ先を使う答えを断るのは
//! [`refuses_install_folder`] だけで、[`copy_or_refuse`] が写しの答えに掛ける。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use areka_ghost::catalog_shells::holds_shared_shells;
use areka_ghost::{BasewareRoot, BasewareRoots, RootMark, StoreKind, same_root};
use areka_sylphya::{PersistFailure, PersistFailureCause, PersistScope};
use areka_user_data::{CopyDone, Layout, UserRoot};

use super::ROOTS_ENV;
use crate::alert::{AlertScene, WriteMoment};
use crate::package::InstallSide;

/// プロセスに 1 つの形（初回に `establish` を 1 回だけ呼んで覚える）。読み取りだけの走りでは
/// 作らず写さない `establish_readonly`。
pub(crate) fn layout() -> &'static Layout {
    static LAYOUT: OnceLock<Layout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        let profile_env = std::env::var_os(areka_user_data::PROFILE_DIR_ENV);
        let establish = if crate::readonly::is_on() {
            areka_user_data::establish_readonly
        } else {
            areka_user_data::establish
        };
        establish(
            exe_dir().as_deref(),
            profile_env.as_deref(),
            crate::package::run(),
        )
    })
}

/// 並びに入れる書ける根（`AREKA_ROOT` が在るとき・今の形のときは `None`）。読み手は `resolve_roots` だけ。
pub(crate) fn listed_user_root() -> Option<&'static UserRoot> {
    listed_from(std::env::var_os(ROOTS_ENV).as_deref(), layout())
}

/// [`listed_user_root`] の値の判断: `AREKA_ROOT` が在れば（空でも）足さない。
pub(crate) fn listed_from<'a>(
    roots_env: Option<&OsStr>,
    layout: &'a Layout,
) -> Option<&'a UserRoot> {
    match roots_env {
        Some(_) => None,
        None => layout.user_root.as_ref(),
    }
}

/// 写す判断の答え。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyPlan {
    /// 写さない（印の付いた項目が無い・実行ファイルの隣の根の直下の物でない・書ける根が並びで下）。
    AsIs,
    /// 写す（`to` は `<書ける根>\<ghost|balloon|shell>\<フォルダ名>`・`user_dir` は書ける根の `dir()` のまま・作業の棚 `<書ける根>\.copy-work\` の親）。
    Copy {
        from: PathBuf,
        to: PathBuf,
        user_dir: PathBuf,
    },
}

fn store_of(root: &BasewareRoot, kind: StoreKind) -> PathBuf {
    match kind {
        StoreKind::Ghost => root.ghost_store(),
        StoreKind::Balloon => root.balloon_store(),
        StoreKind::Shell => root.shell_store(),
    }
}

/// 何も書かない判断。`Copy` になるのは、並びに印の付いた項目が在り、
/// `dir` の親が `<exe_dir>\<kind の置き場>` で、並びで書ける根が実行ファイルの隣の根より上に在るとき。
/// シェルでは、ゴーストのフォルダそのものの根（その `shell/` はゴーストのシェル）を写し先にも元にもしない。
pub fn plan_copy(
    roots: &BasewareRoots,
    exe_dir: Option<&Path>,
    kind: StoreKind,
    dir: &Path,
) -> CopyPlan {
    let (Some(exe_dir), Some(folder), Some(parent)) = (exe_dir, dir.file_name(), dir.parent())
    else {
        return CopyPlan::AsIs;
    };
    let items = roots.roots();
    let usable = |r: &BasewareRoot| kind != StoreKind::Shell || holds_shared_shells(r);
    let user_at = items
        .iter()
        .position(|r| matches!(r.mark(), RootMark::UserRoot { .. }) && usable(r));
    // 一時の置き場（`--ghost` の親）が実行ファイルのフォルダと同じ綴りでも、隣の根とは数えない。
    let exe_at = items
        .iter()
        .position(|r| !r.is_temporary() && same_root(r.dir(), exe_dir) && usable(r));
    match (user_at, exe_at) {
        (Some(u), Some(e)) if u < e && same_root(parent, &store_of(&items[e], kind)) => {
            CopyPlan::Copy {
                from: dir.to_path_buf(),
                to: store_of(&items[u], kind).join(folder),
                user_dir: items[u].dir().to_path_buf(),
            }
        }
        _ => CopyPlan::AsIs,
    }
}

pub(super) fn kind_name(kind: StoreKind) -> &'static str {
    match kind {
        StoreKind::Ghost => "ghost",
        StoreKind::Balloon => "balloon",
        StoreKind::Shell => "shell",
    }
}

/// 判断して写し、使うフォルダを返す（すべてのフックが通る 1 つの口）。
/// 行き先が在れば写さずにそれ・写せた／先を越されたら行き先・失敗なら `dir` のまま。
pub fn copy_for_write(
    roots: &BasewareRoots,
    exe_dir: Option<&Path>,
    kind: StoreKind,
    dir: &Path,
) -> PathBuf {
    let CopyPlan::Copy { from, to, user_dir } = plan_copy(roots, exe_dir, kind, dir) else {
        return dir.to_path_buf();
    };
    if to.exists() {
        return to;
    }
    let kind = kind_name(kind);
    match areka_user_data::copy_tree_atomic(&from, &to, &user_dir) {
        Ok(CopyDone::Copied(stats)) => {
            tracing::info!(
                event = "user_data_copied",
                kind,
                from = %from.display(),
                to = %to.display(),
                files = stats.files,
                bytes = stats.bytes,
                ms = stats.millis,
                "copied a bundled folder into the user root"
            );
            to
        }
        Ok(CopyDone::Raced) => {
            tracing::info!(
                event = "user_data_copy_raced",
                kind,
                from = %from.display(),
                to = %to.display(),
                "another process copied it first; using that copy"
            );
            to
        }
        Err(error) => {
            tracing::error!(
                event = "user_data_copy_failed",
                kind,
                from = %from.display(),
                to = %to.display(),
                error = %error,
                "could not copy into the user root"
            );
            from
        }
    }
}

/// 入れ先を使う答えを断った。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRefused {
    /// 断ったフォルダ（入れ先の中）。
    pub dir: PathBuf,
    /// 写し先（`<利用者ごとの置き場>\<ghost など>\<フォルダ名>`）。
    pub to: PathBuf,
}

impl CopyRefused {
    /// 起動を止める告知の場面（「置き場」は写し先・「理由」は `reason` と断ったフォルダ）。
    pub fn boot_scene(self, reason: &str) -> AlertScene {
        AlertScene::MemoryWrite {
            failure: PersistFailure {
                scope: PersistScope::Ghost,
                dir: Some(self.to),
                keys: vec![],
                cause: PersistFailureCause::Io(format!("{reason}: {}", self.dir.display())),
            },
            moment: WriteMoment::Boot,
        }
    }
}

/// 入れ先を守る走りで、並びに書ける根の印が在り、`dir` が入れ先と同じかその下なら真（error 1 件）。
/// 印が無い並び（`AREKA_ROOT` で利用者が根を指した）は断らない。
pub fn refuses_install_folder(side: &InstallSide, roots: &BasewareRoots, dir: &Path) -> bool {
    let InstallSide::Sealed { dir: install } = side else {
        return false;
    };
    if roots.user_root().is_none() || !areka_user_data::is_same_or_below(dir, install) {
        return false;
    }
    tracing::error!(
        event = "install_folder_refused",
        dir = %dir.display(),
        install = %install.display(),
        "refusing to use a folder inside the install folder"
    );
    true
}

/// [`copy_for_write`] の答えを [`refuses_install_folder`] に掛ける（守らない走りでは必ず `Ok`）。
/// 読み取りだけでも写すので、読み取りだけの起動では呼ばない。
pub fn copy_or_refuse(
    side: &InstallSide,
    roots: &BasewareRoots,
    exe_dir: Option<&Path>,
    kind: StoreKind,
    dir: &Path,
) -> Result<PathBuf, CopyRefused> {
    let used = copy_for_write(roots, exe_dir, kind, dir);
    refuse_unless_outside(side, roots, kind, &used)?;
    Ok(used)
}

/// 写さずに `dir` を [`refuses_install_folder`] に掛け、断るなら同じ名前の写し先を添える。
pub fn refuse_unless_outside(
    side: &InstallSide,
    roots: &BasewareRoots,
    kind: StoreKind,
    dir: &Path,
) -> Result<(), CopyRefused> {
    match roots.user_root() {
        Some(user) if refuses_install_folder(side, roots, dir) => Err(CopyRefused {
            to: store_of(user, kind).join(dir.file_name().unwrap_or_default()),
            dir: dir.to_path_buf(),
        }),
        _ => Ok(()),
    }
}

/// 実行ファイルのフォルダ（`exe_location` の親・環境変数を読まず物も作らない）。
pub fn exe_dir() -> Option<PathBuf> {
    crate::boot_config::exe_location()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

/// `readonly` なら写さず `dir` を返す（写すはずだったときだけ info 1 件）。そうでなければ `copy_for_write`。
pub fn copy_unless_readonly(
    readonly: bool,
    roots: &BasewareRoots,
    exe_dir: Option<&Path>,
    kind: StoreKind,
    dir: &Path,
) -> PathBuf {
    if !readonly {
        return copy_for_write(roots, exe_dir, kind, dir);
    }
    if let CopyPlan::Copy { from, to, .. } = plan_copy(roots, exe_dir, kind, dir) {
        tracing::info!(
            event = "user_data_copy_withheld",
            kind = kind_name(kind),
            from = %from.display(),
            to = %to.display(),
            "read-only run: not copying into the user root; using the original folder"
        );
    }
    dir.to_path_buf()
}

/// 本番の口: [`copy_unless_readonly`] に走りの旗と実行ファイルのフォルダを渡す。
pub(crate) fn writable_copy(roots: &BasewareRoots, kind: StoreKind, dir: &Path) -> PathBuf {
    copy_unless_readonly(
        crate::readonly::is_on(),
        roots,
        exe_dir().as_deref(),
        kind,
        dir,
    )
}

/// 起動の解決へ渡す本番の口（ゴースト用・本体の `install::startup` が渡す）。
pub fn writable_ghost(roots: &BasewareRoots, dir: &Path) -> Result<PathBuf, CopyRefused> {
    writable_ghost_with(
        crate::readonly::is_on(),
        &crate::package::install_side(),
        roots,
        exe_dir().as_deref(),
        dir,
    )
}

/// [`writable_ghost`] の中身（値で受ける）。`readonly` なら写さず断らない。
pub(crate) fn writable_ghost_with(
    readonly: bool,
    side: &InstallSide,
    roots: &BasewareRoots,
    exe_dir: Option<&Path>,
    dir: &Path,
) -> Result<PathBuf, CopyRefused> {
    if readonly {
        return Ok(copy_unless_readonly(
            true,
            roots,
            exe_dir,
            StoreKind::Ghost,
            dir,
        ));
    }
    copy_or_refuse(side, roots, exe_dir, StoreKind::Ghost, dir)
}

#[cfg(test)]
#[path = "user_root_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "user_root_guard_tests.rs"]
mod guard_tests;
