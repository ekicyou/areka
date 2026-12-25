//! 外形の外に見せる余白（`OverflowMargin`）と、上限に収めて物理の幅にする計算。

use areka_emo_compose::{MAX_AREA, MAX_EXTENT};
use wintf::ecs::InsetsPx;

use super::{ScaleRatio, TagScale};

/// 外形の外に見せる幅（原寸のピクセル・絵の向きの左上右下）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OverflowMargin {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl OverflowMargin {
    fn map(self, f: impl Fn(u32) -> u32) -> Self {
        OverflowMargin {
            left: f(self.left),
            top: f(self.top),
            right: f(self.right),
            bottom: f(self.bottom),
        }
    }
}

/// 外形・倍率の上限に収めた余白と、窓と描画面へ書く幅。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "余白を受ける口が入るまで、使うのはテストだけ")
)]
fn fit(
    requested: OverflowMargin,
    native: (u32, u32),
    k: ScaleRatio,
    tag: TagScale,
) -> (OverflowMargin, InsetsPx) {
    if requested == OverflowMargin::default() {
        return (requested, InsetsPx::default());
    }
    let capped = requested.map(|side| side.min(native.0.max(native.1)));
    let (scale_x, scale_y) = tag.layout_scale(k);
    // 描画面の大きさは wintf が f32 の外接枠を切り上げて決めるので、同じ計算で数える。
    let surface = |len: u32, scale: f32| (len as f32 * scale.abs()).ceil() as u32;
    let physical = (surface(native.0, scale_x), surface(native.1, scale_y));
    let fitted = |m: OverflowMargin| {
        let px = tag.screen_insets(k, m);
        let sides = [px.left, px.top, px.right, px.bottom].map(i32::unsigned_abs);
        let fits = within_limits(native, [m.left, m.top, m.right, m.bottom])
            && within_limits(physical, sides);
        fits.then_some((m, px))
    };
    if let Some(whole) = fitted(capped) {
        return whole;
    }
    // 割り算の切り捨ても `scale_len` も `n` について減らないので、収まる `n` は 0 から続きの 1 区間になる。
    // 上の位から決める二分探索で、その端（最大の `n`）を得る。`n = 0` でも越えるときは 0 のまま残る。
    let (mut n, mut best) = (0_u64, Default::default());
    for bit in (0..16).rev() {
        let next = n | 1 << bit;
        let shrunk = capped.map(|side| (u64::from(side) * next / 65_536) as u32);
        if let Some(found) = fitted(shrunk) {
            (n, best) = (next, found);
        }
    }
    best
}

/// 左上右下に `sides` を足した範囲が、一辺と面積の上限の内か。
fn within_limits((w, h): (u32, u32), [left, top, right, bottom]: [u32; 4]) -> bool {
    let w = u64::from(w) + u64::from(left) + u64::from(right);
    let h = u64::from(h) + u64::from(top) + u64::from(bottom);
    let side = u64::from(MAX_EXTENT);
    w <= side && h <= side && w * h <= MAX_AREA
}

#[cfg(test)]
#[path = "overflow_tests.rs"]
mod tests;
