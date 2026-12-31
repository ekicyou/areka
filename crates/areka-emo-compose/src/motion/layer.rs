//! 動きの値を軸ごとに重ね、長さの単位を画素に直して、見た目の値にする計算。

use std::array::from_fn;
use std::slice::from_mut;

use super::playback::Sampled;
use crate::keyframe::{Axes, Composition, KeyframeTarget, stack};
use crate::look::{Crop, Look};
use crate::look_apply::PictureFacts;

/// 長さの単位を画素に直す基準。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Basis {
    /// 1em の画素の数。
    pub em: f64,
    /// 相手の幅・高さ。
    pub size: (f64, f64),
    /// 切り抜きを数える座標の幅・高さ。
    pub source: (f64, f64),
    /// 切り抜きの動きを当てていないときに見せる矩形（左・上・右・下）。
    pub shown: [f64; 4],
}

impl Basis {
    /// 描いている対象の基準。
    pub fn of(facts: &PictureFacts, em: f64) -> Self {
        let wide = |(width, height)| (f64::from(width), f64::from(height));
        Self {
            em,
            size: wide(facts.size),
            source: wide(facts.source),
            shown: facts.shown.map(|edge| edge as f64),
        }
    }
}

/// 重ねている途中の答え。2 つ組は横・縦。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layers {
    pub(super) translate: [f64; 2],
    pub(super) scale: [f64; 2],
    pub(super) skew: [f64; 2],
    pub(super) rotate: f64,
    pub(super) alpha: f64,
    pub(super) clipping: [f64; 4],
    pub(super) clipped: bool,
}

impl Layers {
    /// 何も重ねていない答え。
    pub fn new(basis: &Basis) -> Self {
        Self {
            translate: [0.0; 2],
            scale: [1.0; 2],
            skew: [0.0; 2],
            rotate: 0.0,
            alpha: 1.0,
            clipping: basis.shown,
            clipped: false,
        }
    }

    /// 動き 1 つの今の値を、前までの答えに重ねる。当て具合 0 の切り抜きは、当てていないのと同じ。
    pub fn put(
        &mut self,
        target: &KeyframeTarget,
        composition: Composition,
        value: &Sampled,
        basis: &Basis,
    ) {
        use KeyframeTarget as T;

        let Sampled {
            rows: [first, second],
            weight,
        } = *value;
        let length = |[px, em, ratio, _]: [f64; 4], whole| px + em * basis.em + ratio * whole;
        let (width, height) = basis.size;
        let (under, values) = match target {
            T::Translate(axes) => {
                let along = if *axes == Axes::Y { height } else { width };
                let values = [length(first, along), length(second, height), 0.0, 0.0];
                (on(&mut self.translate, *axes), values)
            }
            T::Scaling(axes) => (on(&mut self.scale, *axes), first),
            T::Skew(axes) => (on(&mut self.skew, *axes), first),
            T::Rotate => (from_mut(&mut self.rotate), first),
            T::Alpha => (from_mut(&mut self.alpha), first),
            T::Clipping => {
                self.clipped |= weight != 0.0;
                let (width, height) = basis.source;
                let wholes = [width, height, width, height];
                let values = from_fn(|i| first[i] + second[i] * wholes[i]);
                (&mut self.clipping[..], values)
            }
            T::Image => return,
        };
        for (under, value) in under.iter_mut().zip(values) {
            *under = stack(target, composition, *under, value, weight);
        }
    }

    /// 値ごとに、`other` の値と比べて `pick` が選ぶ方にする。
    pub fn merge(&mut self, mut other: Layers, pick: fn(f64, f64) -> f64) {
        for (value, other) in self.values().zip(other.values()) {
            *value = pick(*value, *other);
        }
        self.clipped |= other.clipped;
    }

    /// 全部の値。
    pub(super) fn values(&mut self) -> impl Iterator<Item = &mut f64> {
        let pairs = [&mut self.translate, &mut self.scale, &mut self.skew];
        let singles = [&mut self.rotate, &mut self.alpha];
        let pairs = pairs.into_iter().flatten();
        pairs.chain(singles).chain(&mut self.clipping)
    }

    /// 重ね終えた答えを、`center` を変形の中心にした見た目の値にする。
    pub fn look(self, center: (f64, f64)) -> Look {
        let pair = |[x, y]: [f64; 2]| (x as f32, y as f32);
        let [left, top, right, bottom] = self.clipping.map(|edge| edge as f32);
        Look {
            translate: pair(self.translate),
            scale: pair(self.scale),
            skew: pair(self.skew),
            rotate: self.rotate as f32,
            opacity: self.alpha.clamp(0.0, 1.0) as f32,
            center: Some(pair(center.into())),
            crop: self.clipped.then_some(Crop {
                left,
                top,
                right,
                bottom,
            }),
        }
    }
}

/// 横・縦のうち、`axes` が動かす分。
fn on(pair: &mut [f64; 2], axes: Axes) -> &mut [f64] {
    match axes {
        Axes::Both => pair,
        Axes::X => &mut pair[..1],
        Axes::Y => &mut pair[1..],
    }
}

#[cfg(test)]
#[path = "layer_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "layer_basis_tests.rs"]
mod basis_tests;
