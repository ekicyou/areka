//! キーフレームの点の並びから 1 回の途中の値と当て具合を求める。

use std::ops::RangeInclusive;
use std::rc::Rc;

use crate::css_easing::first_reaching;
use crate::easing::EasingFunction;
use crate::runtime::instance_manager::StoryboardInstance;
use crate::runtime::interpolator::{apply_easing, lerp};
use crate::runtime::keyframe_types::{FillMode, KeyframeSample, SampleValue};
use crate::time::{TimeDelta, TimePoint, TimeSpan};
use crate::value::DynamicValue;

/// 再生の段階（インスタンスの時刻の欄と刻みの時刻から求める）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Phase {
    Delay,
    Gap,
    /// 1 回の中の割合（0 以上 1 未満）
    Active(f64),
    Ended,
}

/// 段階を求める（時刻はインスタンスの欄から）。
pub(crate) fn phase(instance: &StoryboardInstance, duration: TimeSpan, now: TimePoint) -> Phase {
    let elapsed = instance.elapsed(now);
    if elapsed.is_negative() {
        return if instance.loops_completed == 0 {
            Phase::Delay
        } else {
            Phase::Gap
        };
    }
    if elapsed < TimeDelta::from(instance.lap_length) {
        let script = instance.time_scale.forward(elapsed);
        let p = script.ratio_of(duration.into()).unwrap_or(0.0);
        return Phase::Active(p.min(1.0f64.next_down()));
    }
    let last =
        u64::try_from(instance.loop_count).is_ok_and(|count| instance.loops_completed + 1 >= count);
    if last { Phase::Ended } else { Phase::Gap }
}

/// 1 つの再生の中身（1 回の長さと値の求め方）。
pub(crate) struct KeyframeBody {
    /// 1 回の長さ（倍率を掛ける前）。戻す止め方では戻す長さ
    pub duration: TimeSpan,
    pub shape: KeyframeShape,
}

pub(crate) enum KeyframeShape {
    Points(PointTrack),
    Fade(FadeTrack),
}

/// 戻す止め方の値（値は持ったまま、当て具合を 0 へ下げる）。
pub(crate) struct FadeTrack {
    pub value: SampleValue,
    /// 戻し始めの当て具合（0 でない）
    pub from_weight: f64,
    pub easing: EasingFunction,
}

impl KeyframeBody {
    /// 段階の値。
    pub(crate) fn sample(&self, phase: Phase) -> KeyframeSample {
        match (&self.shape, phase) {
            (KeyframeShape::Points(track), Phase::Active(p)) => track.sample(p),
            (KeyframeShape::Points(track), Phase::Delay)
                if matches!(track.fill_mode, FillMode::Backwards | FillMode::Both) =>
            {
                track.sample(0.0)
            }
            (KeyframeShape::Points(track), Phase::Gap | Phase::Ended)
                if matches!(track.fill_mode, FillMode::Forwards | FillMode::Both) =>
            {
                track.sample(1.0)
            }
            (KeyframeShape::Fade(fade), Phase::Active(p)) => {
                let weight = fade.from_weight * (1.0 - apply_easing(p, Some(&fade.easing)));
                if weight == 0.0 {
                    return KeyframeSample::Unapplied;
                }
                KeyframeSample::Applied {
                    value: fade.value.clone(),
                    weight,
                }
            }
            _ => KeyframeSample::Unapplied,
        }
    }

    /// つながない値を持つか（項目を除いたときに intern の表を手放す目印）。
    pub(crate) fn holds_discrete(&self) -> bool {
        match &self.shape {
            KeyframeShape::Points(track) => track
                .points
                .iter()
                .any(|point| matches!(point.value, TrackValue::Discrete(_))),
            KeyframeShape::Fade(fade) => matches!(fade.value, SampleValue::Discrete(_)),
        }
    }
}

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
        let (start, end) = self.segment(p);
        let Some(end) = end.filter(|_| start.offset != p) else {
            return self.weighted(&start.value, 1.0);
        };
        let t = (p - start.offset) / (end.offset - start.offset);
        let e = apply_easing(t, Some(self.easing_from(start)));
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

    /// 割合 `p` の答えが変わらずに続く終わりの割合。変わり続けるなら `None`。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn holds_until(&self, p: f64) -> Option<f64> {
        let (start, end) = self.segment(p);
        let end = end?;
        if constant_between(&start.value, &end.value) {
            return Some(end.offset);
        }
        let EasingFunction::Css(css) = self.easing_from(start) else {
            return None;
        };
        // On the point itself the sample is the point's value, not the easing's answer at 0.
        if p == start.offset && css.evaluate(0.0) != 0.0 {
            return None;
        }
        let length = end.offset - start.offset;
        let progress = |p: f64| (p - start.offset) / length;
        let held = css.holds_until(progress(p))?;
        Some(first_reaching(start.offset + held * length, |p| {
            progress(p) >= held
        }))
    }

    /// `p` 以前の最後の点と、その次の点。
    fn segment(&self, p: f64) -> (&TrackPoint, Option<&TrackPoint>) {
        let after = self.points.partition_point(|point| point.offset <= p);
        (
            &self.points[after.saturating_sub(1)],
            self.points.get(after),
        )
    }

    fn easing_from<'a>(&'a self, start: &'a TrackPoint) -> &'a EasingFunction {
        start.easing.as_ref().unwrap_or(&self.easing)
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

fn constant_between(a: &TrackValue, b: &TrackValue) -> bool {
    match (a, b) {
        (TrackValue::Discrete(_), _)
        | (TrackValue::Default, TrackValue::Default | TrackValue::Discrete(_)) => true,
        (TrackValue::Scalar(a), TrackValue::Scalar(b)) => a == b,
        (TrackValue::Pair(a), TrackValue::Pair(b)) => a == b,
        (TrackValue::Quad(a), TrackValue::Quad(b)) => a == b,
        _ => false,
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
