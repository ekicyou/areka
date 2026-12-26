//! 実物を読む口（[`probe`]）・書けるかの確かめの唯一の部品（[`open_dir_for_add`]）と、
//! プロセスのはじめに 1 回だけ走る準備（[`establish`]）。利用者には何も尋ねない。記録の文は ASCII。

use crate::{
    AppProfile, CopyDone, Decision, Layout, PROFILE_DIR_ENV, PackageRun, Reason, Signals,
    USER_ROOT_ENV, Unlocatable, UnusableRoot, UserRoot, UserRootOrigin, WINGET_MARKER_PREFIX,
    Writability, absolute, copy_tree_atomic, decide, is_same_or_below, profile_areka_root,
    profile_env_dir, usable_profile_env,
};
use std::ffi::OsStr;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// `FILE_ADD_FILE`（フォルダに物を足す権限）。
const FILE_ADD_FILE: u32 = 0x2;
/// `FILE_ADD_SUBDIRECTORY`（フォルダにフォルダを足す権限）。
const FILE_ADD_SUBDIRECTORY: u32 = 0x4;
/// `FILE_FLAG_BACKUP_SEMANTICS`（フォルダのハンドルを開くのに要る）。
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

/// フォルダに物を足せるかを、何も作らずに OS へ尋ねる（書けるかの確かめの唯一の部品）。
/// 「物を足す」権限でフォルダを開いてすぐ閉じ、OS の結果をそのまま返す。
/// `write-failure-notice` もこの部品を呼ぶ。
pub fn open_dir_for_add(dir: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .access_mode(FILE_ADD_FILE | FILE_ADD_SUBDIRECTORY)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(dir)
        .map(drop)
}

/// 実行ファイルのフォルダの確かめ。[`open_dir_for_add`] の結果を写すだけ。
pub(crate) fn exe_dir_writability(dir: &Path) -> Writability {
    match open_dir_for_add(dir) {
        Ok(()) => Writability::Writable,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Writability::Denied,
        Err(error) => Writability::Unknown(error.to_string()),
    }
}

/// 実行ファイルのフォルダの直下の winget の控えのファイル（`Areka.Areka.Portable_*.db`・大小無視）。
/// 読めなければ無い扱いで warn。
pub(crate) fn find_winget_marker(exe_dir: &Path) -> Option<String> {
    let entries = match std::fs::read_dir(exe_dir) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(
                event = "user_data_marker_unreadable",
                exe_dir = %exe_dir.display(),
                error = %error,
                "exe folder could not be read for the winget marker; treated as absent"
            );
            return None;
        }
    };
    marker_in(exe_dir, entries)
}

/// [`find_winget_marker`] の内側（一覧の項目を差し込める）。
fn marker_in(
    exe_dir: &Path,
    entries: impl IntoIterator<Item = std::io::Result<std::fs::DirEntry>>,
) -> Option<String> {
    let prefix = WINGET_MARKER_PREFIX.to_ascii_lowercase();
    entries.into_iter().find_map(|entry| {
        let entry = entry
            .inspect_err(|error| {
                tracing::warn!(
                    event = "user_data_marker_unreadable",
                    exe_dir = %exe_dir.display(),
                    error = %error,
                    "an exe folder entry could not be read for the winget marker; skipped"
                );
            })
            .ok()?;
        let name = entry.file_name().into_string().ok()?;
        let lower = name.to_ascii_lowercase();
        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
        (is_file && lower.starts_with(&prefix) && lower.ends_with(".db")).then_some(name)
    })
}

/// 本物の入力を読む薄い口（環境変数 2 つ・控えのファイル・書けるかの確かめ）。
/// 控えが在れば書けるかは確かめない（判断は控えで決まる）。
/// MSIX 版の起動では、控えも書けるかも確かめない（入れ先の中身で置き場を決めない）。
pub fn probe(exe_dir: Option<&Path>, package: &PackageRun) -> Signals {
    let (winget_marker, writability) = match (package, exe_dir) {
        (PackageRun::Msix(_), _) => (None, Writability::Writable),
        (PackageRun::Zip { .. }, None) => (
            None,
            Writability::Unknown("exe folder is unknown".to_owned()),
        ),
        (PackageRun::Zip { .. }, Some(dir)) => match find_winget_marker(dir) {
            // 確かめていない。判断は控えで決まるので値は使われない。
            Some(marker) => (Some(marker), Writability::Writable),
            None => (None, exe_dir_writability(dir)),
        },
    };
    Signals {
        user_root_env: std::env::var_os(USER_ROOT_ENV),
        local_app_data: std::env::var_os("LOCALAPPDATA"),
        winget_marker,
        writability,
        package: package.clone(),
    }
}

/// プロセスのはじめに 1 回: probe → decide → 書ける根を作る → 記憶の引き継ぎ → 記録。
/// `profile_env` は [`crate::PROFILE_DIR_ENV`] の値（使える値が在れば引き継がない＝記憶はそちら）。
pub fn establish(
    exe_dir: Option<&Path>,
    profile_env: Option<&OsStr>,
    package: &PackageRun,
) -> Layout {
    establish_from(&probe(exe_dir, package), exe_dir, profile_env)
}

/// [`establish`] の内側（本物の環境を読まない）。
pub(crate) fn establish_from(
    signals: &Signals,
    exe_dir: Option<&Path>,
    profile_env: Option<&OsStr>,
) -> Layout {
    let profile_env = usable_profile_env(profile_env);
    let mut layout = decide_logged(signals, exe_dir);
    refuse_env_inside_install(
        &mut layout,
        signals,
        exe_dir,
        profile_env.as_deref().map(Path::as_os_str),
    );
    if let Some(root) = layout.user_root.take() {
        let packaged = is_packaged(signals);
        let outcome = if packaged {
            NO_OTHER_FOLDER
        } else {
            STAY_BESIDE
        };
        match create(root, &layout.reason, outcome) {
            Ok(root) => layout.user_root = Some(root),
            Err(error) => layout.unusable = packaged.then_some(error),
        }
    }
    if let (Some(root), None, Some(exe_dir)) = (&layout.user_root, profile_env, exe_dir) {
        migrate(&root.dir, exe_dir);
    }
    log_layout(&layout);
    layout
}

/// 読み取りだけの走りの準備: probe → decide → 記録。
/// 書ける根は作らず（無ければ隣の形）、記憶も写さない。
/// `profile_env` は形を変えない（空・相対の値の記録だけ・記憶の置き場は [`readonly_app_profile_dir`]）。
pub fn establish_readonly(
    exe_dir: Option<&Path>,
    profile_env: Option<&OsStr>,
    package: &PackageRun,
) -> Layout {
    usable_profile_env(profile_env);
    establish_readonly_from(&probe(exe_dir, package), exe_dir)
}

/// [`establish_readonly`] の内側（本物の環境を読まない）。判断と記録は [`establish_from`] と分け合う。
pub fn establish_readonly_from(signals: &Signals, exe_dir: Option<&Path>) -> Layout {
    let mut layout = decide_logged(signals, exe_dir);
    // 何も書かない走りなので、使えなくても止めない。
    layout.unusable = None;
    layout.user_root = layout.user_root.filter(|root| {
        let present = root.dir.is_dir();
        if !present {
            tracing::info!(
                event = "user_root_withheld",
                dir = %root.dir.display(),
                "read-only run: the user root is not created; staying beside the exe"
            );
        }
        present
    });
    log_layout(&layout);
    layout
}

/// 読み取りだけの走りの記憶の置き場。
/// 使える `profile_env` が在ればそれ（空・相対は捨てる）。写すはずの場面（[`migrate_source`]）なら写す元をそのまま返す。
/// ほかは [`app_profile_dir`](crate::app_profile_dir) と同じ値。
pub fn readonly_app_profile_dir(
    profile_env: Option<&OsStr>,
    layout: &Layout,
    exe_dir: Option<&Path>,
) -> Option<PathBuf> {
    if profile_env_dir(profile_env).is_none()
        && let (Some(root), Some(exe_dir)) = (&layout.user_root, exe_dir)
        && let Some((from, to)) = migrate_source(&root.dir, exe_dir)
    {
        tracing::info!(
            event = "app_memory_read_beside",
            from = %from.display(),
            to = %to.display(),
            "read-only run: reading the bundled app memory without copying it"
        );
        return Some(from);
    }
    crate::app_profile_dir(profile_env, layout, exe_dir)
}

/// 記憶の置き場を決めるだけ（作らない・写さない）。
/// 判断と記録は [`establish`] と分け合う。`signals` は呼び手が [`probe`] で詰める（テストは組んで渡す）。
pub fn locate_app_profile(
    signals: &Signals,
    exe_dir: &Path,
    profile_env: Option<&OsStr>,
) -> AppProfile {
    // 環境変数より先に見る（使える値が在っても、areka と違う置き場に書かない）。
    if let PackageRun::Zip {
        in_package_folder: true,
        ..
    } = signals.package
    {
        return AppProfile::NoIdentity;
    }
    let profile_env = usable_profile_env(profile_env);
    // 決めた根をそのまま入れる（作っていないことは呼び手の記録が言う）。
    let mut layout = decide_logged(signals, Some(exe_dir));
    refuse_env_inside_install(
        &mut layout,
        signals,
        Some(exe_dir),
        profile_env.as_deref().map(Path::as_os_str),
    );
    log_layout(&layout);
    if profile_env.is_none() {
        match &layout.user_root {
            // 隣の形と決められない形の見分けは純粋な判断をもう一度見る（理由から読み戻さない）。
            None if matches!(decide(signals), Decision::Fallback { .. }) => {
                return AppProfile::Unlocatable;
            }
            Some(root) if !root.dir.is_dir() => {
                return AppProfile::RootMissing {
                    root: root.dir.clone(),
                };
            }
            Some(root) if migrate_source(&root.dir, exe_dir).is_some() => {
                return AppProfile::MigrationPending {
                    root: root.dir.clone(),
                };
            }
            _ => {}
        }
    }
    // `exe_dir` を渡すので、`None` は書ける根を使えない形だけ。
    crate::app_profile_dir(
        profile_env.as_deref().map(Path::as_os_str),
        &layout,
        Some(exe_dir),
    )
    .map_or(AppProfile::Unlocatable, AppProfile::Ready)
}

/// 判断と、隣に居る・決められないときの記録（ふつうの道と読み取りだけの道が分け合う）。
/// 書ける根に当たれば、まだ作っていない根を入れて返す。
fn decide_logged(signals: &Signals, exe_dir: Option<&Path>) -> Layout {
    if let (Writability::Unknown(error), None) = (&signals.writability, &signals.user_root_env) {
        tracing::warn!(
            event = "user_data_writability_unknown",
            exe_dir = %exe_dir.map(Path::display).map(|d| d.to_string()).unwrap_or_default(),
            error = %error,
            "exe folder writability could not be checked; staying beside the exe"
        );
    }
    if let (true, Some(value)) = (is_packaged(signals), &signals.user_root_env)
        && absolute(value).is_err()
    {
        tracing::error!(
            event = "user_root_env_unusable",
            value = %Path::new(value).display(),
            "AREKA_USER_ROOT is empty or relative; ignored"
        );
    }
    let (user_root, reason, unusable) = match decide(signals) {
        Decision::Beside { reason } => (None, reason, None),
        Decision::Fallback { reason, error } => {
            log_unlocatable(&reason, &error, STAY_BESIDE);
            (None, reason, None)
        }
        Decision::UserRoot { root, reason } => (Some(root), reason, None),
        Decision::Unusable { reason, error } => {
            log_unlocatable(&reason, &error, NO_OTHER_FOLDER);
            (None, reason, Some(UnusableRoot::Unlocatable(error)))
        }
    };
    Layout {
        user_root,
        reason,
        unusable,
    }
}

/// MSIX 版の起動で、環境変数が入れ先の中を指すなら、記録して `layout` を使えない形にする。
fn refuse_env_inside_install(
    layout: &mut Layout,
    signals: &Signals,
    exe_dir: Option<&Path>,
    profile_env: Option<&OsStr>,
) {
    let Some(UnusableRoot::InsideInstall { var, dir }) =
        env_inside_install(signals, exe_dir, profile_env)
    else {
        return;
    };
    tracing::error!(
        event = "user_root_unavailable",
        reason = reason_str(&layout.reason),
        var,
        value = %dir.display(),
        error = "env_inside_install",
        "an environment variable points inside the install folder; {NO_OTHER_FOLDER}"
    );
    layout.user_root = None;
    layout.unusable = Some(UnusableRoot::InsideInstall { var, dir });
}

/// 絶対パスの環境変数のうち、入れ先か、その下を指す最初の物。zip 版の起動と、入れ先が分からないときは `None`。
pub(crate) fn env_inside_install(
    signals: &Signals,
    exe_dir: Option<&Path>,
    profile_env: Option<&OsStr>,
) -> Option<UnusableRoot> {
    let install = exe_dir.filter(|_| is_packaged(signals))?;
    [
        (USER_ROOT_ENV, signals.user_root_env.as_deref()),
        (PROFILE_DIR_ENV, profile_env),
    ]
    .into_iter()
    .find_map(|(var, value)| {
        let dir = absolute(value?).ok()?;
        is_same_or_below(&dir, install).then_some(UnusableRoot::InsideInstall { var, dir })
    })
}

fn is_packaged(signals: &Signals) -> bool {
    signals.package.identity().is_some()
}

/// 書ける根を使えない error の文の後半: zip 版の起動は隣で続け、MSIX 版の起動はどこへも倒れない。
const STAY_BESIDE: &str = "staying beside the exe";
const NO_OTHER_FOLDER: &str = "no other folder is used as the user root";

fn log_unlocatable(reason: &Reason, error: &Unlocatable, outcome: &str) {
    let (kind, tried) = unlocatable(error);
    tracing::error!(
        event = "user_root_unavailable",
        reason = reason_str(reason),
        tried = %tried,
        error = kind,
        "user root could not be located; {outcome}"
    );
}

/// 書ける根を作る（無いときだけ）。パッケージ専用のフォルダは、親が在るときに 1 段だけ作る。
fn create(root: UserRoot, reason: &Reason, outcome: &str) -> Result<UserRoot, UnusableRoot> {
    if root.dir.is_dir() {
        return Ok(root);
    }
    let made = if root.origin == UserRootOrigin::Package {
        if !root.dir.parent().is_some_and(Path::is_dir) {
            let error = Unlocatable::PackageFolderMissing { dir: root.dir };
            log_unlocatable(reason, &error, outcome);
            return Err(UnusableRoot::Unlocatable(error));
        }
        // 別のプロセスが先に作っていれば、それを使う（`create_dir_all` と同じ扱い）。
        std::fs::create_dir(&root.dir).or_else(|error| {
            if root.dir.is_dir() {
                Ok(())
            } else {
                Err(error)
            }
        })
    } else {
        std::fs::create_dir_all(&root.dir)
    };
    match made {
        Ok(()) => {
            tracing::info!(
                event = "user_root_created",
                dir = %root.dir.display(),
                "user root created"
            );
            Ok(root)
        }
        Err(error) => {
            tracing::error!(
                event = "user_root_unavailable",
                reason = "create_failed",
                layout_reason = reason_str(reason),
                dir = %root.dir.display(),
                error = %error,
                "user root could not be created; {outcome}"
            );
            Err(UnusableRoot::CreateFailed {
                dir: root.dir,
                error: error.to_string(),
            })
        }
    }
}

/// 実行ファイルの隣の記憶を書ける根へ一度だけ写す。隣は読むだけ。
/// 写せなくても置き場は書ける根の `profile\areka` のまま。
fn migrate(root: &Path, exe_dir: &Path) {
    let Some((from, to)) = migrate_source(root, exe_dir) else {
        return;
    };
    match copy_tree_atomic(&from, &to, root) {
        Ok(CopyDone::Copied(stats)) => tracing::info!(
            event = "app_memory_migrated",
            from = %from.display(),
            to = %to.display(),
            files = stats.files,
            "app memory migrated to the user root"
        ),
        Ok(CopyDone::Raced) => tracing::info!(
            event = "app_memory_migrated",
            from = %from.display(),
            to = %to.display(),
            raced = true,
            "app memory already migrated by another process"
        ),
        Err(error) => tracing::error!(
            event = "app_memory_migrate_failed",
            from = %from.display(),
            to = %to.display(),
            error = %error,
            "app memory could not be migrated; using the user root profile"
        ),
    }
}

/// 写すはずか（写しの条件の持ち主は 1 つ）: `root\profile\areka` が無く `exe_dir\profile\areka` が
/// フォルダのときだけ `Some((写す元, 写し先))`。[`migrate`] と [`readonly_app_profile_dir`] が分け合う。
pub(crate) fn migrate_source(root: &Path, exe_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let to = profile_areka_root(root);
    let from = profile_areka_root(exe_dir);
    (!to.exists() && from.is_dir()).then_some((from, to))
}

fn log_layout(layout: &Layout) {
    let marker = match &layout.reason {
        Reason::WingetInstall { marker } => marker.as_str(),
        _ => "",
    };
    let (mode, dir, origin) = match &layout.user_root {
        None if layout.unusable.is_some() => ("unusable", String::new(), ""),
        Some(root) => (
            "user_root",
            root.dir.display().to_string(),
            match root.origin {
                UserRootOrigin::Default => "default",
                UserRootOrigin::EnvVar => "env_var",
                UserRootOrigin::Package => "package",
            },
        ),
        None => ("beside", String::new(), ""),
    };
    tracing::info!(
        event = "user_data_layout",
        mode,
        reason = reason_str(&layout.reason),
        user_root = %dir,
        origin,
        marker,
        "user data layout decided"
    );
}

fn reason_str(reason: &Reason) -> &'static str {
    match reason {
        Reason::WingetInstall { .. } => "winget_install",
        Reason::Unwritable => "unwritable",
        Reason::EnvVar => "env_var",
        Reason::Package { .. } => "package",
        Reason::Neither => "none",
    }
}

/// 決められない理由の種類と、試した場所（値か環境変数の名前）。
fn unlocatable(error: &Unlocatable) -> (&'static str, String) {
    match error {
        Unlocatable::EnvEmpty => ("env_empty", USER_ROOT_ENV.to_owned()),
        Unlocatable::EnvRelative { value } => ("env_relative", value.display().to_string()),
        Unlocatable::LocalAppDataMissing => ("local_app_data_missing", "LOCALAPPDATA".to_owned()),
        Unlocatable::LocalAppDataRelative { value } => {
            ("local_app_data_relative", value.display().to_string())
        }
        Unlocatable::PackageFolderMissing { dir } => {
            ("package_folder_missing", dir.display().to_string())
        }
    }
}

#[cfg(test)]
#[path = "establish_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "establish_readonly_tests.rs"]
mod readonly_tests;

#[cfg(test)]
#[path = "establish_locate_tests.rs"]
mod locate_tests;

#[cfg(test)]
#[path = "establish_package_tests.rs"]
mod package_tests;
