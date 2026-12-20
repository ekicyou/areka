//! 故障へ進む前の終わり方の決め（保つ・閉じる途中の手伝いの死で閉じる・故障）と、その記録。

use super::{Phase, State, phase_label};
use crate::msg::{KanadeConfig, ShioriFault};

/// 閉じる途中か（終了の要求を控えているか、閉鎖を受け付けた後の相か）。
pub(super) fn is_closing(state: &State) -> bool {
    state.pending_close.is_some()
        || matches!(
            state.phase,
            Phase::ClosePending { .. } | Phase::CloseTalkWait { .. }
        )
}

/// 故障の知らせを受けたときの終わり方。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Keep,
    CloseByHelperExit,
    Fault,
}

/// 故障の知らせを受けたときの終わり方を、今の状態から決める。
pub(super) fn verdict(state: &State) -> Verdict {
    if matches!(state.phase, Phase::Unloading { .. } | Phase::Stopped) {
        Verdict::Keep
    } else if is_closing(state) && state.helper_gone {
        Verdict::CloseByHelperExit
    } else {
        Verdict::Fault
    }
}

/// 決めた終わり方の記録（判定の前の状態で書く。故障の記録は入口の `error` が受け持つ）。
pub(super) fn record(state: &State, verdict: &Verdict, fault: &ShioriFault, config: &KanadeConfig) {
    match verdict {
        Verdict::Keep => {
            let kept = match &state.phase {
                Phase::Unloading { cause } => cause.label(),
                _ => "stopped",
            };
            tracing::info!(target: "kanade", event = "fault_after_decided", kept, kind = ?fault.kind, reason = %fault.reason, "終わり方が決まった後の失敗の知らせ——決めた終わり方を保つ");
        }
        Verdict::CloseByHelperExit => {
            tracing::info!(target: "kanade", event = "close_helper_exited", ghost = %config.ghost_name, phase = phase_label(&state.phase), pending_close = state.pending_close.is_some(), kind = ?fault.kind, reason = %fault.reason, treated_as_close = true, "閉じる途中で手伝いのプロセスが終わった——閉鎖として止める");
        }
        Verdict::Fault => {}
    }
}

#[cfg(test)]
#[path = "helper_exit_tests.rs"]
mod tests;
