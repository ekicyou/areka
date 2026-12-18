use super::*;
use areka_reactor::{RuntimeVersion, StartFailure};
use log_capture_kit::capture;
use tracing::Level;

#[test]
fn starting_and_usable_open_the_window() {
    assert_eq!(
        decide(Some(&FoundationState::Starting)),
        VersionInfoStep::Show
    );
    assert_eq!(
        decide(Some(&FoundationState::Usable)),
        VersionInfoStep::Show
    );
}

#[test]
fn missing_or_old_runtime_opens_the_runtime_guide() {
    for reason in [
        UnavailableReason::RuntimeMissing,
        UnavailableReason::RuntimeTooOld {
            found: RuntimeVersion([1, 5, 0, 0]),
        },
    ] {
        let state = FoundationState::Unavailable(reason.clone());
        assert_eq!(decide(Some(&state)), VersionInfoStep::Guide(reason));
    }
}

#[test]
fn start_failure_and_ended_run_only_record() {
    for reason in [
        UnavailableReason::StartFailed(StartFailure::NotificationAreaMissing),
        UnavailableReason::EndedWhileRunning,
    ] {
        let state = FoundationState::Unavailable(reason.clone());
        assert_eq!(
            decide(Some(&state)),
            VersionInfoStep::Skip(SkipReason::Unavailable(reason))
        );
    }
}

#[test]
fn stopped_and_missing_desk_only_record() {
    assert_eq!(
        decide(Some(&FoundationState::Stopped)),
        VersionInfoStep::Skip(SkipReason::Stopped)
    );
    assert_eq!(
        decide(None),
        VersionInfoStep::Skip(SkipReason::NoReactorDesk)
    );
}

#[test]
fn choosing_without_the_reactor_desk_warns_and_opens_nothing() {
    let mut world = World::new();
    let ((), events) = capture(|| show_version_info(&mut world));
    let requested: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("version_info_requested"))
        .collect();
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].level, Level::INFO);
    let skipped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("version_info_unavailable"))
        .collect();
    assert_eq!(skipped.len(), 1, "{events:?}");
    assert_eq!(skipped[0].level, Level::WARN);
    assert_eq!(skipped[0].field("reason"), Some("NoReactorDesk"));
}
