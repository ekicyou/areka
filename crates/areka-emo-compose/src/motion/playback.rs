//! キーフレームの動き 1 つの再生。

use dola::runtime::{
    DolaRuntime, KeyframePoint, KeyframeRejection, KeyframeRequest, PointValue, RuntimeError,
};
use dola::{DynamicValue, EasingFunction, TimePoint};

use super::issue::{MotionFault, rejection_reason};
use crate::keyframe::{
    AppliedKeyframe, Axes, Composition, KeyframeTarget, KeyframeValue, Length, LengthUnit,
};

/// 実行系ごとに 1 つだけ持つ変数の名前。
const VARIABLE: &str = "value";

/// 動き 1 つ。
pub(crate) struct Playback {
    tracks: Vec<DolaRuntime>,
    target: KeyframeTarget,
    composition: Composition,
}

impl Playback {
    /// `now` を始まりとして動かし始める。
    pub fn start(
        applied: &AppliedKeyframe,
        seed: u64,
        now: TimePoint,
    ) -> Result<Self, MotionFault> {
        let def = applied.def();
        let start = |request| {
            let mut track = DolaRuntime::with_seed(seed);
            track.start_keyframe(request).map_err(fault)?;
            Ok(track)
        };
        Ok(Self {
            tracks: requests(applied, now)?
                .into_iter()
                .map(start)
                .collect::<Result<_, _>>()?,
            target: def.target.clone(),
            composition: def.composition,
        })
    }
}

/// 実行系ごとの頼み。
fn requests(
    applied: &AppliedKeyframe,
    now: TimePoint,
) -> Result<Vec<KeyframeRequest>, MotionFault> {
    use KeyframeTarget as T;

    let def = applied.def();
    let options = applied.options();
    let tracks = match def.target {
        T::Translate(Axes::Both) | T::Clipping => 2,
        T::Translate(_) | T::Scaling(_) | T::Alpha | T::Rotate | T::Skew(_) => 1,
        T::Image => return Err(MotionFault::NotYetUsable(T::Image)),
    };
    let request = |track| {
        let points = def.points.iter().map(|point| KeyframePoint {
            offset: point.offset,
            value: point_value(&point.value, track),
            easing: point.easing.clone().map(EasingFunction::Css),
        });
        KeyframeRequest {
            time_scale: options.rate.unwrap_or(def.rate),
            delay: options.delay.unwrap_or(def.delay),
            iterations: options.iteration_count.unwrap_or(def.iteration_count),
            iteration_delay: options.iteration_delay.unwrap_or(def.iteration_delay),
            fill_mode: options.fill_mode.unwrap_or(def.fill_mode),
            ..KeyframeRequest::new(
                VARIABLE,
                points.collect(),
                options.time.unwrap_or(def.time),
                now,
            )
        }
    };
    Ok((0..tracks).map(request).collect())
}

/// 点の値のうち、`track` 番目の実行系が受け持つ分。
fn point_value(value: &KeyframeValue, track: usize) -> PointValue {
    use KeyframeValue as V;
    match value {
        V::Default => PointValue::Default,
        V::Length(length) => PointValue::Quad(components(*length)),
        V::LengthPair(axes) => PointValue::Quad(components(axes[track])),
        V::Ratio(value) | V::Degrees(value) => PointValue::Scalar(*value),
        V::RatioPair(axes) | V::DegreesPair(axes) => PointValue::Pair(*axes),
        V::Edges(edges) => {
            let unit = [LengthUnit::Px, LengthUnit::Ratio][track];
            PointValue::Quad(edges.map(|edge| if edge.unit == unit { edge.value } else { 0.0 }))
        }
        V::Image(path) => PointValue::Discrete(DynamicValue::String(path.clone())),
    }
}

/// [px, em, 割合, 0]。
fn components(Length { value, unit }: Length) -> [f64; 4] {
    match unit {
        LengthUnit::Px => [value, 0.0, 0.0, 0.0],
        LengthUnit::Em => [0.0, value, 0.0, 0.0],
        LengthUnit::Ratio => [0.0, 0.0, value, 0.0],
    }
}

fn fault(error: RuntimeError) -> MotionFault {
    match error {
        RuntimeError::KeyframeRejected {
            reason: KeyframeRejection::TooShortInfiniteLap { lap },
            ..
        } => MotionFault::TooShortLap { lap },
        RuntimeError::KeyframeRejected { reason, .. } => {
            MotionFault::Rejected(rejection_reason(reason))
        }
        other => MotionFault::Rejected(format!("dola が動きを始められない（{other}）")),
    }
}

#[cfg(test)]
#[path = "playback_tests.rs"]
mod tests;
