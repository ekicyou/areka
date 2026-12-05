//! `OnCloseAll` の組み立てのテスト。

use super::*;
use crate::msg::EventId;

fn parts(call: ShioriCall) -> (bool, EventId, Vec<String>) {
    match call {
        ShioriCall::Get { id, references, .. } => (true, id, references),
        ShioriCall::Notify { id, references, .. } => (false, id, references),
    }
}

fn refs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn get_carries_user_scope_in_ref1_and_ref2_for_both_value_kinds() {
    for (reason, scope) in [
        (CloseReason::UserAll { scope: 1 }, "1"),
        (CloseReason::User { scope: 1 }, "1"),
        (CloseReason::UserAll { scope: 2 }, "2"),
        (CloseReason::User { scope: 2 }, "2"),
    ] {
        let (is_get, id, r) = parts(on_close_all(reason, &ExecutionSnapshot::INACTIVE));
        assert!(is_get);
        assert_eq!(id, EventId::Static("OnCloseAll"));
        assert_eq!(r, refs(&["user", scope, scope]));
    }
}

#[test]
fn get_for_system_has_ref0_only() {
    let (_, _, r) = parts(on_close_all(
        CloseReason::SystemAll,
        &ExecutionSnapshot::INACTIVE,
    ));
    assert_eq!(r, refs(&["system"]));
}

#[test]
fn notify_has_ref0_only_even_for_user() {
    let (is_get, id, r) = parts(on_close_all_notify(
        CloseReason::UserAll { scope: 2 },
        &ExecutionSnapshot::INACTIVE,
    ));
    assert!(!is_get);
    assert_eq!(id, EventId::Static("OnCloseAll"));
    assert_eq!(r, refs(&["user"]));
}

#[test]
fn on_close_all_is_in_the_allowed_set() {
    assert!(super::super::events::is_allowed_event_id("OnCloseAll"));
}
