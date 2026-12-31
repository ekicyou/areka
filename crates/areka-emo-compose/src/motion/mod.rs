//! キーフレームの動きの台帳と計算。時計は読まず、時刻は呼び手が渡す。

mod issue;
mod layer;
mod ledger;
mod margin;
mod place;
mod playback;
mod span;

pub use issue::{
    Acceptance, DefId, MotionFault, MotionIssue, Slot, TargetKind, accepts, rejection_reason,
};

#[cfg(test)]
pub(crate) mod test_support;
