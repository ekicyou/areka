//! 読み直しの対象。

/// 読み直しの対象（窓口の語彙）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReloadTarget {
    Ghost,
    Shiori,
    Shell,
    Balloon,
    Descript(DescriptParts),
}

/// descript の読み直しで読み直す部分（空は無い＝語が 1 つも無ければ呼び手が断る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptParts {
    pub ghost: bool,
    pub shell: bool,
    pub balloon: bool,
}

impl DescriptParts {
    /// すべての descript.txt（`\![reload,descript]`・MCP の `descript`）。
    pub const ALL: DescriptParts = DescriptParts {
        ghost: true,
        shell: true,
        balloon: true,
    };
}
