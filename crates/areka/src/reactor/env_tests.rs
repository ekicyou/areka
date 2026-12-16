//! `reactor::env` の決定論テスト。環境変数そのものには触れない。

use super::*;
use log_capture_kit::capture;
use std::ffi::OsString;

fn trial_of(value: &str) -> Option<TrialSpec> {
    resolve(None, Some(OsString::from(value).as_os_str())).trial
}

#[test]
fn unset_and_empty_mean_no_request() {
    for value in [None, Some(""), Some("  ")] {
        let os = value.map(OsString::from);
        let (env, events) = capture(|| resolve(os.as_deref(), os.as_deref()));
        assert_eq!(env.runtime_check, RuntimeCheck::Os, "{value:?}");
        assert_eq!(env.trial, None, "{value:?}");
        assert!(events.is_empty(), "{value:?}: {events:?}");
    }
}

#[test]
fn runtime_absent_pretends_the_runtime_is_missing() {
    let os = OsString::from("absent");
    let (env, events) = capture(|| resolve(Some(&os), None));
    assert_eq!(env.runtime_check, RuntimeCheck::PretendAbsent);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, tracing::Level::INFO);
    assert_eq!(events[0].field_str("event"), Some("reactor_env"));
}

#[test]
fn unreadable_runtime_value_warns_once_and_is_ignored() {
    let os = OsString::from("present");
    let (env, events) = capture(|| resolve(Some(&os), None));
    assert_eq!(env.runtime_check, RuntimeCheck::Os);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, tracing::Level::WARN);
    assert_eq!(events[0].field_str("event"), Some("reactor_env"));
}

#[test]
fn the_four_scenarios_are_read_with_their_point() {
    for (text, scenario) in [
        ("cycle:10,20", TrialScenario::Cycle),
        ("block:10,20", TrialScenario::Block),
        ("pick:10,20", TrialScenario::Pick),
        ("probe:10,20", TrialScenario::Probe),
    ] {
        let os = OsString::from(text);
        let (env, events) = capture(|| resolve(None, Some(&os)));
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
fn negative_coordinates_and_surrounding_spaces_are_accepted() {
    assert_eq!(
        trial_of(" cycle:-1920,-5 ").map(|t| t.point),
        Some(ScreenPoint { x: -1920, y: -5 })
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
    ] {
        let os = OsString::from(text);
        let (env, events) = capture(|| resolve(None, Some(&os)));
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
    let (env, events) = capture(|| resolve(Some(&bad), Some(&bad)));
    assert_eq!(env.runtime_check, RuntimeCheck::Os);
    assert_eq!(env.trial, None);
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|e| e.level == tracing::Level::WARN));
}

#[test]
fn tray_is_read_with_its_delay_and_whether_to_open() {
    for (text, open) in [("tray:1500,open", true), (" tray: 0 , release ", false)] {
        let os = OsString::from(text);
        let (env, events) = capture(|| resolve(None, Some(&os)));
        let delay = if open { 1500 } else { 0 };
        assert_eq!(
            env.tray,
            Some(TrayTrialSpec {
                delay: Duration::from_millis(delay),
                open
            }),
            "{text}"
        );
        assert_eq!(env.trial, None, "{text}");
        assert_eq!(events.len(), 1, "{text}");
        assert_eq!(events[0].level, tracing::Level::INFO, "{text}");
    }
}

#[test]
fn unreadable_tray_values_warn_once_and_are_ignored() {
    for text in [
        "tray",
        "tray:1500",
        "tray:a,open",
        "tray:-1,open",
        "tray:1,close",
    ] {
        let os = OsString::from(text);
        let (env, events) = capture(|| resolve(None, Some(&os)));
        assert_eq!((env.trial, env.tray), (None, None), "{text}");
        assert_eq!(events.len(), 1, "{text}");
        assert_eq!(events[0].level, tracing::Level::WARN, "{text}");
    }
}

#[test]
fn the_menu_scenarios_leave_the_tray_unset() {
    assert_eq!(
        resolve(None, Some(OsString::from("cycle:1,2").as_os_str())).tray,
        None
    );
}
