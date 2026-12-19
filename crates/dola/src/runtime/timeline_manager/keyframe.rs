//! キーフレームの点の並びから 1 回の途中の値と当て具合を求める。
// The playback items that call this are wired in a later step; until then the lib build sees it unused.
#![allow(dead_code)]

use std::ops::RangeInclusive;
use std::rc::Rc;

use crate::easing::EasingFunction;
use crate::runtime::interpolator::{apply_easing, lerp};
use crate::runtime::keyframe_types::{FillMode, KeyframeSample, SampleValue};
use crate::value::DynamicValue;

/// 点の並びが持つ値（つながない値は intern 済み）。
#[derive(Debug, Clone)]
pub(crate) enum TrackValue {
    Scalar(f64),
    Pair([f64; 2]),
    Quad([f64; 4]),
    Discrete(Rc<DynamicValue>),
    Default,
}

struct TrackPoint {
    offset: f64,
    value: TrackValue,
    easing: Option<EasingFunction>,
}

/// 割合の昇順の点の並び。先頭は割合 0・最後は割合 1。
pub(crate) struct PointTrack {
    points: Vec<TrackPoint>,
    easing: EasingFunction,
    fill_mode: FillMode,
    range: Option<RangeInclusive<f64>>,
}

impl PointTrack {
    /// 検査を通った点から組む（並べ替えと同じ割合の後勝ちをここで行う）。
    pub(crate) fn new(
        mut points: Vec<(f64, TrackValue, Option<EasingFunction>)>,
        easing: EasingFunction,
        fill_mode: FillMode,
        range: Option<RangeInclusive<f64>>,
    ) -> Self {
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut sorted: Vec<TrackPoint> = Vec::with_capacity(points.len());
        for (offset, value, easing) in points {
            let point = TrackPoint {
                offset,
                value,
                easing,
            };
            match sorted.last_mut() {
                Some(last) if last.offset == offset => *last = point,
                _ => sorted.push(point),
            }
        }
        Self {
            points: sorted,
            easing,
            fill_mode,
            range,
        }
    }

    /// 1 回の中の割合 `p` の値と当て具合。
    pub(crate) fn sample(&self, p: f64) -> KeyframeSample {
        let after = self.points.partition_point(|point| point.offset <= p);
        let start = &self.points[after.saturating_sub(1)];
        let Some(end) = self.points.get(after).filter(|_| start.offset != p) else {
            return self.weighted(&start.value, 1.0);
        };
        let t = (p - start.offset) / (end.offset - start.offset);
        let e = apply_easing(t, Some(start.easing.as_ref().unwrap_or(&self.easing)));
        match (&start.value, &end.value) {
            (TrackValue::Default, TrackValue::Default | TrackValue::Discrete(_)) => {
                KeyframeSample::Unapplied
            }
            (TrackValue::Default, b) => self.weighted(b, e),
            (a @ TrackValue::Discrete(_), _) => self.weighted(a, 1.0),
            (a, TrackValue::Default) => self.weighted(a, 1.0 - e),
            (a, b) => self.weighted(&lerp_value(a, b, e), 1.0),
        }
    }

    /// 点がつながない値と default だけか（点の間で値が動かない）。
    pub(crate) fn only_discrete_and_default(&self) -> bool {
        self.points
            .iter()
            .all(|point| matches!(point.value, TrackValue::Discrete(_) | TrackValue::Default))
    }

    /// 割合 `p` より後の最初の点の割合。
    pub(crate) fn next_offset_after(&self, p: f64) -> Option<f64> {
        self.points
            .iter()
            .map(|point| point.offset)
            .find(|&offset| offset > p)
    }

    fn weighted(&self, value: &TrackValue, weight: f64) -> KeyframeSample {
        let value = match value {
            TrackValue::Scalar(v) => SampleValue::Scalar(self.fit(*v)),
            TrackValue::Pair(v) => SampleValue::Pair(v.map(|v| self.fit(v))),
            TrackValue::Quad(v) => SampleValue::Quad(v.map(|v| self.fit(v))),
            TrackValue::Discrete(v) => SampleValue::Discrete(Rc::clone(v)),
            TrackValue::Default => return KeyframeSample::Unapplied,
        };
        if weight == 0.0 {
            return KeyframeSample::Unapplied;
        }
        KeyframeSample::Applied { value, weight }
    }

    // clamp panics on an inverted range and drops NaN, so compare instead.
    fn fit(&self, v: f64) -> f64 {
        match &self.range {
            Some(range) if v < *range.start() => *range.start(),
            Some(range) if v > *range.end() => *range.end(),
            _ => v,
        }
    }
}

fn lerp_value(a: &TrackValue, b: &TrackValue, e: f64) -> TrackValue {
    match (a, b) {
        (TrackValue::Scalar(a), TrackValue::Scalar(b)) => TrackValue::Scalar(lerp(*a, *b, e)),
        (TrackValue::Pair(a), TrackValue::Pair(b)) => {
            TrackValue::Pair(std::array::from_fn(|i| lerp(a[i], b[i], e)))
        }
        (TrackValue::Quad(a), TrackValue::Quad(b)) => {
            TrackValue::Quad(std::array::from_fn(|i| lerp(a[i], b[i], e)))
        }
        _ => a.clone(),
    }
}

#[cfg(test)]
#[path = "keyframe_tests.rs"]
mod tests;
