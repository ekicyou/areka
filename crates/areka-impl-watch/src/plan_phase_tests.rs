//! `plan::turns` の段のテスト: 候補の段（予約の段・停止の段）と、候補を待たせている相手。
//! 支えは親の `plan_test_support.rs` を読むだけ。

use super::super::test_support::{
    ask_to_stop, hold_load, hold_merge, hold_test, queue_load, queue_request, state_with, stop_for,
};
use super::{Blockers, LoadPhase, blockers, load_phase};
use crate::state::{DeskSet, State};
use crate::test_support::T0;

/// 段と候補の識別。
fn phase(state: &State) -> Option<(&str, LoadPhase)> {
    load_phase(state).map(|(request, phase)| (request.id.as_str(), phase))
}

fn blockers_of<'a>(state: &'a State, id: &str) -> Blockers<'a> {
    let request = state
        .requests
        .iter()
        .find(|r| r.id == id)
        .expect("並んでいる");
    blockers(state, request)
}

#[test]
fn no_load_request_has_no_phase() {
    let mut state = state_with(&["a", "b"]);
    assert_eq!(phase(&state), None);
    queue_request(&mut state, "a", DeskSet::Test, T0);
    assert_eq!(phase(&state), None);
}

#[test]
fn a_sole_holder_leaves_the_waiting_load_request_without_a_phase() {
    let mut state = state_with(&["a", "b"]);
    hold_load(&mut state, "a", &[]);
    queue_load(&mut state, "b", T0);
    assert_eq!(phase(&state), None);
}

#[test]
fn a_load_request_nobody_stops_for_is_reserved() {
    let mut state = state_with(&["a", "b", "c"]);
    queue_load(&mut state, "a", T0);
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
}

#[test]
fn a_stop_request_or_a_stop_for_the_candidate_is_the_stop_phase() {
    for stop in [ask_to_stop, stop_for] {
        let mut state = state_with(&["a", "b", "c"]);
        queue_load(&mut state, "a", T0);
        stop(&mut state, "b", "a");
        assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));
    }
}

#[test]
fn a_stop_for_someone_else_keeps_the_candidate_reserved() {
    let mut state = state_with(&["a", "b", "c"]);
    queue_load(&mut state, "a", T0);
    stop_for(&mut state, "b", "x");
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
}

#[test]
fn the_candidate_stopped_for_itself_is_still_reserved() {
    let mut state = state_with(&["a", "b"]);
    queue_load(&mut state, "a", T0);
    stop_for(&mut state, "a", "a");
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
}

#[test]
fn a_working_participant_with_a_leftover_reason_does_not_make_the_stop_phase() {
    let mut state = state_with(&["a", "b"]);
    queue_load(&mut state, "a", T0);
    ask_to_stop(&mut state, "b", "a");
    state.participants.get_mut("b").expect("居る").status =
        crate::state::ParticipantStatus::Working;
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
}

#[test]
fn only_the_earliest_load_request_is_the_candidate() {
    let mut state = state_with(&["a", "b", "c"]);
    queue_load(&mut state, "b", T0 + 5);
    queue_request(&mut state, "c", DeskSet::Sole, T0 + 1);
    queue_load(&mut state, "a", T0 + 1);
    stop_for(&mut state, "a", "b");
    assert_eq!(phase(&state), Some(("c", LoadPhase::Reserved)));
}

#[test]
fn the_candidate_waits_for_the_test_holder_and_the_merge_holders_in_repo_order() {
    let mut state = state_with(&["a", "t", "m1", "m2"]);
    queue_load(&mut state, "a", T0);
    hold_test(&mut state, "t");
    hold_merge(&mut state, "pasta", "m2");
    hold_merge(&mut state, "areka", "m1");
    state.merge.entry("empty".to_owned()).or_default();
    let got = blockers_of(&state, "a");
    assert_eq!(
        got,
        Blockers {
            test: Some("t"),
            merges: vec![("areka", "m1"), ("pasta", "m2")],
        }
    );
    assert!(!got.is_clear());
}

#[test]
fn a_sole_only_load_request_does_not_wait_for_the_test_desk() {
    let mut state = state_with(&["a", "t"]);
    queue_request(&mut state, "a", DeskSet::Sole, T0);
    hold_test(&mut state, "t");
    let got = blockers_of(&state, "a");
    assert_eq!(
        got,
        Blockers {
            test: None,
            merges: Vec::new(),
        }
    );
    assert!(got.is_clear());
}

#[test]
fn nothing_held_is_clear() {
    let mut state = state_with(&["a"]);
    queue_load(&mut state, "a", T0);
    assert!(blockers_of(&state, "a").is_clear());
}
