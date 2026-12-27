//! サムネイルを置く位置と大きさ（純粋な関数）。

use areka_reactor::ScreenRect;
use wintf::ecs::RectI;

/// 指している行の在る画面の作業領域（物理 px）と拡大率。
pub(super) struct Screen {
    pub work: RectI,
    pub dpi: u32,
}

/// 行の中心を含む段。行が一覧のスクロールで隠れていれば `None`。
pub(super) fn own_stage(row: ScreenRect, stages: &[ScreenRect]) -> Option<&ScreenRect> {
    let (x, y) = (row.left.midpoint(row.right), row.top.midpoint(row.bottom));
    stages
        .iter()
        .find(|s| (s.left..s.right).contains(&x) && (s.top..s.bottom).contains(&y))
}

/// 置く矩形（物理 px）。行がどの段にも見えていないか、段と重ならずに置ける幅が無ければ `None`。
pub(super) fn place(
    row: ScreenRect,
    stages: &[ScreenRect],
    screen: &Screen,
    image: (u32, u32),
) -> Option<RectI> {
    let own = own_stage(row, stages)?;
    let work = screen.work;
    let (work_left, work_right) = (i64::from(work.left), i64::from(work.right));
    let (work_top, work_bottom) = (i64::from(work.top), i64::from(work.bottom));

    let scaled = |px: u32| scale(i64::from(px), i64::from(screen.dpi), 96);
    let (mut width, mut height) = (scaled(image.0), scaled(image.1));
    let tallest = work_bottom - work_top;
    if height > tallest {
        width = scale(width, tallest, height);
        height = tallest;
    }
    let top_for = |height: i64| i64::from(row.top).min(work_bottom - height).max(work_top);
    let top = top_for(height);

    // 自分の段が作業領域の外へ出ていても、空きは作業領域の中だけで測る。
    let right_start = i64::from(own.right).max(work_left);
    let mut right_end = work_right;
    let mut left_end = i64::from(own.left).min(work_right);
    for stage in stages {
        if i64::from(stage.top) < top + height && top < i64::from(stage.bottom) {
            left_end = left_end.min(i64::from(stage.left));
            if stage.right > own.right {
                right_end = right_end.min(i64::from(stage.left));
            }
        }
    }
    let right_gap = (right_end - right_start).max(0);
    let left_gap = (left_end - work_left).max(0);

    let widest = right_gap.max(left_gap);
    if widest == 0 {
        return None;
    }
    if width > widest {
        height = scale(height, widest, width);
        width = widest;
    }
    // 縮めた幅は広い側と等しいので、同じ幅なら右になる。
    let left = if width <= right_gap {
        right_start
    } else {
        left_end - width
    };
    let top = top_for(height);
    Some(RectI {
        left: left as i32,
        top: top as i32,
        right: (left + width) as i32,
        bottom: (top + height) as i32,
    })
}

/// `value × numerator ÷ denominator` の四捨五入（下限は 1 px）。
fn scale(value: i64, numerator: i64, denominator: i64) -> i64 {
    ((value * numerator + denominator / 2) / denominator).max(1)
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
