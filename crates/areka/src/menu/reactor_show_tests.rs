//! 開く前の道と届いた結果の道（純粋な関数）の決定論テスト。

use areka_reactor::{
    FoundationState, ItemId, Outcome, RuntimeVersion, StartFailure, UnavailableReason,
};

use super::*;

#[test]
fn route_without_desk_falls_back_to_win32() {
    assert_eq!(route(None), Route::Win32(FallbackReason::NoReactorDesk));
}

#[test]
fn route_starting_goes_winui() {
    assert_eq!(route(Some(&FoundationState::Starting)), Route::WinUi);
}

#[test]
fn route_usable_goes_winui() {
    assert_eq!(route(Some(&FoundationState::Usable)), Route::WinUi);
}

#[test]
fn route_unavailable_carries_each_reason() {
    let reasons = [
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 2, 3, 4]),
        },
        UnavailableReason::StartFailed(StartFailure::RuntimeCheckFailed),
        UnavailableReason::EndedWhileRunning,
    ];
    for r in reasons {
        assert_eq!(
            route(Some(&FoundationState::Unavailable(r.clone()))),
            Route::Win32(FallbackReason::Unavailable(r))
        );
    }
}

#[test]
fn route_stopped_drops() {
    assert_eq!(route(Some(&FoundationState::Stopped)), Route::Drop);
}

#[test]
fn outcome_selected_closes_with_id() {
    assert_eq!(
        outcome_step(&Outcome::Selected(ItemId(7))),
        OutcomeStep::Closed(Some(7))
    );
}

#[test]
fn outcome_dismissed_closes_without_id() {
    assert_eq!(outcome_step(&Outcome::Dismissed), OutcomeStep::Closed(None));
}

#[test]
fn outcome_failed_falls_back_as_display_failed() {
    assert_eq!(
        outcome_step(&Outcome::Failed { detail: "x".into() }),
        OutcomeStep::Fallback(FallbackReason::DisplayFailed)
    );
}

#[test]
fn outcome_unavailable_falls_back_with_reason() {
    assert_eq!(
        outcome_step(&Outcome::Unavailable(UnavailableReason::RuntimeMissing)),
        OutcomeStep::Fallback(FallbackReason::Unavailable(
            UnavailableReason::RuntimeMissing
        ))
    );
}

#[test]
fn outcome_stopped_drops() {
    assert_eq!(outcome_step(&Outcome::Stopped), OutcomeStep::Drop);
}
