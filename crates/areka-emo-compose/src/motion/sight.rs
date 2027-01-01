//! 最後に描いた姿から、比べる姿がどれだけ変わって見えるかの見積もり。

use super::layer::Basis;
use crate::look::{Affine, Look};

/// 描き直す幅。最後に描いた姿から、これ以上変わって見えるときに描く。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    /// 隅と切り抜きの辺が、画面の上で動く距離（物理画素）。
    pub corner: f64,
    /// 透過度の差。
    pub opacity: f64,
}

impl Widths {
    /// 目に付かない変化の上限。
    pub const DEFAULT: Self = Self {
        corner: 0.25,
        opacity: 1.0 / 255.0,
    };
    /// 値が変わるたびに描く。
    pub const EVERY_CHANGE: Self = Self {
        corner: 0.0,
        opacity: 0.0,
    };

    /// 動いた距離と透過度の差が、どちらも幅より小さいか。有限でない数は、小さいと数えない。
    pub(super) fn hides(&self, moved: f64, fade: f64) -> bool {
        moved < self.corner && fade < self.opacity
    }
}

/// 相手 1 つの、最後に描いた姿から比べる姿への変わり方。親の動きは含まない。
///
/// 長さは、相手の範囲の画素で数える。どれも上限で、本当の値より小さくはならない。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Shift {
    /// 見せている矩形の隅と、切り抜きの辺が動いた距離。
    pub moved: f64,
    /// 比べる姿が、何も変えない姿から隅を動かしている距離。
    pub reach: f64,
    /// 比べる姿の変形が、長さを伸ばす倍率。
    pub stretch: f64,
    /// 2 つの姿の変形の、倍率と向きの差。
    pub turn: f64,
    /// 透過度の差。
    pub fade: f64,
}

impl Shift {
    /// `grow` は、切り抜きを数える座標の 1 が、相手の範囲の画素のいくつに当たるか。
    pub fn between(basis: &Basis, grow: f64, drawn: &Look, seen: &Look) -> Self {
        let (drawn, seen) = (drawn.finite().0, seen.finite().0);
        let size = (basis.size.0 as u32, basis.size.1 as u32);
        let fade = f64::from((seen.opacity - drawn.opacity).abs());
        let (from, to) = match (drawn.matrix(size), seen.matrix(size)) {
            (Ok(from), Ok(to)) => (from, to),
            // どちらの姿でも絵が無い。中の絵も見えないので、動いていないと数える。
            (Err(_), Err(_)) => (Affine::IDENTITY, Affine::IDENTITY),
            // 絵が現れたか、消えた。
            _ => {
                return Self {
                    moved: f64::INFINITY,
                    stretch: 1.0,
                    fade,
                    ..Self::default()
                };
            }
        };
        let (mut moved, mut reach) = (0.0_f64, 0.0_f64);
        let [left, top, right, bottom] = sight(basis);
        for corner in [(left, top), (right, top), (left, bottom), (right, bottom)] {
            let (before, after) = (map(&from, corner), map(&to, corner));
            moved = moved.max((after.0 - before.0).hypot(after.1 - before.1));
            reach = reach.max((after.0 - corner.0).hypot(after.1 - corner.1));
        }
        let stretch = stretch_of(&to);
        let edges = |look: &Look| match look.crop {
            Some(crop) => [crop.left, crop.top, crop.right, crop.bottom].map(f64::from),
            None => basis.shown,
        };
        let edge = edges(&drawn)
            .into_iter()
            .zip(edges(&seen))
            .fold(0.0_f64, |most, (before, after)| {
                most.max((after - before).abs())
            });
        let [a, b, c, d] = linear(&to);
        let [e, f, g, h] = linear(&from);
        Self {
            moved: moved + stretch * grow * edge,
            reach,
            stretch,
            turn: (a - e).hypot(b - f).hypot((c - g).hypot(d - h)),
            fade,
        }
    }
}

/// 切り抜きを数える座標の 1 が、相手の範囲の画素のいくつに当たるか。縮めて置いた相手では 1 と数える。
pub(super) fn grow_of(basis: &Basis) -> f64 {
    let ratio = |size: f64, source: f64| if source > 0.0 { size / source } else { 1.0 };
    ratio(basis.size.0, basis.source.0)
        .max(ratio(basis.size.1, basis.source.1))
        .max(1.0)
}

/// 相手が見せている物を全部含む矩形（相手の範囲の左上から・左・上・右・下）。
fn sight(basis: &Basis) -> [f64; 4] {
    let (width, height) = basis.size;
    let [left, top, right, bottom] = basis.shown;
    let whole = left <= 0.0 && top <= 0.0 && right >= basis.source.0 && bottom >= basis.source.1;
    // 元の絵の一部だけを見せる画像は、範囲がそのまま見せている矩形になる。
    if !whole {
        return [0.0, 0.0, width, height];
    }
    let grow = grow_of(basis);
    [
        (left * grow).min(0.0),
        (top * grow).min(0.0),
        (right * grow).max(width),
        (bottom * grow).max(height),
    ]
}

fn linear(matrix: &Affine) -> [f64; 4] {
    [matrix.m11, matrix.m12, matrix.m21, matrix.m22].map(f64::from)
}

fn map(matrix: &Affine, (x, y): (f64, f64)) -> (f64, f64) {
    let [m11, m12, m21, m22] = linear(matrix);
    (
        x * m11 + y * m21 + f64::from(matrix.dx),
        x * m12 + y * m22 + f64::from(matrix.dy),
    )
}

/// 変形が長さを伸ばす倍率の最大。
fn stretch_of(matrix: &Affine) -> f64 {
    let [a, b, c, d] = linear(matrix);
    let (sum, det) = (a * a + b * b + c * c + d * d, a * d - b * c);
    ((sum + (sum * sum - 4.0 * det * det).max(0.0).sqrt()) / 2.0).sqrt()
}

#[cfg(test)]
#[path = "sight_tests.rs"]
mod tests;
