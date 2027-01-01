//! 起動の解決を引数の列から呼ぶテストの口。

use areka_session::alert::AlertScene;
use areka_session::boot_config::{BootResolved, PrepareGhost, resolve_boot_with};
use areka_session::roots::{ResolvedRoots, RootError};

/// テストの口: 引数の列を読み方（`cli::parse`）に通し、起動の求めで [`resolve_boot_with`] を呼ぶ。
pub(crate) fn resolve_boot_from(
    resolved: Result<ResolvedRoots, RootError>,
    args: &[String],
    app_profile_dir: &std::path::Path,
    pick: fn(usize) -> usize,
    prepare_ghost: PrepareGhost,
) -> Result<BootResolved, AlertScene> {
    resolve_boot_with(
        resolved,
        &crate::cli::parse::parse(args).options.boot,
        app_profile_dir,
        pick,
        prepare_ghost,
    )
}

/// 無作為の段へ届いてはならない起動の解決へ渡す選び手。
pub(crate) fn no_pick(n: usize) -> usize {
    panic!("無作為の段へ届いてはならない（候補 {n}）")
}
