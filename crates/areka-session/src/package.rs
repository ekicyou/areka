//! プロセスに 1 つの package identity の判定（MSIX 版の起動かを覚えて配る）。

use std::sync::OnceLock;

pub use areka_user_data::PackageRun;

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
