//! help のページの設定例に載せる、中継の場所（areka.exe の隣か、起動用の別名か）。

use std::path::{Path, PathBuf};

/// 中継の場所。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeCommand {
    /// areka.exe の隣。
    Beside(PathBuf),
    /// 起動用の別名。在るかはページを開くたびに見る。
    Alias(PathBuf),
}

/// ページ 1 回分の中継の見せ方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BridgeView<'a> {
    Path(&'a Path),
    /// 別名が見つからない（ページに有効にする方法を足す）。
    AliasMissing(&'a Path),
}

impl BridgeCommand {
    /// areka.exe を中継として起こす起動オプション。
    pub const ARG: &'static str = "--mcp-bridge";

    /// ページに載せる形。`exists` は別名のときだけ呼ぶ。
    pub(crate) fn view(&self, exists: impl FnOnce(&Path) -> bool) -> BridgeView<'_> {
        match self {
            Self::Alias(path) if !exists(path) => BridgeView::AliasMissing(path),
            Self::Beside(path) | Self::Alias(path) => BridgeView::Path(path),
        }
    }
}

#[cfg(test)]
#[path = "bridge_command_tests.rs"]
mod tests;
