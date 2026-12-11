//! イージング定義（EasingFunction, EasingName, ParametricEasing）。
use serde::{Deserialize, Serialize};

use crate::css_easing::{CssEasing, CssParseError};

/// イージング関数（名前付き・パラメトリック・CSS の形）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "EasingRepr", into = "EasingRepr")]
pub enum EasingFunction {
    /// 名前付きイージング（文字列としてシリアライズ）
    Named(EasingName),
    /// パラメトリックイージング（オブジェクトとしてシリアライズ）
    Parametric(ParametricEasing),
    /// CSS の形（CSS の書き方の文字列としてシリアライズ）
    Css(CssEasing),
}

// Tried in order: a snake_case name wins over the CSS keyword of the same spelling.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum EasingRepr {
    Named(EasingName),
    Parametric(ParametricEasing),
    Css(String),
}

impl TryFrom<EasingRepr> for EasingFunction {
    type Error = CssParseError;

    fn try_from(repr: EasingRepr) -> Result<Self, Self::Error> {
        Ok(match repr {
            EasingRepr::Named(name) => Self::Named(name),
            EasingRepr::Parametric(param) => Self::Parametric(param),
            EasingRepr::Css(text) => Self::Css(text.parse()?),
        })
    }
}

impl From<EasingFunction> for EasingRepr {
    fn from(easing: EasingFunction) -> Self {
        match easing {
            EasingFunction::Named(name) => Self::Named(name),
            EasingFunction::Parametric(param) => Self::Parametric(param),
            EasingFunction::Css(css) => Self::Css(css.to_string()),
        }
    }
}

/// 名前付きイージング（interpolation::EaseFunction 準拠 + Linear）
/// Rust バリアント名は PascalCase、シリアライズ形式は snake_case
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EasingName {
    Linear,
    QuadraticIn,
    QuadraticOut,
    QuadraticInOut,
    CubicIn,
    CubicOut,
    CubicInOut,
    QuarticIn,
    QuarticOut,
    QuarticInOut,
    QuinticIn,
    QuinticOut,
    QuinticInOut,
    SineIn,
    SineOut,
    SineInOut,
    CircularIn,
    CircularOut,
    CircularInOut,
    ExponentialIn,
    ExponentialOut,
    ExponentialInOut,
    ElasticIn,
    ElasticOut,
    ElasticInOut,
    BackIn,
    BackOut,
    BackInOut,
    BounceIn,
    BounceOut,
    BounceInOut,
}

/// パラメトリックイージング（内部タグ "type" で判別）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParametricEasing {
    /// 二次ベジェ補間（interpolation::quad_bez 準拠）
    QuadraticBezier { x0: f64, x1: f64, x2: f64 },
    /// 三次ベジェ補間（interpolation::cub_bez 準拠）
    CubicBezier { x0: f64, x1: f64, x2: f64, x3: f64 },
}
