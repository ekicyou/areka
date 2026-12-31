//! 起動の求め（`BootRequest`）。

use std::path::PathBuf;

/// 起動の求め（起動の解決へ渡す）。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct BootRequest {
    /// 位置の引数の 1 つ目（`--ghost` が渡されたら None）。
    pub positional_ghost: Option<PathBuf>,
    /// 位置の引数の 2 つ目。
    pub positional_balloon: Option<PathBuf>,
    /// `--ghost` の最初の値（値なしは None・残りは記録だけ）。
    pub ghost: Option<String>,
    pub random: bool,
    pub no_boot_check: bool,
}
