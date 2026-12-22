//! `plan::turns` の段のテスト: 候補の段（予約の段・停止の段）と、候補を待たせている相手。
//! 支えは親の `plan_test_support.rs` を読むだけ。

use super::super::test_support::{
    FakePresence, PID, REPO, ask_to_stop, cancel, desk_requested, give_back, granted, hold_load,
    hold_merge, hold_test, joined, leave, load_done, load_test, merged, queue_load, queue_merge,
    queue_request, queue_stop_waiting, request, resumed, returned, run, state_with, stop_for,
    stop_phase_started, stop_reported, stopped, test_freed, watch, watch_registered,
};
use super::{Blockers, LoadPhase, blockers, load_phase, replan};
use crate::plan::{Command, Event, Verdict, apply};
use crate::state::{DeskSet, ParticipantStatus, State};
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
    let (_, phase) = load_phase(state).expect("候補が居る");
    blockers(state, request, phase)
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
fn a_reserved_load_request_waits_for_the_test_holder_and_not_for_the_merge_holders() {
    let mut state = state_with(&["a", "t", "m"]);
    queue_load(&mut state, "a", T0);
    hold_test(&mut state, "t");
    hold_merge(&mut state, "areka", "m");
    let got = blockers_of(&state, "a");
    assert_eq!(
        got,
        Blockers {
            test: Some("t"),
            participants: Vec::new(),
            merges: Vec::new(),
        }
    );
    assert!(!got.is_clear());
}

#[test]
fn a_sole_only_load_request_waits_for_the_merge_holders_in_repo_order_and_not_for_the_test_desk() {
    let mut state = state_with(&["a", "t", "m1", "m2"]);
    queue_request(&mut state, "a", DeskSet::Sole, T0);
    hold_test(&mut state, "t");
    assert!(blockers_of(&state, "a").is_clear());

    hold_merge(&mut state, "pasta", "m2");
    hold_merge(&mut state, "areka", "m1");
    state.merge.entry("empty".to_owned()).or_default();
    let got = blockers_of(&state, "a");
    assert_eq!(
        got,
        Blockers {
            test: None,
            participants: Vec::new(),
            merges: vec![("areka", "m1"), ("pasta", "m2")],
        }
    );
    assert!(!got.is_clear());
}

#[test]
fn nothing_held_is_clear() {
    let mut state = state_with(&["a"]);
    queue_load(&mut state, "a", T0);
    assert!(blockers_of(&state, "a").is_clear());
}

fn stop_requested(id: &str, by: &str) -> Event {
    Event::StopRequested {
        id: id.to_owned(),
        by: by.to_owned(),
    }
}

fn status(state: &State, id: &str) -> ParticipantStatus {
    state.participants[id].status
}

fn stop_reason_of<'a>(state: &'a State, id: &str) -> Option<&'a str> {
    let reason = state.participants[id].stop_reason.as_ref();
    reason.map(|reason| reason.by.as_str())
}

fn holders(state: &State) -> (Option<&str>, Option<&str>) {
    (
        state.test.as_ref().map(|holder| holder.id.as_str()),
        state.sole.as_ref().map(|holder| holder.id.as_str()),
    )
}

fn waiting(state: &State) -> Vec<&str> {
    state.requests.iter().map(|r| r.id.as_str()).collect()
}

fn count(events: &[Event], wanted: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|event| wanted(event)).count()
}

fn no_stop_events(events: &[Event]) -> bool {
    count(events, |event| {
        matches!(
            event,
            Event::StopPhaseStarted { .. } | Event::StopRequested { .. }
        )
    }) == 0
}

fn no_merge_turn(events: &[Event]) -> bool {
    count(events, |event| matches!(event, Event::MergeGranted { .. })) == 0
}

fn assert_nobody_asked(state: &State, label: &str) {
    for (id, participant) in &state.participants {
        assert_eq!(
            participant.status,
            ParticipantStatus::Working,
            "{label} {id}"
        );
        assert_eq!(participant.stop_reason, None, "{label} {id}");
    }
}

fn assert_fixed_point(state: &State, label: &str) {
    let mut again = state.clone();
    let mut events = Vec::new();
    replan(&mut again, T0 + 100, &mut events);
    assert_eq!(&again, state, "{label}");
    assert!(events.is_empty(), "{label}: {events:?}");
}

#[test]
fn a_load_request_behind_a_busy_test_desk_asks_nobody_to_stop() {
    let mut state = state_with(&["a", "b", "t"]);
    hold_test(&mut state, "t");

    let got = run(&mut state, &load_test("a"), Some("a"), T0 + 5);

    assert!(got.changed);
    assert_eq!(got.events, [desk_requested("a", DeskSet::TestSole)]);
    assert_nobody_asked(&state, "busy test desk");
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
    assert_fixed_point(&state, "busy test desk");
}

#[test]
fn a_load_request_behind_a_merge_holder_on_the_test_desk_asks_nobody_to_stop() {
    let mut state = state_with(&["a", "m", "w", "s"]);
    hold_merge(&mut state, REPO, "m");
    hold_test(&mut state, "m");
    queue_merge(&mut state, REPO, "w", T0 + 1);

    let got = run(&mut state, &load_test("a"), Some("a"), T0 + 5);

    assert_eq!(got.events, [desk_requested("a", DeskSet::TestSole)]);
    assert_nobody_asked(&state, "merge holder");
    assert!(no_merge_turn(&got.events));
    assert_eq!(
        state.merge[REPO].holder.as_ref().map(|h| h.id.as_str()),
        Some("m")
    );
    assert_eq!(state.merge[REPO].queue[0].id, "w");
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
    assert_fixed_point(&state, "merge holder");
}

#[test]
fn a_participant_who_joins_during_the_reserved_phase_is_not_asked_to_stop() {
    let mut reserved = state_with(&["a", "t"]);
    hold_test(&mut reserved, "t");
    queue_load(&mut reserved, "a", T0 + 1);
    let mut stopping = state_with(&["a", "b"]);
    queue_stop_waiting(&mut stopping, "a", T0 + 1);
    ask_to_stop(&mut stopping, "b", "a");

    let got = run(
        &mut reserved,
        &watch("d", None, REPO, PID),
        Some("d"),
        T0 + 9,
    );
    assert_eq!(got.events, [joined("d"), watch_registered("d")]);
    assert_eq!(status(&reserved, "d"), ParticipantStatus::Working);
    assert_eq!(stop_reason_of(&reserved, "d"), None);
    assert_fixed_point(&reserved, "reserved join");

    let got = run(
        &mut stopping,
        &watch("d", None, REPO, PID),
        Some("d"),
        T0 + 9,
    );
    let events = [joined("d"), watch_registered("d"), stop_requested("d", "a")];
    assert_eq!(got.events, events);
    assert_eq!(status(&stopping, "d"), ParticipantStatus::StopRequested);
    assert_fixed_point(&stopping, "stopping join");
}

#[test]
fn only_the_earliest_load_request_moves_on() {
    let mut state = state_with(&["a", "b", "c", "t"]);
    hold_test(&mut state, "t");
    queue_load(&mut state, "a", T0 + 1);
    queue_load(&mut state, "b", T0 + 2);

    let got = run(&mut state, &give_back("t", None), Some("t"), T0 + 5);

    let started = |event: &Event| matches!(event, Event::StopPhaseStarted { .. });
    assert_eq!(count(&got.events, started), 1, "{:?}", got.events);
    assert!(got.events.contains(&stop_phase_started("a")));
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));
    assert_eq!(holders(&state), (Some("a"), None));
    assert_eq!(stop_reason_of(&state, "c"), Some("a"));
    assert_eq!(status(&state, "b"), ParticipantStatus::Working);
    assert_eq!(waiting(&state), ["a", "b"]);
    assert_fixed_point(&state, "second load request");
}

/// c を待たせている最後の相手 b（負荷テストなら排他テストの机の持ち主、ひとり占めだけの申し込み
/// ならマージの机の持ち主）が外れる呼び出し。
fn clearing_cases() -> Vec<(&'static str, State, Command, FakePresence, &'static str)> {
    let base = |desks| {
        let mut state = state_with(&["c", "s", "b"]);
        queue_request(&mut state, "c", desks, T0 + 1);
        state
    };
    let with_test = || {
        let mut state = base(DeskSet::TestSole);
        hold_test(&mut state, "b");
        state
    };
    let present = FakePresence::all_present;
    let mut cases = vec![
        ("return", with_test(), give_back("b", None), present(), "s"),
        ("cancel", with_test(), cancel("b"), present(), "s"),
        ("leave", with_test(), leave("b"), present(), "s"),
    ];
    let mut merging = base(DeskSet::Sole);
    hold_merge(&mut merging, REPO, "b");
    cases.push(("merged", merging, merged("b"), present(), "s"));
    cases.push((
        "reclaim",
        with_test(),
        Command::Tick,
        FakePresence::all_present().absent("b", crate::state::WaitKind::Watch),
        "s",
    ));
    let mut other_repo = base(DeskSet::Sole);
    other_repo.participants.get_mut("b").expect("居る").repo = "other".to_owned();
    hold_merge(&mut other_repo, "other", "b");
    let clear = Command::ClearRepo {
        repo: "other".to_owned(),
    };
    cases.push(("clear repo", other_repo, clear, present(), "s"));
    let mut fresh = state_with(&["c", "s"]);
    fresh.participants.get_mut("c").expect("居る").since = T0;
    cases.push(("request", fresh, load_test("c"), present(), "s"));
    // 古い決まりで書かれた状態: テストの机を持つ参加者に、前の持ち主のために出た停止要請が残っている。
    let mut old = with_test();
    ask_to_stop(&mut old, "b", "gone");
    cases.push(("stopped", old, stopped("b"), present(), "s"));
    cases
}

#[test]
fn the_stop_requests_go_out_in_the_call_that_clears_the_last_blocker() {
    for (label, mut state, cmd, presence, asked) in clearing_cases() {
        if let Some((_, phase)) = self::phase(&state) {
            assert_eq!(phase, LoadPhase::Reserved, "{label}: before");
        }
        if label != "request" {
            assert!(!blockers_of(&state, "c").is_clear(), "{label}: before");
        }
        assert!(
            state
                .participants
                .values()
                .all(|p| p.status == ParticipantStatus::Working || label == "stopped"),
            "{label}: before"
        );

        let sole_only = state.requests.iter().any(|r| !r.desks.has_test());

        let got = apply(&mut state, &cmd, Some("c"), T0 + 9, &presence);

        let at = |wanted: Event| got.events.iter().position(|event| *event == wanted);
        let started = at(stop_phase_started("c"));
        let took = at(granted("c", DeskSet::Test, &[]));
        let asking = at(stop_requested(asked, "c"));
        assert!(started.is_some(), "{label}: {:?}", got.events);
        assert!(started < asking, "{label}: {:?}", got.events);
        // 負荷テストは、停止の段へ進んでから停止要請が出るまでの間に、排他テストの机を取る。
        if sole_only {
            assert_eq!(took, None, "{label}: {:?}", got.events);
        } else {
            assert!(started < took && took < asking, "{label}: {:?}", got.events);
        }
        assert_eq!(
            status(&state, asked),
            ParticipantStatus::StopRequested,
            "{label}"
        );
        assert_eq!(stop_reason_of(&state, asked), Some("c"), "{label}");
        assert_eq!(phase(&state), Some(("c", LoadPhase::Stopping)), "{label}");
        assert_fixed_point(&state, label);
    }
}

#[test]
fn a_sole_only_load_request_asks_the_test_holder_and_is_granted_when_all_stop() {
    let mut state = state_with(&["a", "t", "x"]);
    hold_test(&mut state, "t");

    let got = run(&mut state, &request("a", DeskSet::Sole), Some("a"), T0 + 1);

    let events = [
        desk_requested("a", DeskSet::Sole),
        stop_phase_started("a"),
        stop_requested("t", "a"),
        stop_requested("x", "a"),
    ];
    assert_eq!(got.events, events);
    assert_fixed_point(&state, "asked");

    let got = run(&mut state, &stopped("t"), Some("t"), T0 + 2);
    assert_eq!(got.events, [stop_reported("t"), test_freed("t", "stopped")]);
    let got = run(&mut state, &stopped("x"), Some("x"), T0 + 3);
    let events = [stop_reported("x"), granted("a", DeskSet::Sole, &["t", "x"])];
    assert_eq!(got.events, events);
    assert_eq!(holders(&state), (None, Some("a")));
    assert_fixed_point(&state, "granted");
}

#[test]
fn the_stop_phase_of_a_sole_only_request_survives_a_stop_requested_participant_borrowing_the_test_desk()
 {
    let mut state = state_with(&["a", "y", "z"]);
    queue_request(&mut state, "a", DeskSet::Sole, T0 + 1);
    ask_to_stop(&mut state, "y", "a");
    ask_to_stop(&mut state, "z", "a");

    let got = run(&mut state, &request("z", DeskSet::Test), Some("z"), T0 + 2);
    let events = [
        desk_requested("z", DeskSet::Test),
        granted("z", DeskSet::Test, &[]),
    ];
    assert_eq!(got.events, events);
    assert_eq!(holders(&state), (Some("z"), None));
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));
    assert_eq!(status(&state, "z"), ParticipantStatus::StopRequested);
    assert_fixed_point(&state, "borrowed");

    let got = run(&mut state, &stopped("y"), Some("y"), T0 + 3);
    assert_eq!(got.events, [stop_reported("y")]);

    let got = run(
        &mut state,
        &give_back("z", Some(DeskSet::Test)),
        Some("z"),
        T0 + 4,
    );
    assert_eq!(
        got.events,
        [test_freed("z", "returned"), returned("z", DeskSet::Test)]
    );
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));
    assert!(no_stop_events(&got.events));
    assert_fixed_point(&state, "returned");

    let got = run(&mut state, &stopped("z"), Some("z"), T0 + 5);
    let events = [stop_reported("z"), granted("a", DeskSet::Sole, &["y", "z"])];
    assert_eq!(got.events, events);
    assert_eq!(holders(&state), (None, Some("a")));
    assert_fixed_point(&state, "granted");
}

#[test]
fn earlier_test_requests_take_the_freed_test_desk_before_the_load_request_moves_on() {
    let mut state = state_with(&["t", "m", "e", "e2", "a", "e3", "f"]);
    hold_merge(&mut state, REPO, "m");
    hold_test(&mut state, "t");
    queue_request(&mut state, "e", DeskSet::Test, T0 + 1);
    queue_request(&mut state, "e2", DeskSet::Test, T0 + 2);
    queue_load(&mut state, "a", T0 + 2);
    queue_request(&mut state, "e3", DeskSet::Test, T0 + 2);
    queue_request(&mut state, "f", DeskSet::Test, T0 + 3);

    let got = run(&mut state, &give_back("t", None), Some("t"), T0 + 5);
    let events = [
        test_freed("t", "returned"),
        returned("t", DeskSet::Test),
        granted("e", DeskSet::Test, &[]),
    ];
    assert_eq!(got.events, events);
    assert_eq!(holders(&state), (Some("e"), None));
    assert_fixed_point(&state, "first");

    let got = run(&mut state, &give_back("e", None), Some("e"), T0 + 6);
    assert!(got.events.contains(&granted("e2", DeskSet::Test, &[])));
    assert_eq!(holders(&state), (Some("e2"), None));
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
    assert_nobody_asked(&state, "reserved");
    assert_fixed_point(&state, "second");

    let got = run(&mut state, &give_back("e2", None), Some("e2"), T0 + 7);
    let events = [
        test_freed("e2", "returned"),
        returned("e2", DeskSet::Test),
        stop_phase_started("a"),
        granted("a", DeskSet::Test, &[]),
        stop_requested("e", "a"),
        stop_requested("e2", "a"),
        stop_requested("t", "a"),
    ];
    assert_eq!(got.events, events);
    assert_eq!(holders(&state), (Some("a"), None));
    assert_eq!(waiting(&state), ["a", "e3", "f"]);
    assert_fixed_point(&state, "third");
}

#[test]
fn an_earlier_test_request_goes_before_the_merge_holder_and_both_go_before_the_load_request() {
    let mut state = state_with(&["a", "e", "m", "t"]);
    hold_merge(&mut state, REPO, "m");
    hold_test(&mut state, "t");
    queue_request(&mut state, "e", DeskSet::Test, T0 + 1);
    queue_load(&mut state, "a", T0 + 2);
    queue_request(&mut state, "m", DeskSet::Test, T0 + 3);

    for (nth, (from, to)) in (4..).zip([("t", "e"), ("e", "m")]) {
        run(&mut state, &give_back(from, None), Some(from), T0 + nth);
        assert_eq!(holders(&state), (Some(to), None), "{from}");
        assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)), "{from}");
        assert_nobody_asked(&state, from);
        assert_fixed_point(&state, from);
    }

    run(&mut state, &give_back("m", None), Some("m"), T0 + 6);
    assert_eq!(holders(&state), (Some("a"), None));
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));
}

#[test]
fn later_test_requests_wait_until_the_load_turn_is_over() {
    let mut reserved = state_with(&["a", "x", "t"]);
    hold_test(&mut reserved, "t");
    queue_load(&mut reserved, "a", T0 + 1);
    queue_request(&mut reserved, "x", DeskSet::Test, T0 + 2);
    assert_fixed_point(&reserved, "waiting");
    run(&mut reserved, &give_back("t", None), Some("t"), T0 + 2);
    assert_eq!(holders(&reserved), (Some("a"), None));
    assert_eq!(waiting(&reserved), ["a", "x"]);

    let got = run(&mut reserved, &cancel("a"), Some("a"), T0 + 3);
    assert!(got.events.contains(&granted("x", DeskSet::Test, &[])));
    assert_eq!(holders(&reserved), (Some("x"), None));

    let mut held = state_with(&["a", "x"]);
    hold_load(&mut held, "a", &[]);
    queue_request(&mut held, "x", DeskSet::Test, T0 + 2);
    run(&mut held, &Command::Tick, None, T0 + 3);
    assert_eq!(holders(&held), (Some("a"), Some("a")));
    assert_eq!(waiting(&held), ["x"]);

    let got = run(&mut held, &load_done("a"), Some("a"), T0 + 4);
    assert!(got.events.contains(&granted("x", DeskSet::Test, &[])));
    assert_eq!(holders(&held), (Some("x"), None));
    assert_fixed_point(&held, "held");
}

#[test]
fn waiting_merge_holders_get_the_test_desk_again_and_again_during_the_reserved_phase() {
    let mut state = state_with(&["a", "m", "m2", "x"]);
    hold_merge(&mut state, REPO, "m");
    hold_merge(&mut state, "pasta", "m2");
    hold_test(&mut state, "m");
    queue_load(&mut state, "a", T0 + 1);

    for round in 0..5u64 {
        let (holder, next) = if round % 2 == 0 {
            ("m", "m2")
        } else {
            ("m2", "m")
        };
        let cmd = request(next, DeskSet::Test);
        let got = run(&mut state, &cmd, Some(next), T0 + 10 + round);
        assert_eq!(got.events, [desk_requested(next, DeskSet::Test)], "{round}");
        assert_fixed_point(&state, "waiting");

        let cmd = give_back(holder, Some(DeskSet::Test));
        let got = run(&mut state, &cmd, Some(holder), T0 + 20 + round);
        let events = [
            test_freed(holder, "returned"),
            returned(holder, DeskSet::Test),
            granted(next, DeskSet::Test, &[]),
        ];
        assert_eq!(got.events, events, "{round}");
        assert_nobody_asked(&state, "borrowed");
        assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)), "{round}");
        assert_fixed_point(&state, "borrowed");
    }

    // 待つマージの持ち主が居ないまま机が空けば、a が取る。
    let got = run(&mut state, &give_back("m2", None), Some("m2"), T0 + 30);
    assert!(got.events.contains(&granted("a", DeskSet::Test, &[])));
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));
}

#[test]
fn the_incident_order_grants_the_load_test_right_after_merged() {
    let mut state = state_with(&["u", "m", "w", "l", "s"]);
    hold_merge(&mut state, REPO, "m");
    queue_merge(&mut state, REPO, "w", T0 + 1);
    hold_test(&mut state, "u");

    let got = run(&mut state, &load_test("l"), Some("l"), T0 + 2);
    assert_eq!(got.events, [desk_requested("l", DeskSet::TestSole)]);
    assert_nobody_asked(&state, "running ui test");

    // 待っているマージの持ち主の全体テストを先に通し、その間は誰も止めない。
    run(&mut state, &request("m", DeskSet::Test), Some("m"), T0 + 3);
    let got = run(&mut state, &give_back("u", None), Some("u"), T0 + 4);
    assert!(no_stop_events(&got.events), "{:?}", got.events);
    assert_eq!(holders(&state), (Some("m"), None));
    assert_nobody_asked(&state, "borrowing");

    // m が机を返せば、マージが済むのを待たずに l が取る。もう m は借り直せない。
    let got = run(&mut state, &give_back("m", None), Some("m"), T0 + 5);
    let events = [
        test_freed("m", "returned"),
        returned("m", DeskSet::Test),
        stop_phase_started("l"),
        granted("l", DeskSet::Test, &[]),
        stop_requested("s", "l"),
        stop_requested("u", "l"),
    ];
    assert_eq!(got.events, events);
    assert_fixed_point(&state, "taken");

    for id in ["s", "u"] {
        let got = run(&mut state, &stopped(id), Some(id), T0 + 6);
        assert_eq!(got.events, [stop_reported(id)]);
    }
    assert_eq!(holders(&state), (Some("l"), None));

    let got = run(&mut state, &merged("m"), Some("m"), T0 + 30);
    let grant = granted("l", DeskSet::TestSole, &["s", "u"]);
    assert!(got.events.contains(&grant), "{:?}", got.events);
    assert!(no_merge_turn(&got.events), "{:?}", got.events);
    assert_eq!(holders(&state), (Some("l"), Some("l")));
    assert_eq!(status(&state, "w"), ParticipantStatus::Working);
    assert_eq!(state.merge[REPO].holder, None);
    assert_eq!(state.merge[REPO].queue[0].id, "w");
    assert_fixed_point(&state, "granted");
}

#[test]
fn a_reserved_load_request_that_goes_away_changes_nobody() {
    let cases = [
        ("cancel", cancel("a"), FakePresence::all_present()),
        ("leave", leave("a"), FakePresence::all_present()),
        (
            "reclaim",
            Command::Tick,
            FakePresence::all_present().absent("a", crate::state::WaitKind::Watch),
        ),
    ];
    for (label, cmd, presence) in cases {
        let mut state = state_with(&["a", "b", "t", "x"]);
        hold_test(&mut state, "t");
        queue_load(&mut state, "a", T0 + 1);
        queue_load(&mut state, "b", T0 + 2);
        let before = state.participants.clone();

        let got = apply(&mut state, &cmd, None, T0 + 9, &presence);

        assert!(no_stop_events(&got.events), "{label}: {:?}", got.events);
        for id in ["b", "t", "x"] {
            assert_eq!(state.participants[id], before[id], "{label} {id}");
        }
        assert_eq!(phase(&state), Some(("b", LoadPhase::Reserved)), "{label}");
        assert_fixed_point(&state, label);
    }
}

/// a が停止待ちで、b の負荷テストが続く。`m_waits` なら、マージの持ち主 m が b より先に通る全体
/// テストを申し込んでいる。
fn two_load_requests_in_the_stop_phase(m_waits: bool) -> State {
    let mut state = state_with(&["a", "b", "s", "m"]);
    queue_stop_waiting(&mut state, "a", T0 + 1);
    queue_load(&mut state, "b", T0 + 2);
    if m_waits {
        hold_merge(&mut state, REPO, "m");
        queue_request(&mut state, "m", DeskSet::Test, T0 + 3);
    }
    ask_to_stop(&mut state, "s", "a");
    ask_to_stop(&mut state, "b", "a");
    state
}

#[test]
fn the_next_load_request_keeps_the_stopped_when_it_can_move_on() {
    for (label, cmd) in [("cancel", cancel("a")), ("leave", leave("a"))] {
        let mut state = two_load_requests_in_the_stop_phase(false);
        assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)), "{label}");

        let got = run(&mut state, &cmd, None, T0 + 9);

        assert!(got.events.contains(&stop_phase_started("b")), "{label}");
        assert_eq!(holders(&state), (Some("b"), None), "{label}");
        let resumed = |event: &Event| matches!(event, Event::Resumed { .. });
        assert_eq!(count(&got.events, resumed), 0, "{label}: {:?}", got.events);
        assert_eq!(status(&state, "s"), ParticipantStatus::StopRequested);
        assert_eq!(stop_reason_of(&state, "s"), Some("b"), "{label}");
        assert_eq!(status(&state, "b"), ParticipantStatus::StopRequested);
        assert_eq!(phase(&state), Some(("b", LoadPhase::Stopping)), "{label}");
        assert_fixed_point(&state, label);
    }
}

#[test]
fn the_next_load_request_resumes_the_stopped_when_it_cannot_move_on() {
    let mut state = two_load_requests_in_the_stop_phase(true);
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));

    let got = run(&mut state, &cancel("a"), None, T0 + 9);

    assert!(got.events.contains(&granted("m", DeskSet::Test, &[])));
    assert!(got.events.contains(&resumed("s", "load-reserved")));
    assert!(!got.events.contains(&resumed("b", "load-reserved")));
    assert!(!got.events.contains(&stop_phase_started("b")));
    assert_eq!(status(&state, "s"), ParticipantStatus::Working);
    assert_eq!(status(&state, "b"), ParticipantStatus::StopRequested);
    assert_eq!(phase(&state), Some(("b", LoadPhase::Reserved)));
    assert_fixed_point(&state, "next request");

    let mut last = two_load_requests_in_the_stop_phase(false);
    last.requests.retain(|request| request.id == "a");
    let got = run(&mut last, &cancel("a"), None, T0 + 9);
    assert!(
        got.events.contains(&resumed("s", "no-sole")),
        "{:?}",
        got.events
    );
    assert!(
        got.events.contains(&resumed("b", "no-sole")),
        "{:?}",
        got.events
    );
    assert_nobody_asked(&last, "no candidate");
    assert_fixed_point(&last, "no candidate");
}

#[test]
fn unstop_during_the_stop_phase_asks_again_even_while_the_test_desk_is_lent() {
    let mut state = state_with(&["a", "y", "z"]);
    queue_request(&mut state, "a", DeskSet::Sole, T0 + 1);
    ask_to_stop(&mut state, "y", "a");
    ask_to_stop(&mut state, "z", "a");
    run(&mut state, &request("z", DeskSet::Test), Some("z"), T0 + 2);
    assert_eq!(holders(&state), (Some("z"), None));
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));

    let got = run(&mut state, &Command::Unstop { id: None }, None, T0 + 3);

    let events = [
        Event::Unstopped { id: "y".to_owned() },
        Event::Unstopped { id: "z".to_owned() },
        stop_requested("y", "a"),
        stop_requested("z", "a"),
    ];
    assert_eq!(got.events, events);
    assert_eq!(phase(&state), Some(("a", LoadPhase::Stopping)));
    assert_eq!(holders(&state), (Some("z"), None));
    assert_fixed_point(&state, "unstopped");
}

#[test]
fn unstop_during_the_reserved_phase_asks_nobody() {
    let mut state = state_with(&["a", "t", "x"]);
    hold_test(&mut state, "t");
    queue_load(&mut state, "a", T0 + 1);
    ask_to_stop(&mut state, "x", "gone");
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));

    let got = run(&mut state, &Command::Unstop { id: None }, None, T0 + 3);

    assert_eq!(got.events, [Event::Unstopped { id: "x".to_owned() }]);
    assert_nobody_asked(&state, "unstopped");
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
    assert_fixed_point(&state, "unstopped");

    let got = run(&mut state, &Command::Unstop { id: None }, None, T0 + 4);
    assert_eq!(got.verdict, Verdict::NotApplied("nobody to unstop"));
}

#[test]
fn an_unasked_stopped_during_the_reserved_phase_is_not_applied() {
    let mut state = state_with(&["a", "t", "x"]);
    hold_test(&mut state, "t");
    queue_load(&mut state, "a", T0 + 1);
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
    let before = state.clone();

    let got = run(&mut state, &stopped("x"), None, T0 + 3);

    assert_eq!(got.verdict, Verdict::NotApplied("not asked to stop"));
    assert!(got.events.is_empty(), "{:?}", got.events);
    assert!(!got.changed);
    assert_eq!(state, before);
    assert_eq!(phase(&state), Some(("a", LoadPhase::Reserved)));
}

#[test]
fn a_state_with_stop_requests_from_the_old_rules_is_the_stop_phase() {
    // 停止要請が出ているのに、c は排他テストの机を持っていない。
    let old = || {
        let mut state = state_with(&["c", "s", "b", "m"]);
        hold_merge(&mut state, REPO, "m");
        queue_load(&mut state, "c", T0 + 1);
        ask_to_stop(&mut state, "s", "c");
        stop_for(&mut state, "b", "c");
        assert_eq!(phase(&state), Some(("c", LoadPhase::Stopping)));
        state
    };
    let assert_still_stopped = |state: &State, label: &str| {
        assert_eq!(status(state, "s"), ParticipantStatus::StopRequested);
        assert_eq!(status(state, "b"), ParticipantStatus::Stopped);
        assert_eq!(phase(state), Some(("c", LoadPhase::Stopping)));
        assert_fixed_point(state, label);
    };

    // 机が空いていれば、停止要請を取り消さず、段も始め直さずに、c が取る。
    let mut free = old();
    let got = run(&mut free, &Command::Tick, None, T0 + 9);
    assert_eq!(got.events, [granted("c", DeskSet::Test, &[])]);
    assert_eq!(holders(&free), (Some("c"), None));
    assert_still_stopped(&free, "free");

    // 机がマージの持ち主に貸されたままなら、返った呼び出しで c が取る。
    let mut lent = old();
    hold_test(&mut lent, "m");
    let before = lent.clone();
    let got = run(&mut lent, &Command::Tick, None, T0 + 9);
    assert!(!got.changed);
    assert!(got.events.is_empty(), "{:?}", got.events);
    assert_eq!(lent, before);
    let got = run(&mut lent, &give_back("m", None), Some("m"), T0 + 10);
    assert!(got.events.contains(&granted("c", DeskSet::Test, &[])));
    assert_eq!(holders(&lent), (Some("c"), None));
    assert_still_stopped(&lent, "lent");
}

#[test]
fn a_state_without_stop_requests_is_the_reserved_phase_and_moves_on_when_clear() {
    let mut state = state_with(&["c", "s"]);
    queue_load(&mut state, "c", T0 + 1);
    assert_eq!(phase(&state), Some(("c", LoadPhase::Reserved)));

    let got = run(&mut state, &Command::Tick, None, T0 + 9);

    let events = [
        stop_phase_started("c"),
        granted("c", DeskSet::Test, &[]),
        stop_requested("s", "c"),
    ];
    assert_eq!(got.events, events);
    assert_eq!(phase(&state), Some(("c", LoadPhase::Stopping)));
    assert_fixed_point(&state, "moved on");

    let mut blocked = state_with(&["c", "s", "t"]);
    hold_test(&mut blocked, "t");
    queue_load(&mut blocked, "c", T0 + 1);
    let got = run(&mut blocked, &Command::Tick, None, T0 + 9);
    assert!(!got.changed);
    assert_eq!(phase(&blocked), Some(("c", LoadPhase::Reserved)));
}
