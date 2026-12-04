//! 段の名前の表（`phase_label`）のうち、閉じの返事待ちの 2 つの形を確かめるテスト。

use super::*;
use crate::msg::CloseReason;

#[test]
fn close_pending_label_depends_on_then() {
    assert_eq!(
        phase_label(&Phase::ClosePending { then: None }),
        "ClosePending"
    );
    let then = Some(CloseReason::User { scope: 0 });
    assert_eq!(
        phase_label(&Phase::ClosePending { then }),
        "CloseAllPending"
    );
}
