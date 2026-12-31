//! tooltipブレスの転記 — surfaces.txt の当たり判定の説明の行を原文のまま並べる。
//!
//! 転記だけを行い、検証も記録もしない（失敗しない）。行を分けて厳しく読むのは下流。

use super::lexer::{BraceLines, is_tooltip_heading};

/// tooltipブレス 1 つの転記。
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipBrace {
    /// 見出しの原文（例 `sakura.tooltips`）。
    pub heading: String,
    /// 本体の行の原文（両端の空白だけを除く・登場順）。
    pub lines: Vec<String>,
}

/// 閉じたブレス 1 つが tooltipブレスなら転記する（`parse_all` が呼ぶ）。
pub(crate) fn tooltip_brace(header: &[String], lines: &BraceLines) -> Option<TooltipBrace> {
    is_tooltip_heading(header).then(|| TooltipBrace {
        heading: header.join(","),
        lines: lines
            .body
            .iter()
            .map(|(_, text)| text.to_string())
            .collect(),
    })
}
