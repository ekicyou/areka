//! プロセスに 1 つの package identity の判定（MSIX 版の起動かを覚えて配る）と、入れ先を守るか。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub use areka_user_data::PackageRun;
use bevy_ecs::prelude::*;

/// このプロセスの判定の結果（初回に 1 回だけ判定して覚える）。
pub fn run() -> &'static PackageRun {
    static RUN: OnceLock<PackageRun> = OnceLock::new();
    RUN.get_or_init(|| {
        areka_user_data::detect_package_run(crate::roots::user_root::exe_dir().as_deref())
    })
}

/// このプロセスが MSIX 版の起動か。
pub fn is_msix() -> bool {
    run().identity().is_some()
}

/// 入れ先を守るか。
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub enum InstallSide {
    /// 守らない（zip 版の起動・読み取りだけの起動）。
    Open,
    /// `dir`（入れ先）の中を使う答えを断る。
    Sealed { dir: PathBuf },
}

/// このプロセスが入れ先を守るか。
pub fn install_side() -> InstallSide {
    side_from(
        run(),
        crate::readonly::is_on(),
        crate::roots::user_root::exe_dir().as_deref(),
    )
}

fn side_from(run: &PackageRun, readonly: bool, exe_dir: Option<&Path>) -> InstallSide {
    match exe_dir {
        Some(dir) if run.identity().is_some() && !readonly => InstallSide::Sealed {
            dir: dir.to_path_buf(),
        },
        _ => InstallSide::Open,
    }
}

/// World に [`install_side`] の答えを据える（呼び手は `main` だけ）。
pub fn install(world: &mut World) {
    world.insert_resource(install_side());
}

/// World の中の守りが読む（据えていなければ守らない・試験は自分の World に [`InstallSide`] を足す）。
pub fn side_of(world: &World) -> InstallSide {
    world
        .get_resource::<InstallSide>()
        .cloned()
        .unwrap_or(InstallSide::Open)
}

/// 起動用の別名 `<LOCALAPPDATA>\Microsoft\WindowsApps\<exe_name>` の場所。在るかは見ない。
///
/// `LOCALAPPDATA` が使えなければ（無い・空・相対）`exe_name` だけ。
pub fn alias_path(local_app_data: Option<&OsStr>, exe_name: &str) -> PathBuf {
    match local_app_data.map(Path::new) {
        Some(dir) if dir.is_absolute() => dir.join("Microsoft").join("WindowsApps").join(exe_name),
        _ => PathBuf::from(exe_name),
    }
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
