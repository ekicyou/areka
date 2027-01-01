//! 書ける根（利用者ごとの置き場）を使う形の判断と記憶の置き場の決め方。
//!
//! areka と中継（`areka-mcp-bridge`）が共有する葉のクレート。判断（[`decide`]）と
//! 記憶の置き場（[`app_profile_dir`]）は値だけで決まる純粋な関数で、本物の入力を読む口
//! （`probe`）とプロセスのはじめに 1 回だけ走る準備（`establish`）、フォルダの木を半端なく
//! 写す手続き（`copy` モジュール）は、この判断の上に載る。
//! ゴースト・シェル・バルーンの記憶の根も、同じ関数 [`profile_areka_root`] で組む。

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
mod copy;
mod establish;
mod package;
mod within;

pub use copy::{CopyDone, CopyError, CopyStats, copy_tree_atomic};
pub use establish::{
    establish, establish_readonly, establish_readonly_from, locate_app_profile, open_dir_for_add,
    probe, readonly_app_profile_dir,
};
pub use package::{
    IdentityAnswer, PackageIdentity, PackageRun, ZipWhy, detect_package_run, package_data_dir,
    read_identity,
};
pub use within::{fold_case, is_same_or_below, resolved};

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// 書ける根の場所を指す環境変数。在れば winget の控え・書けるかに関わらず書ける根を使う。
pub const USER_ROOT_ENV: &str = "AREKA_USER_ROOT";
/// areka の記憶の置き場を指す環境変数（今のまま）。
pub const PROFILE_DIR_ENV: &str = "AREKA_PROFILE_DIR";
/// winget の控えのファイルの名前の頭（`<名乗り>_<出どころ>.db`）。
pub const WINGET_MARKER_PREFIX: &str = "Areka.Areka.Portable_";
/// 既定の書ける根の、`LOCALAPPDATA` の下のフォルダ名。
pub const USER_ROOT_DIR_NAME: &str = "areka";
/// 写しの作業フォルダの棚（書ける根の直下）。
pub const COPY_WORK: &str = ".copy-work";

/// 実行ファイルのフォルダに書けるか（何も作らずに確かめた結果）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writability {
    Writable,
    /// 権限が無い（`PermissionDenied`）。
    Denied,
    /// 確かめられなかった（理由の文）。今の形のまま（書ける扱い）にして warn を残す。
    Unknown(String),
}

/// 判断の入力（すべて値）。`probe` が本物を詰め、テストは直接組む。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signals {
    pub user_root_env: Option<OsString>,
    pub local_app_data: Option<OsString>,
    /// 実行ファイルのフォルダの直下に在った winget の控えのファイルの名前（`None`＝無い）。
    pub winget_marker: Option<String>,
    pub writability: Writability,
    pub package: PackageRun,
}

/// 書ける根がどこから決まったか。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserRootOrigin {
    /// `LOCALAPPDATA\areka`。
    Default,
    /// [`USER_ROOT_ENV`] の値。
    EnvVar,
    /// MSIX 版の起動の、パッケージ専用のフォルダ（[`package_data_dir`]）。
    Package,
}

/// 書ける根。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserRoot {
    /// 絶対パス。
    pub dir: PathBuf,
    pub origin: UserRootOrigin,
}

/// 書ける根を使う形にした理由。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    WingetInstall {
        marker: String,
    },
    Unwritable,
    EnvVar,
    /// MSIX 版の起動。
    Package {
        family_name: String,
    },
    /// どれでもない（zip を展開して書ける形）。
    Neither,
}

/// 書ける根を決められない理由（作れないは `create` が記録する）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unlocatable {
    EnvEmpty,
    EnvRelative {
        value: PathBuf,
    },
    /// `LOCALAPPDATA` が無い・空。
    LocalAppDataMissing,
    LocalAppDataRelative {
        value: PathBuf,
    },
    /// パッケージ専用のフォルダ `dir` の親が無い（OS が作る物なので、組んだ場所が違う）。
    PackageFolderMissing {
        dir: PathBuf,
    },
}

/// 判断の結果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// 今の形（実行ファイルの隣）。`reason` は [`Reason::Neither`]。
    Beside {
        reason: Reason,
    },
    UserRoot {
        root: UserRoot,
        reason: Reason,
    },
    /// 使う形に当たったが場所を決められない → 今の形で続ける（error）。
    Fallback {
        reason: Reason,
        error: Unlocatable,
    },
    /// MSIX 版の起動で場所を決められない。実行ファイルの隣では続けない。
    Unusable {
        reason: Reason,
        error: Unlocatable,
    },
}

/// MSIX 版の起動で、書ける根を使えない理由。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnusableRoot {
    Unlocatable(Unlocatable),
    CreateFailed {
        dir: PathBuf,
        error: String,
    },
    /// 環境変数 `var` の値 `dir` が、入れ先（実行ファイルのフォルダ）か、その下を指す。
    InsideInstall {
        var: &'static str,
        dir: PathBuf,
    },
}

/// プロセスに 1 つの形（`establish` の答え）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// `None`＝今の形（実行ファイルの隣）。`unusable` が在るときは、どこも使わない。
    pub user_root: Option<UserRoot>,
    pub reason: Reason,
    /// `Some` なら起動を続けない。zip 版の起動と読み取りだけの走りでは必ず `None`。
    pub unusable: Option<UnusableRoot>,
}

/// 記憶の置き場を決めるだけの答え（作らない・写さない）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppProfile {
    /// 記憶の置き場。[`app_profile_dir`] と同じ値（[`PROFILE_DIR_ENV`]・在る書ける根の
    /// `profile\areka`・今の形なら実行ファイルの隣の `profile\areka`）。
    Ready(PathBuf),
    /// 書ける根を使う形だが、根のフォルダがまだ無い（`root` は決めた根）。
    RootMissing { root: PathBuf },
    /// 根は在るが、実行ファイルの隣の記憶がまだ写されていない（`migrate_source` の条件）。
    MigrationPending { root: PathBuf },
    /// 書ける根を使う形だが、場所を決められない（[`Decision::Fallback`]・[`Decision::Unusable`]・
    /// [`UnusableRoot::InsideInstall`]）。
    Unlocatable,
    /// パッケージのフォルダに居るのに、自分のパッケージの identity が無い。どこも使わない。
    NoIdentity,
}

/// 純粋な判断。フォルダを作るのは `establish`。
///
/// 順: 環境変数 → winget の控え → 書けない → どれでもない（書けるか分からないも「どれでもない」）。
/// 場所: 環境変数の値（空・相対は [`Unlocatable`]）→ `LOCALAPPDATA\areka`（無い・空・相対は [`Unlocatable`]）。
///
/// MSIX 版の起動は別の順: 絶対パスの環境変数 → パッケージ専用のフォルダ → [`Decision::Unusable`]。
/// 控えと書けるかは見ない。
pub fn decide(signals: &Signals) -> Decision {
    if let PackageRun::Msix(identity) = &signals.package {
        return decide_packaged(signals, identity);
    }
    if let Some(env) = &signals.user_root_env {
        return match absolute(env) {
            Ok(dir) => Decision::UserRoot {
                root: UserRoot {
                    dir,
                    origin: UserRootOrigin::EnvVar,
                },
                reason: Reason::EnvVar,
            },
            Err(value) => Decision::Fallback {
                reason: Reason::EnvVar,
                error: match value {
                    None => Unlocatable::EnvEmpty,
                    Some(value) => Unlocatable::EnvRelative { value },
                },
            },
        };
    }
    let reason = match (&signals.winget_marker, &signals.writability) {
        (Some(marker), _) => Reason::WingetInstall {
            marker: marker.clone(),
        },
        (None, Writability::Denied) => Reason::Unwritable,
        (None, Writability::Writable | Writability::Unknown(_)) => {
            return Decision::Beside {
                reason: Reason::Neither,
            };
        }
    };
    match local_app_data(signals) {
        Ok(lad) => Decision::UserRoot {
            root: UserRoot {
                dir: lad.join(USER_ROOT_DIR_NAME),
                origin: UserRootOrigin::Default,
            },
            reason,
        },
        Err(error) => Decision::Fallback { reason, error },
    }
}

fn decide_packaged(signals: &Signals, identity: &PackageIdentity) -> Decision {
    if let Some(Ok(dir)) = signals.user_root_env.as_deref().map(absolute) {
        return Decision::UserRoot {
            root: UserRoot {
                dir,
                origin: UserRootOrigin::EnvVar,
            },
            reason: Reason::EnvVar,
        };
    }
    let reason = Reason::Package {
        family_name: identity.family_name.clone(),
    };
    match local_app_data(signals) {
        Ok(lad) => Decision::UserRoot {
            root: UserRoot {
                dir: package_data_dir(&lad, &identity.family_name),
                origin: UserRootOrigin::Package,
            },
            reason,
        },
        Err(error) => Decision::Unusable { reason, error },
    }
}

fn local_app_data(signals: &Signals) -> Result<PathBuf, Unlocatable> {
    match signals.local_app_data.as_deref().map(absolute) {
        Some(Ok(dir)) => Ok(dir),
        None | Some(Err(None)) => Err(Unlocatable::LocalAppDataMissing),
        Some(Err(Some(value))) => Err(Unlocatable::LocalAppDataRelative { value }),
    }
}

/// 環境変数の値を絶対パスとして読む。空は `Err(None)`、相対は `Err(Some(値))`。
fn absolute(value: &OsStr) -> Result<PathBuf, Option<PathBuf>> {
    let path = PathBuf::from(value);
    if value.is_empty() {
        Err(None)
    } else if path.is_absolute() {
        Ok(path)
    } else {
        Err(Some(path))
    }
}

/// [`PROFILE_DIR_ENV`] の値のうち使えるもの（絶対パス）。[`USER_ROOT_ENV`] と同じ決まり。記録しない。
pub(crate) fn profile_env_dir(profile_env: Option<&OsStr>) -> Option<PathBuf> {
    absolute(profile_env?).ok()
}

/// 入口で 1 回だけ呼ぶ `profile_env_dir`: 空・相対の値は `error!` を出して捨てる（次の決めへ進む）。
pub fn usable_profile_env(profile_env: Option<&OsStr>) -> Option<PathBuf> {
    let dir = profile_env_dir(profile_env);
    if let (Some(value), None) = (profile_env, &dir) {
        tracing::error!(
            event = "profile_dir_env_unusable",
            value = %Path::new(value).display(),
            "AREKA_PROFILE_DIR is empty or relative; ignored"
        );
    }
    dir
}

/// 記憶の根（`<base>/profile/areka/`）を組む。フォルダは読まず、作らない。
///
/// `base` は、記憶を持つ物のフォルダ。ゴーストは `<MountModel.shiori.dir>`、シェルは
/// `<ShellMount.dir>`、areka 自身は書ける根か実行ファイルのフォルダを渡す。
pub fn profile_areka_root(base: &Path) -> PathBuf {
    base.join("profile").join("areka")
}

/// areka の記憶の置き場。純粋。
///
/// `profile_env`（絶対パスのときだけ・空と相対は捨てる。記録は入口の [`usable_profile_env`]）→ `<書ける根>\profile\areka` → `<exe_dir>\profile\areka` → `None`（`exe_dir` も無い）。
/// 書ける根を使えない形（[`Layout::unusable`]）なら、`profile_env` が在っても `None`。
pub fn app_profile_dir(
    profile_env: Option<&OsStr>,
    layout: &Layout,
    exe_dir: Option<&Path>,
) -> Option<PathBuf> {
    if layout.unusable.is_some() {
        return None;
    }
    if let Some(dir) = profile_env_dir(profile_env) {
        return Some(dir);
    }
    let base = match &layout.user_root {
        Some(root) => root.dir.as_path(),
        None => exe_dir?,
    };
    Some(profile_areka_root(base))
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

#[cfg(test)]
mod test_support;
