//! 動きの値を軸ごとに重ね、長さの単位を画素に直して、見た目の値にする計算。

use std::slice::from_mut;

use super::playback::Sampled;
use crate::keyframe::{Axes, Composition, KeyframeTarget, stack};
use crate::look::Look;

/// 重ねている途中の答え。2 つ組は横・縦。
pub(crate) struct Layers {
    translate: [f64; 2],
    scale: [f64; 2],
    skew: [f64; 2],
    rotate: f64,
    alpha: f64,
}

impl Layers {
    /// 何も重ねていない答え。
    pub fn new() -> Self {
        Self {
            translate: [0.0; 2],
            scale: [1.0; 2],
            skew: [0.0; 2],
            rotate: 0.0,
            alpha: 1.0,
        }
    }

    /// 動き 1 つの今の値を、前までの答えに重ねる。
    pub fn put(&mut self, target: &KeyframeTarget, composition: Composition, value: &Sampled) {
        use KeyframeTarget as T;

        let Sampled {
            rows: [first, second],
            weight,
        } = *value;
        let pair = [first[0], first[1]];
        let (under, values) = match target {
            T::Translate(axes) => (on(&mut self.translate, *axes), [first[0], second[0]]),
            T::Scaling(axes) => (on(&mut self.scale, *axes), pair),
            T::Skew(axes) => (on(&mut self.skew, *axes), pair),
            T::Rotate => (from_mut(&mut self.rotate), pair),
            T::Alpha => (from_mut(&mut self.alpha), pair),
            T::Clipping | T::Image => return,
        };
        for (under, value) in under.iter_mut().zip(values) {
            *under = stack(target, composition, *under, value, weight);
        }
    }

    /// 重ね終えた答えを、`center` を変形の中心にした見た目の値にする。
    pub fn look(self, center: (f64, f64)) -> Look {
        let pair = |[x, y]: [f64; 2]| (x as f32, y as f32);
        Look {
            translate: pair(self.translate),
            scale: pair(self.scale),
            skew: pair(self.skew),
            rotate: self.rotate as f32,
            opacity: self.alpha.clamp(0.0, 1.0) as f32,
            center: Some(pair(center.into())),
            crop: None,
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
