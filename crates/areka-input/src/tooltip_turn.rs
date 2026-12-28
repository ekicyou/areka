//! ツールチップの番: 出す文字の改行の読み方と、避ける矩形。

use crate::tooltip_port::TooltipRect;

/// `\n` の 2 字と CR・CRLF を改行の文字にする（ほかは触らない・純粋）。
#[cfg_attr(not(test), expect(dead_code, reason = "番の状態機械がまだ呼ばない"))]
pub(crate) fn display_text(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace("\\n", "\n")
}

/// カーソルの点を中心に、上下左右へ `extent` ずつ取った矩形（純粋）。
#[cfg_attr(not(test), expect(dead_code, reason = "番の状態機械がまだ呼ばない"))]
pub(crate) fn cursor_box(at: (i32, i32), extent: i32) -> TooltipRect {
    let (x, y) = at;
    TooltipRect {
        left: x - extent,
        top: y - extent,
        right: x + extent,
        bottom: y + extent,
    }
}

#[cfg(test)]
#[path = "tooltip_turn_tests.rs"]
mod tests;
