//! 窓を作るときの拡張スタイルと常に手前の印。

use super::*;
use crate::bindings::WS_EX_TOPMOST;

const TOPMOST: WindowExStyleFlags = WindowExStyleFlags(WS_EX_TOPMOST as u32);

/// 印のある窓は、今の拡張スタイルに `WS_EX_TOPMOST` を足したもので作る。
#[test]
fn creation_ex_style_adds_topmost_when_marked() {
    let style = WindowStyle::default();
    let ex = creation_ex_style(&style, true);
    assert_eq!(ex, compute_ex_style(&style) | TOPMOST);
}

/// 印の無い窓の拡張スタイルは今と同じ（`WS_EX_TOPMOST` を足さない）。
#[test]
fn creation_ex_style_unchanged_when_unmarked() {
    let style = WindowStyle::default();
    let ex = creation_ex_style(&style, false);
    assert_eq!(ex, compute_ex_style(&style));
    assert_eq!((ex & TOPMOST).0, 0, "既定の窓は帯に入れない");
}
