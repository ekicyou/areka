//! `wait_user_response` の詰め替え・値の検査・待つ時間の丸めの決定論テスト。

use std::time::Duration;

use serde_json::json;

use super::*;
use crate::testkit::obj;

fn args(value: serde_json::Value) -> Args {
    match parse(&obj(value)) {
        ToolCall::WaitUserResponse(args) => args,
        other => panic!("別の呼び出し: {other:?}"),
    }
}

#[test]
fn parse_fills_every_field_and_defaults_when_omitted() {
    assert_eq!(
        args(json!({
            "kinds": ["choice", "move"], "ghost_name": "emo",
            "since_id": 5, "max_count": 3, "wait_ms": 100
        })),
        Args {
            kinds: vec!["choice".into(), "move".into()],
            ghost_name: Some("emo".into()),
            since_id: Some(5),
            max_count: Some(3),
            wait_ms: Some(100),
        }
    );
    assert_eq!(
        args(json!({})),
        Args {
            kinds: vec![],
            ghost_name: None,
            since_id: None,
            max_count: None,
            wait_ms: None
        }
    );
}

#[test]
fn check_values_accepts_every_known_kind_and_zero() {
    let kinds: Vec<&str> = KIND_NAMES.to_vec();
    let ok = json!({ "kinds": kinds, "since_id": 0, "max_count": 0, "wait_ms": 0 });
    assert_eq!(check_values(&obj(ok)), Ok(()));
    assert_eq!(check_values(&obj(json!({ "kinds": [] }))), Ok(()));
}

#[test]
fn unknown_kind_is_rejected_with_the_accepted_names() {
    let err = check_values(&obj(json!({ "kinds": ["choice", "tap"] }))).unwrap_err();
    assert_eq!(
        err,
        "argument kinds items must be one of choice, anchor, click, double_click, wheel, drag, move"
    );
}

#[test]
fn negative_numbers_are_rejected_by_name() {
    for key in ["since_id", "max_count", "wait_ms"] {
        let err = check_values(&obj(json!({ key: -1 }))).unwrap_err();
        assert_eq!(err, format!("argument {key} must not be negative"));
    }
}

#[test]
fn wait_defaults_to_cap_and_clamps_larger_values() {
    let wait = |value| args(value).wait();
    assert_eq!(wait(json!({})), WAIT_CAP);
    assert_eq!(wait(json!({ "wait_ms": 0 })), Duration::ZERO);
    assert_eq!(
        wait(json!({ "wait_ms": 1500 })),
        Duration::from_millis(1500)
    );
    assert_eq!(wait(json!({ "wait_ms": 8000 })), WAIT_CAP);
    assert_eq!(wait(json!({ "wait_ms": 60_000 })), WAIT_CAP);
    assert_eq!(wait(json!({ "wait_ms": i64::MAX })), WAIT_CAP);
}

#[test]
fn cap_is_eight_seconds_and_two_shorter_than_the_reply_wait() {
    assert_eq!(WAIT_CAP, Duration::from_secs(8));
    assert!(WAIT_CAP + Duration::from_secs(2) <= crate::tools::REPLY_WAIT);
}

#[test]
fn description_states_the_required_points() {
    let spec = crate::tools::spec_from_definition(DEFINITION).unwrap();
    let text = spec.description.unwrap();
    for needle in [
        "areka's own tool",
        "since_id",
        "8000",
        "\\q[title,script:]",
        "UTC",
        "get_log uses local time",
        "max_count",
    ] {
        assert!(text.contains(needle), "{needle}: {text}");
    }
    for name in KIND_NAMES {
        assert!(text.contains(name), "{name}: {text}");
    }
    assert!(!SUMMARY_JA.contains(['<', '>', '&']));
}
