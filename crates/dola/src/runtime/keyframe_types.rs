//! キーフレーム再生の頼み・答え・拒みの理由・次に変わる時刻の公開型。

use std::num::NonZeroU32;
use std::ops::RangeInclusive;
use std::rc::Rc;

use crate::css_easing::CssEasing;
use crate::easing::EasingFunction;
use crate::time::{TimeDelta, TimePoint, TimeScale, TimeSpan};
use crate::value::DynamicValue;

/// キーフレームの頼み（1 つの変数を点の並びで動かす）。
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframeRequest {
    pub variable: String,
    pub points: Vec<KeyframePoint>,
    /// 点に形が無い区間の形
    pub easing: EasingFunction,
    /// 1 回の長さ（倍率を掛ける前）
    pub duration: TimeSpan,
    pub time_scale: TimeScale,
    /// 負なら途中から始まる
    pub delay: TimeDelta,
    pub iterations: IterationCount,
    pub iteration_delay: IterationDelay,
    pub fill_mode: FillMode,
    /// 数の値を収める範囲（当て具合には当てない）
    pub range: Option<RangeInclusive<f64>>,
    /// dola が意味を見ない数（印）
    pub tag: u64,
    pub start_time: TimePoint,
}

impl KeyframeRequest {
    /// 既定（ease・倍率 1・遅れ 0・回数 1・間なし・fill-mode none・範囲なし・印 0）で組む。
    pub fn new(
        variable: impl Into<String>,
        points: Vec<KeyframePoint>,
        duration: TimeSpan,
        start_time: TimePoint,
    ) -> Self {
        Self {
            variable: variable.into(),
            points,
            easing: default_easing(),
            duration,
            time_scale: TimeScale::ONE,
            delay: TimeDelta::ZERO,
            iterations: IterationCount::default(),
            iteration_delay: IterationDelay::None,
            fill_mode: FillMode::None,
            range: None,
            tag: 0,
            start_time,
        }
    }
}

/// 点。割合は 0〜1。
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframePoint {
    pub offset: f64,
    pub value: PointValue,
    /// この点から次の点までの区間の形。None は頼みの形
    pub easing: Option<EasingFunction>,
}

/// 点の値。
#[derive(Debug, Clone, PartialEq)]
pub enum PointValue {
    Scalar(f64),
    Pair([f64; 2]),
    Quad([f64; 4]),
    /// つながない値（点の時刻で切り替わる）
    Discrete(DynamicValue),
    /// 当てていないときの値
    Default,
}

/// 繰り返しの回数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IterationCount {
    Finite(NonZeroU32),
    Infinite,
}

impl Default for IterationCount {
    /// 1 回
    fn default() -> Self {
        Self::Finite(NonZeroU32::MIN)
    }
}

/// 回と回の間の待ち。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IterationDelay {
    #[default]
    None,
    Fixed(TimeSpan),
    /// 最小から最大までの間で一様に無作為
    Range {
        min: TimeSpan,
        max: TimeSpan,
    },
}

/// 再生の前後で値を当てるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FillMode {
    #[default]
    None,
    Forwards,
    Backwards,
    Both,
}

/// 刻みの答え（`EvaluatedValue::Keyframe` の中身）。
#[derive(Debug, Clone)]
pub enum KeyframeSample {
    /// weight は 0 でない（0 は Unapplied にそろえる）。形の行き過ぎで 0〜1 の外にもなる
    Applied {
        value: SampleValue,
        weight: f64,
    },
    Unapplied,
}

impl PartialEq for KeyframeSample {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Applied {
                    value: a,
                    weight: wa,
                },
                Self::Applied {
                    value: b,
                    weight: wb,
                },
            ) => a == b && wa == wb,
            (Self::Unapplied, Self::Unapplied) => true,
            _ => false,
        }
    }
}

/// 刻みの答えの値。
#[derive(Debug, Clone)]
pub enum SampleValue {
    Scalar(f64),
    Pair([f64; 2]),
    Quad([f64; 4]),
    /// 同じ中身は同じ Rc（等しさは Rc::ptr_eq）
    Discrete(Rc<DynamicValue>),
}

impl PartialEq for SampleValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Scalar(a), Self::Scalar(b)) => a == b,
            (Self::Pair(a), Self::Pair(b)) => a == b,
            (Self::Quad(a), Self::Quad(b)) => a == b,
            (Self::Discrete(a), Self::Discrete(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// キーフレームの頼みを拒む理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyframeRejection {
    /// 割合 0 か割合 1 の点が無い（点が空のときも）
    MissingEdgePoint,
    /// 割合が 0〜1 の外か有限でない
    OffsetOutOfRange,
    /// 点の数・値の範囲に有限でない数
    NotFinite,
    /// 間の範囲の最小が最大より大きい
    IterationDelayInverted,
    /// 値の範囲の下限が上限より大きい
    RangeInverted,
    /// default を除いた点の値の種類が揃わない
    MixedValueKinds,
    /// 文書が Object と定めた変数に数
    NotNumericVariable,
    /// 文書が数と定めた変数につながない値
    NotDiscreteVariable,
    /// 1 回目の始まりか 1 回の時間が時刻の型に収まらない
    TimeOutOfRange,
    /// 回数が無限で、1 回の時間が 100 ms 未満
    TooShortInfiniteLap { lap: TimeSpan },
    /// Never の文書の変化とぶつかった
    NeverInterrupt { group_id: u64 },
}

/// 刻んだ後の、次に値か状態が変わる時刻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextChange {
    EveryFrame,
    At(TimePoint),
    Never,
}

#[cfg(test)]
#[path = "keyframe_types_tests.rs"]
mod tests;

pub(crate) fn default_easing() -> EasingFunction {
    EasingFunction::Css(
        "ease"
            .parse::<CssEasing>()
            .expect("\"ease\" is a valid CSS easing keyword"),
    )
}
