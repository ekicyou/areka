//! 動きの値の範囲と、その範囲で写した矩形。

use std::array::from_fn;
use std::collections::HashMap;
use std::marker::PhantomData;

use dola::runtime::PointValue;
use dola::{CssEasing, TimePoint};

use super::issue::{Acceptance, TargetKind, accepts};
use super::layer::{Basis, Layers};
use super::playback::{Playback, Sampled, point_value};
use crate::keyframe::{KeyframeDef, KeyframeTarget, KeyframeValue, TargetKeyframes};

/// 行き過ぎを読むときに、形 1 つを刻む数。
const EASING_STEPS: u32 = 256;

/// 1 つの相手の値の範囲。当てていないときの値も含む。`clipping` は `clipped` が真のときだけ使える。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Span {
    /// 値ごとの最小。
    pub least: Layers,
    /// 値ごとの最大。
    pub most: Layers,
}

/// 求めた範囲の覚え。
#[derive(Default)]
pub(crate) struct Spans<'a> {
    known: HashMap<Key, Span>,
    easings: Easings,
    /// 覚えている間は実体が動かないので、在りかを鍵にできる。
    keyframes: PhantomData<&'a TargetKeyframes>,
}

/// 参照の実体の在りか・相手の種類・換算の基準 2 つ（小数のビット）。
type Key = (*const TargetKeyframes, TargetKind, [[u64; 9]; 2]);

/// 形の綴りから引く、答えの最小と最大。
type Easings = HashMap<String, [f64; 2]>;

impl<'a> Spans<'a> {
    /// `keyframes` の動きがどの時刻に重なっても収まる範囲。
    ///
    /// `bases` は、相手の大きさが一番小さいときと一番大きいときの基準。変わらない相手では同じ物を 2 つ渡す。
    pub fn get(
        &mut self,
        kind: TargetKind,
        keyframes: &'a TargetKeyframes,
        bases: &[Basis; 2],
    ) -> &Span {
        let mut defs = keyframes.applied.iter().map(|applied| applied.def());
        let clips = defs.any(|def| def.target == KeyframeTarget::Clipping);
        let bases = bases.map(|basis| match clips {
            true => basis,
            false => Basis {
                source: (0.0, 0.0),
                shown: [0.0; 4],
                ..basis
            },
        });
        self.known
            .entry((keyframes, kind, bases.map(bits)))
            .or_insert_with(|| measure(kind, keyframes, &bases, &mut self.easings))
    }
}

fn bits(basis: Basis) -> [u64; 9] {
    let Basis {
        em,
        size,
        source,
        shown: [left, top, right, bottom],
    } = basis;
    [
        em, size.0, size.1, source.0, source.1, left, top, right, bottom,
    ]
    .map(f64::to_bits)
}

fn measure(
    kind: TargetKind,
    keyframes: &TargetKeyframes,
    bases: &[Basis; 2],
    easings: &mut Easings,
) -> Span {
    let layers = Layers::new(&bases[0]);
    let mut span = Span {
        least: layers.clone(),
        most: layers,
    };
    span.join(Layers::new(&bases[1]));
    for applied in &keyframes.applied {
        let def = applied.def();
        let starts = || Playback::start(applied, 0, TimePoint::from_ticks(0)).is_ok();
        if accepts(kind, &def.target) != Acceptance::Yes || !starts() {
            continue;
        }
        let ends = ends(def, easings);
        let before = span.clone();
        // 重ねた答えは、前の答え・形の答え・相手の大きさのどれに対しても 1 次なので、端の組だけで足りる。
        for basis in bases {
            for value in &ends {
                for under in [&before.least, &before.most] {
                    let mut layers = under.clone();
                    layers.put(&def.target, def.composition, value, basis);
                    span.join(layers);
                }
            }
        }
    }
    span
}

impl Span {
    /// `layers` も収まるように広げる。
    fn join(&mut self, layers: Layers) {
        self.least.merge(layers.clone(), f64::min);
        self.most.merge(layers, f64::max);
    }
}

/// 点の間ごとの、形の答えが一番小さいときと一番大きいときの値。
fn ends(def: &KeyframeDef, easings: &mut Easings) -> Vec<Sampled> {
    let mut ends = Vec::new();
    for (from, to) in def.points.iter().zip(def.points.iter().skip(1)) {
        let reach = from
            .easing
            .as_ref()
            .map_or([0.0, 1.0], |one| reach(one, easings));
        let (from, to) = (rows(&from.value), rows(&to.value));
        ends.extend(reach.into_iter().filter_map(|at| match (from, to) {
            (Some(from), Some(to)) => Some(Sampled {
                rows: from_fn(|row| from_fn(|i| from[row][i] * (1.0 - at) + to[row][i] * at)),
                weight: 1.0,
            }),
            (None, Some(rows)) => Some(Sampled { rows, weight: at }),
            (Some(rows), None) => Some(Sampled {
                rows,
                weight: 1.0 - at,
            }),
            (None, None) => None,
        }));
    }
    ends
}

/// [`Sampled::rows`] の並びにした点の値。`default` なら `None`。
fn rows(value: &KeyframeValue) -> Option<[[f64; 4]; 2]> {
    let row = |track| match point_value(value, track) {
        PointValue::Scalar(value) => Some([value, 0.0, 0.0, 0.0]),
        PointValue::Pair([x, y]) => Some([x, y, 0.0, 0.0]),
        PointValue::Quad(values) => Some(values),
        PointValue::Discrete(_) | PointValue::Default => None,
    };
    Some([row(0)?, row(1)?])
}

/// 形の答えの最小と最大。点そのものの値（0 と 1）も含む。
fn reach(easing: &CssEasing, easings: &mut Easings) -> [f64; 2] {
    // shortcut: 刻みより狭い山は数え落とす。dola が形の範囲を答えるようになったら替える。
    *easings.entry(easing.to_string()).or_insert_with(|| {
        let steps = (0..=EASING_STEPS).map(|step| f64::from(step) / f64::from(EASING_STEPS));
        steps.fold([0.0_f64, 1.0_f64], |[least, most], progress| {
            let value = easing.evaluate(progress);
            [least.min(value), most.max(value)]
        })
    })
}

#[cfg(test)]
#[path = "span_tests.rs"]
mod tests;
