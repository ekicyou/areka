//! キーフレームの動きの台帳と計算。時計は読まず、時刻は呼び手が渡す。

mod issue;
#[cfg_attr(not(test), expect(dead_code))]
mod layer;
#[cfg_attr(not(test), expect(dead_code))]
mod ledger;
#[cfg_attr(not(test), expect(dead_code))]
mod margin;
#[cfg_attr(not(test), expect(dead_code))]
mod place;
#[cfg_attr(not(test), expect(dead_code))]
mod playback;
#[cfg_attr(not(test), expect(dead_code))]
mod span;

pub use issue::{Acceptance, DefId, MotionFault, MotionIssue, Slot, TargetKind, accepts};
pub use ledger::{MotionInput, ShellMotions};

#[cfg(test)]
pub(crate) mod test_support;
