//! ツールチップを出す場所（基準の辺と高さの上限）。

use crate::api::{ScreenPoint, ScreenRect};

/// 避ける範囲のどちら側に出すか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Below,
    Above,
}

/// 出す場所（物理ピクセル）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placement {
    pub left: i32,
    /// 避ける範囲に向いた辺の高さ。下に出すなら上の辺、上に出すなら下の辺。
    pub edge_y: i32,
    pub side: Side,
    /// 選んだ側の空き。中身がこれより高ければ呼び手が切る。
    pub max_height: i32,
}

/// 避ける範囲の下、入らなければ上、どちらも入らなければ広い側。左右は作業域へ寄せる。
/// 高さの空きが無いか、幅が作業域を超えれば `None`。
pub(super) fn place(
    at: ScreenPoint,
    avoid: ScreenRect,
    (width, height): (i32, i32),
    work: ScreenRect,
) -> Option<Placement> {
    let below_top = avoid.bottom.max(work.top);
    let above_bottom = avoid.top.min(work.bottom);
    let below = work.bottom - below_top;
    let above = above_bottom - work.top;
    let (side, edge_y, max_height) = if below >= height || (above < height && below >= above) {
        (Side::Below, below_top, below)
    } else {
        (Side::Above, above_bottom, above)
    };
    if max_height <= 0 || width > work.right - work.left {
        return None;
    }
    Some(Placement {
        left: at.x.min(work.right - width).max(work.left),
        edge_y,
        side,
        max_height,
    })
}

#[cfg(test)]
#[path = "tooltip_place_tests.rs"]
mod tests;
