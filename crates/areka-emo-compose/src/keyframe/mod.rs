//! キーフレームアニメーションの定義と参照を値にする（公開の口）。

mod applied;
mod definition;
mod fold;
mod issue;
mod number;
mod play;
mod stack;
mod table;
mod values;

pub use applied::{
    AppliedKeyframe, CopiedBraces, CopiedFrom, KeyframeReading, KeyframeSource, TargetKeyframes,
};
pub use definition::{Composition, KeyframeDef, KeyframePoint};
pub use fold::{
    AnimationKeyframes, ElementKey, ElementKeyframes, NamedTarget, ShellKeyframes, SurfaceKeyframes,
};
pub(crate) use fold::{BlockRef, KeyframeFold};
pub use issue::{IssueSurfaces, KeyframeFault, KeyframeIssue, UnusableReason};
pub use number::{
    Unreadable, read_delay, read_easing, read_fill_mode, read_iteration_count,
    read_iteration_delay, read_rate, read_time,
};
pub use play::{PlayOptions, read_play_options, read_transform_origin};
pub use stack::stack;
pub use table::{Expansion, KeyframeBody, KeyframeEntry, KeyframeOrigin, KeyframeTable};
pub use values::{
    Axes, KeyframeTarget, KeyframeValue, Length, LengthUnit, TargetFault, read_length, read_target,
    read_value,
};

#[cfg(test)]
#[path = "keyframe_grammar_tests.rs"]
mod grammar_tests;
