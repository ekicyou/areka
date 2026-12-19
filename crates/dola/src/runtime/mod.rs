//! # Dola Runtime Engine
//!
//! 指示書の受信から購読者への差分配信までを行うリアクティブ・アニメーション・ランタイム。

mod conflict_resolver;
mod facade;
mod instance_manager;
mod instance_state;
mod interpolator;
mod keyframe_types;
mod loop_controller;
mod subscription_manager;
mod timeline_manager;
mod types;

pub use facade::DolaRuntime;
pub use keyframe_types::{
    FillMode, IterationCount, IterationDelay, KeyframePoint, KeyframeRejection, KeyframeRequest,
    KeyframeSample, NextChange, PointValue, SampleValue,
};
pub use types::{
    DirectRejection, DirectRequest, DirectTarget, EvaluatedValue, RuntimeError, StartResult,
    TriggerResult, UpdateResult,
};
