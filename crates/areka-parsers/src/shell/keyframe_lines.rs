//! キーフレームのブレスの転記 — surfaces.txt の行を、見出し・行の番号・原文つきで並べる。
//!
//! 転記だけを行い、検証も記録もしない（失敗しない）。見出しの良し悪しと行の意味は下流が決める。

use std::sync::Arc;

use super::lexer::{BraceLines, heading_text, is_keyframe_name};

/// 記録で名指す行。`line` は読んだ文面の 1 始まりの番号で、行の身元になる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyframeRow {
    /// ブレスの見出し（64 字で切る）。
    pub heading: Arc<str>,
    pub line: usize,
    /// 行の原文（前後の空白だけを除く）。
    pub text: Arc<str>,
}

/// 見出しが `keyframe.` で始まる（英字の大小は問わない）か、`keyframe` だけのブレス 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeBrace {
    pub head: Arc<KeyframeRow>,
    pub rows: Vec<Arc<KeyframeRow>>,
}

/// キーフレームに関わる行の転記（登場順）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyframeText {
    pub braces: Vec<KeyframeBrace>,
}

/// 閉じたブレス 1 つがキーフレームのブレスなら転記する（`parse_all` が呼ぶ）。
pub(crate) fn keyframe_brace(header: &[String], lines: &BraceLines) -> Option<KeyframeBrace> {
    let head = header.first()?;
    if !(is_keyframe_name(head) || head.eq_ignore_ascii_case("keyframe")) {
        return None;
    }
    let heading: Arc<str> = heading_text(header).into();
    let row = |&(line, text): &(usize, &str)| {
        Arc::new(KeyframeRow {
            heading: heading.clone(),
            line,
            text: text.into(),
        })
    };
    Some(KeyframeBrace {
        head: row(&lines.heading),
        rows: lines.body.iter().map(row).collect(),
    })
}

#[cfg(test)]
#[path = "keyframe_lines_tests.rs"]
mod tests;
