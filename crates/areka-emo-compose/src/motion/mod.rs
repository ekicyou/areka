//! キーフレームの動きの台帳と計算。時計は読まず、時刻は呼び手が渡す。

mod issue;
mod layer;
mod ledger;
mod margin;
mod place;
mod playback;
mod sight;
mod span;

pub use issue::{DefId, MotionFault, MotionIssue, Slot, TargetKind};
pub use ledger::{MotionInput, MotionOutput, Presence, ShellMotions};
pub use margin::Margin;
pub use sight::Widths;

#[cfg(test)]
pub(crate) mod test_support;
