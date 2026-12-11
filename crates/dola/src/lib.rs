//! # Dola — Declarative Orchestration for Live Animation
//!
//! プラグイン間で共有可能なシリアライズ可能アニメーション宣言フォーマット。
//! Windows Animation Manager の概念（変数・トランジション・キーフレーム・ストーリーボード）を
//! プラットフォーム非依存のデータモデルとして再構成する。

#[cfg(windows)]
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
mod builder;
mod compile;
mod css_easing;
pub mod cue;
mod document;
mod easing;
mod error;
pub mod runtime;
mod storyboard;
pub mod time;
mod transition;
mod validate;
mod value;
mod variable;

pub use builder::{DolaDocumentBuilder, StoryboardBuilder};
pub use compile::{
    CompiledSegment, CompiledStoryboard, CompiledTrigger, CompiledVariableTimeline,
    VariableTypeHint, compile_storyboard,
};
pub use css_easing::{CssEasing, CssParseError, CssParseErrorKind};
pub use document::DolaDocument;
pub use easing::{EasingFunction, EasingName, ParametricEasing};
pub use error::DolaError;
pub use storyboard::{
    BetweenKeyframes, InterruptionPolicy, KeyframeNames, KeyframeRef, LoopOffset, LoopOffsetRange,
    Storyboard, StoryboardEntry,
};
#[cfg(windows)]
pub use time::now;
pub use time::{TimeDelta, TimePoint, TimeScale, TimeSpan};
#[cfg(feature = "toml")]
pub use toml::{de::Error as TomlReadError, ser::Error as TomlWriteError};
pub use transition::{TransitionDef, TransitionRef, TransitionValue};
pub use value::DynamicValue;
pub use variable::AnimationVariableDef;
