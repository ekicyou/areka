//! キーフレームの動き 1 つの再生。

use dola::runtime::{
    DolaRuntime, EvaluatedValue, KeyframePoint, KeyframeRejection, KeyframeRequest, KeyframeSample,
    NextChange, PointValue, RuntimeError, SampleValue,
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
    pub target: KeyframeTarget,
    pub composition: Composition,
    /// 先の時刻を見るための写し。種と始まりが同じなので、同じ時刻には同じ値を答える。
    /// 実行系の時刻は戻せないので、今の値を答える側とは別に進める。
    scout: Option<Box<Playback>>,
}

/// 今の値。
///
/// `rows` は、位置なら横・縦の [px, em, 割合, 0]（1 軸の名前は 1 行目）、切り抜きなら
/// px・割合の [左, 上, 右, 下]、ほかは 1 行目の頭から 1 つか、横・縦の 2 つ。残りは 0。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sampled {
    pub rows: [[f64; 4]; 2],
    pub weight: f64,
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
            scout: None,
        })
    }

    /// [`Self::start`] と同じ動きに、先の時刻を見る写しを付ける。
    pub fn scouted(
        applied: &AppliedKeyframe,
        seed: u64,
        now: TimePoint,
    ) -> Result<Self, MotionFault> {
        let mut playback = Self::start(applied, seed, now)?;
        playback.scout = Some(Box::new(Self::start(applied, seed, now)?));
        Ok(playback)
    }

    /// `ahead` なら先の時刻を見る写し、でなければ自分。
    pub fn side(&self, ahead: bool) -> &Playback {
        if ahead {
            self.scout.as_deref().expect("先を見る再生は写しを持つ")
        } else {
            self
        }
    }

    /// [`Self::side`] の書ける借り。
    pub fn side_mut(&mut self, ahead: bool) -> &mut Playback {
        if ahead {
            self.scout.as_deref_mut().expect("先を見る再生は写しを持つ")
        } else {
            self
        }
    }

    /// `now` まで進める。
    pub fn tick(&mut self, now: TimePoint) {
        for track in &mut self.tracks {
            track.tick(now);
        }
    }

    /// 最後に進めた時刻の値。当てていなければ `None`。
    pub fn sample(&self) -> Option<Sampled> {
        let mut sampled = Sampled {
            rows: [[0.0; 4]; 2],
            weight: 0.0,
        };
        for (row, track) in sampled.rows.iter_mut().zip(&self.tracks) {
            let Some(EvaluatedValue::Keyframe(KeyframeSample::Applied { value, weight })) =
                track.value(VARIABLE)
            else {
                return None;
            };
            match value {
                SampleValue::Scalar(value) => row[0] = *value,
                SampleValue::Pair(value) => row[..2].copy_from_slice(value),
                SampleValue::Quad(value) => *row = *value,
                SampleValue::Discrete(_) => unreachable!("image の動きは始められない"),
            }
            sampled.weight = *weight;
        }
        Some(sampled)
    }

    /// 最後に進めた時刻の後で、次に値か状態が変わる時刻。
    pub fn next_change(&self) -> NextChange {
        let tracks = self.tracks.iter().map(DolaRuntime::next_change);
        tracks.fold(NextChange::Never, earlier)
    }
}

/// 2 つのうち早い方。
pub(super) fn earlier(a: NextChange, b: NextChange) -> NextChange {
    use NextChange::{At, EveryFrame, Never};
    match (a, b) {
        (EveryFrame, _) | (_, EveryFrame) => EveryFrame,
        (At(a), At(b)) => At(a.min(b)),
        (Never, other) | (other, Never) => other,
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
pub(super) fn point_value(value: &KeyframeValue, track: usize) -> PointValue {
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

#[cfg(test)]
#[path = "playback_sample_tests.rs"]
mod sample_tests;
