//! `reactor::env` の決定論テスト。環境変数そのものには触れない。

use super::*;
use log_capture_kit::capture;
use std::ffi::OsString;

fn trial_of(value: &str) -> Option<TrialSpec> {
    resolve(None, Some(OsString::from(value).as_os_str()), false).trial
}

#[test]
fn unset_and_empty_mean_no_request() {
    for value in [None, Some(""), Some("  ")] {
        let os = value.map(OsString::from);
        let (env, events) = capture(|| resolve(os.as_deref(), os.as_deref(), false));
        assert_eq!(env.runtime_check, RuntimeCheck::Os, "{value:?}");
        assert_eq!(env.trial, None, "{value:?}");
        assert!(events.is_empty(), "{value:?}: {events:?}");
    }
}

#[test]
fn runtime_absent_pretends_the_runtime_is_missing() {
    let os = OsString::from("absent");
    let (env, events) = capture(|| resolve(Some(&os), None, false));
    assert_eq!(env.runtime_check, RuntimeCheck::PretendAbsent);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, tracing::Level::INFO);
    assert_eq!(events[0].field_str("event"), Some("reactor_env"));
}

#[test]
fn unreadable_runtime_value_warns_once_and_is_ignored() {
    let os = OsString::from("present");
    let (env, events) = capture(|| resolve(Some(&os), None, false));
    assert_eq!(env.runtime_check, RuntimeCheck::Os);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, tracing::Level::WARN);
    assert_eq!(events[0].field_str("event"), Some("reactor_env"));
}

#[test]
fn each_scenario_is_read_with_its_point() {
    for (text, scenario) in [
        ("cycle:10,20", TrialScenario::Cycle),
        ("block:10,20", TrialScenario::Block),
        ("pick:10,20", TrialScenario::Pick),
        ("probe:10,20", TrialScenario::Probe),
        ("info:10,20", TrialScenario::Info),
        ("readme:10,20", TrialScenario::Readme),
        ("settings:10,20", TrialScenario::Settings),
        ("tooltip:10,20", TrialScenario::Tooltip),
        ("tooltip-cycle:10,20", TrialScenario::TooltipCycle),
    ] {
        let os = OsString::from(text);
        let (env, events) = capture(|| resolve(None, Some(&os), false));
        assert_eq!(
            env.trial,
            Some(TrialSpec {
                scenario,
                point: ScreenPoint { x: 10, y: 20 }
            }),
            "{text}"
        );
        assert_eq!(events.len(), 1, "{text}");
        assert_eq!(events[0].level, tracing::Level::INFO, "{text}");
    }
}

#[test]
fn info_is_read_with_the_zero_point() {
    assert_eq!(
        trial_of("info:0,0"),
        Some(TrialSpec {
            scenario: TrialScenario::Info,
            point: ScreenPoint { x: 0, y: 0 }
        })
    );
}

#[test]
fn readme_is_read_with_the_zero_point() {
    assert_eq!(
        trial_of("readme:0,0"),
        Some(TrialSpec {
            scenario: TrialScenario::Readme,
            point: ScreenPoint { x: 0, y: 0 }
        })
    );
}

#[test]
fn negative_coordinates_and_surrounding_spaces_are_accepted() {
    assert_eq!(
        trial_of(" cycle:-1920,-5 ").map(|t| t.point),
        Some(ScreenPoint { x: -1920, y: -5 })
    );
    assert_eq!(
        trial_of("tooltip:-1707, 130").map(|t| t.point),
        Some(ScreenPoint { x: -1707, y: 130 })
    );
}

#[test]
fn unreadable_trial_values_warn_once_and_are_ignored() {
    for text in [
        "cycle",
        "cycle:",
        "cycle:1",
        "cycle:1,",
        "cycle:a,2",
        "cycle:1,2,3",
        "walk:1,2",
        ":1,2",
        "Cycle:1,2",
        "tooltip",
        "tooltip_cycle:1,2",
    ] {
        let os = OsString::from(text);
        let (env, events) = capture(|| resolve(None, Some(&os), false));
        assert_eq!(env.trial, None, "{text}");
        assert_eq!(events.len(), 1, "{text}");
        assert_eq!(events[0].level, tracing::Level::WARN, "{text}");
    }
}

#[cfg(windows)]
#[test]
fn non_utf8_values_warn_once_and_are_ignored() {
    use std::os::windows::ffi::OsStringExt;
    let bad = OsString::from_wide(&[0x61, 0xD800]);
    let (env, events) = capture(|| resolve(Some(&bad), Some(&bad), false));
    assert_eq!(env.runtime_check, RuntimeCheck::Os);
    assert_eq!(env.trial, None);
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|e| e.level == tracing::Level::WARN));
}

#[test]
fn a_packaged_run_skips_the_runtime_check_unless_absence_is_pretended() {
    for (value, msix, expected, records) in [
        (None, true, RuntimeCheck::SkipPackaged, 0),
        (Some(""), true, RuntimeCheck::SkipPackaged, 0),
        (Some("present"), true, RuntimeCheck::SkipPackaged, 1),
        (Some("absent"), true, RuntimeCheck::PretendAbsent, 1),
        (None, false, RuntimeCheck::Os, 0),
        (Some("present"), false, RuntimeCheck::Os, 1),
        (Some("absent"), false, RuntimeCheck::PretendAbsent, 1),
    ] {
        let os = value.map(OsString::from);
        let (env, events) = capture(|| resolve(os.as_deref(), None, msix));
        assert_eq!(env.runtime_check, expected, "{value:?} msix={msix}");
        assert_eq!(events.len(), records, "{value:?} msix={msix}: {events:?}");
    }
}
