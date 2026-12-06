//! ゴーストの呼び出しの型。

use std::path::PathBuf;

/// 呼ばれる側（`OnGhostCalling` の Ref0〜3 の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallTarget {
    /// 目録の項目のフォルダ。
    pub dir: PathBuf,
    pub folder: String,
    /// `descript.txt` の `name`（無ければフォルダ名）。
    pub name: String,
    /// `descript.txt` の `sakura.name`。
    pub sakura_name: Option<String>,
}
