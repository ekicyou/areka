//! シェルとバルーンの種別と、切替先の候補。

use std::path::PathBuf;

/// 切替の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinKind {
    /// シェル（今のゴーストの `shell/` の下）。
    Shell,
    /// バルーン（ベースウェアの根の `balloon/` の下）。
    Balloon,
}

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
