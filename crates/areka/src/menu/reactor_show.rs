//! 右クリックメニューを WinUI3 で出すか Win32 で出すかの分かれ道。

use areka_reactor::{FoundationState, Outcome, UnavailableReason};

/// Win32 へ逃げた理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FallbackReason {
    Unavailable(UnavailableReason),
    DisplayFailed,
    NoReactorDesk,
}

/// 開く前の道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Route {
    WinUi,
    Win32(FallbackReason),
    Drop,
}

/// 土台の状態から開く前の道を決める（`None` は土台の資源が無い）。
pub(crate) fn route(state: Option<&FoundationState>) -> Route {
    match state {
        None => Route::Win32(FallbackReason::NoReactorDesk),
        Some(FoundationState::Starting | FoundationState::Usable) => Route::WinUi,
        Some(FoundationState::Unavailable(r)) => {
            Route::Win32(FallbackReason::Unavailable(r.clone()))
        }
        Some(FoundationState::Stopped) => Route::Drop,
    }
}

/// 届いた結果の道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OutcomeStep {
    Closed(Option<u32>),
    Fallback(FallbackReason),
    Drop,
}

/// 届いた結果から次の道を決める。
pub(crate) fn outcome_step(outcome: &Outcome) -> OutcomeStep {
    match outcome {
        Outcome::Selected(id) => OutcomeStep::Closed(Some(id.0)),
        Outcome::Dismissed => OutcomeStep::Closed(None),
        Outcome::Failed { .. } => OutcomeStep::Fallback(FallbackReason::DisplayFailed),
        Outcome::Unavailable(r) => OutcomeStep::Fallback(FallbackReason::Unavailable(r.clone())),
        Outcome::Stopped => OutcomeStep::Drop,
    }
}

#[cfg(test)]
#[path = "reactor_show_tests.rs"]
mod reactor_show_tests;
