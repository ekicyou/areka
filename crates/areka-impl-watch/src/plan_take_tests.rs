//! `plan::turns` の、机を取ってから停止要請を出す順のテスト: 机を取る時機・止まっている数え方・
//! 待っている相手・停止待ちの間の出来事。支えは親の `plan_test_support.rs` を読むだけ。

use super::super::test_support::{
    PID, PURPOSE, REPO, applied, ask_to_stop, assert_not_applied, cancel, cancelled,
    desk_requested, give_back, granted, hold_load, hold_merge, hold_running_load, hold_test,
    joined, leave, left, load_done, load_running, load_test, merge_done, merged, queue_load,
    queue_merge, queue_request, request, resumed, returned, run, state_with, stop_for,
    stop_phase_started, stop_reported, stopped, test_freed, watch, watch_registered,
};
use super::{Blockers, LoadPhase, blockers, load_phase, replan};
use crate::plan::{Command, Event, Verdict};
use crate::state::{DeskSet, ParticipantStatus, State};
use crate::test_support::{T0, sole_holder, test_holder};

use ParticipantStatus::{StopRequested, Stopped, Working};

fn stop_requested(id: &str, by: &str) -> Event {
    Event::StopRequested {
        id: id.to_owned(),
        by: by.to_owned(),
    }
}

fn unstopped(id: &str) -> Event {
    Event::Unstopped { id: id.to_owned() }
}

/// 段と候補の識別。
fn phase(state: &State) -> Option<(&str, LoadPhase)> {
    load_phase(state).map(|(request, phase)| (request.id.as_str(), phase))
}

/// 候補が今の段で待っている相手。
fn waited(state: &State) -> Blockers<'_> {
    let (request, phase) = load_phase(state).expect("候補が居る");
    blockers(state, request, phase)
}

/// 停止の段で待っている相手（机の持ち主は待たない）。
fn waiting_for<'a>(participants: &[&'a str], merges: &[(&'a str, &'a str)]) -> Blockers<'a> {
    Blockers {
        test: None,
        participants: participants.to_vec(),
        merges: merges.to_vec(),
    }
}

/// （排他テストの机の持ち主, ひとり占めの持ち主）。
fn holders(state: &State) -> (Option<&str>, Option<&str>) {
    (
        state.test.as_ref().map(|holder| holder.id.as_str()),
        state.sole.as_ref().map(|holder| holder.id.as_str()),
    )
}

fn queued(state: &State) -> Vec<&str> {
    state.requests.iter().map(|r| r.id.as_str()).collect()
}

fn status(state: &State, id: &str) -> ParticipantStatus {
    state.participants[id].status
}

fn assert_fixed_point(state: &State, label: &str) {
    let mut again = state.clone();
    let mut events = Vec::new();
    replan(&mut again, T0 + 100, &mut events);
    assert_eq!(&again, state, "{label}");
    assert!(events.is_empty(), "{label}: {events:?}");
}

/// `load` が T0+1 に負荷テストを申し込んで机を取り、ほかの全員に停止要請が出た状態。
fn stop_waiting_for(ids: &[&str], load: &str) -> State {
    let mut state = state_with(ids);
    run(&mut state, &load_test(load), Some(load), T0 + 1);
    assert_eq!(phase(&state), Some((load, LoadPhase::Stopping)));
    state
}

#[test]
fn a_load_request_takes_the_free_desk_and_then_asks_the_others_to_stop() {
    let mut state = state_with(&["a", "b", "l"]);

    let got = run(&mut state, &load_test("l"), Some("l"), T0 + 1);

    let events = vec![
        desk_requested("l", DeskSet::TestSole),
        stop_phase_started("l"),
        granted("l", DeskSet::Test, &[]),
        stop_requested("a", "l"),
        stop_requested("b", "l"),
    ];
    assert_eq!(got, applied(true, events));
    assert_eq!(state.test, test_holder("l", PURPOSE, T0 + 1, T0 + 1));
    assert_eq!(state.sole, None);
    assert_eq!(queued(&state), ["l"], "申し込みは始まるまで残る");
    assert_eq!(phase(&state), Some(("l", LoadPhase::Stopping)));
    assert_eq!(waited(&state), waiting_for(&["a", "b"], &[]));
    assert_fixed_point(&state, "taken");

    let got = run(&mut state, &stopped("a"), Some("a"), T0 + 2);
    assert_eq!(got.events, [stop_reported("a")]);
    assert_eq!(waited(&state), waiting_for(&["b"], &[]));

    // 最後の 1 人が止まった呼び出しで始まる。机の番の時刻は取った時刻のまま。
    let got = run(&mut state, &stopped("b"), Some("b"), T0 + 3);
    let events = [
        stop_reported("b"),
        granted("l", DeskSet::TestSole, &["a", "b"]),
    ];
    assert_eq!(got.events, events);
    assert_eq!(state.test, test_holder("l", PURPOSE, T0 + 1, T0 + 1));
    let sole = sole_holder("l", PURPOSE, T0 + 1, T0 + 3, false, &["a", "b"]);
    assert_eq!(state.sole, sole);
    assert!(state.requests.is_empty());
    assert_fixed_point(&state, "started");
}

#[test]
fn a_load_request_nobody_has_to_stop_for_starts_in_the_same_call() {
    let alone = state_with(&["l"]);
    let mut others_stopped = state_with(&["b", "l"]);
    stop_for(&mut others_stopped, "b", "l");

    let took = granted("l", DeskSet::Test, &[]);
    let cases = [
        (
            alone,
            vec![
                desk_requested("l", DeskSet::TestSole),
                stop_phase_started("l"),
                took.clone(),
                granted("l", DeskSet::TestSole, &[]),
            ],
        ),
        // すでに自分のために止まっている者が居れば、初めから停止の段として扱う。
        (
            others_stopped,
            vec![
                desk_requested("l", DeskSet::TestSole),
                took,
                granted("l", DeskSet::TestSole, &["b"]),
            ],
        ),
    ];
    for (mut state, events) in cases {
        let got = run(&mut state, &load_test("l"), Some("l"), T0 + 1);
        assert_eq!(got.events, events);
        assert_eq!(holders(&state), (Some("l"), Some("l")));
        assert!(state.requests.is_empty());
        assert_fixed_point(&state, "started");
    }
}

#[test]
fn the_desk_is_taken_in_the_call_that_frees_it() {
    let mut state = state_with(&["l", "t", "x"]);
    hold_test(&mut state, "t");
    let got = run(&mut state, &load_test("l"), Some("l"), T0 + 1);
    assert_eq!(got.events, [desk_requested("l", DeskSet::TestSole)]);
    let test_only = Blockers {
        test: Some("t"),
        participants: Vec::new(),
        merges: Vec::new(),
    };
    assert_eq!(waited(&state), test_only);

    let got = run(&mut state, &give_back("t", None), Some("t"), T0 + 2);

    let events = [
        test_freed("t", "returned"),
        returned("t", DeskSet::Test),
        stop_phase_started("l"),
        granted("l", DeskSet::Test, &[]),
        stop_requested("t", "l"),
        stop_requested("x", "l"),
    ];
    assert_eq!(got.events, events);
    assert_eq!(state.test, test_holder("l", PURPOSE, T0 + 1, T0 + 2));
    assert_fixed_point(&state, "taken");
}

/// 停止待ちの間の全体テストの申し込みは並ぶだけで、停止要請中の者もマージの持ち主も、その
/// 呼び出しから止まっていると数える。負荷テストが済めば「作業中」に戻って早い順に机を受ける。
#[test]
fn test_requests_while_stop_waiting_only_queue_and_count_as_stopped() {
    let mut state = state_with(&["l", "m", "p", "x"]);
    hold_merge(&mut state, REPO, "m");
    run(&mut state, &load_test("l"), Some("l"), T0 + 1);
    assert_eq!(waited(&state), waiting_for(&["p", "x"], &[(REPO, "m")]));

    let got = run(&mut state, &request("p", DeskSet::Test), Some("p"), T0 + 2);
    assert_eq!(got.events, [desk_requested("p", DeskSet::Test)]);
    assert_eq!(waited(&state), waiting_for(&["x"], &[(REPO, "m")]));
    assert_fixed_point(&state, "p waits");

    let got = run(&mut state, &request("m", DeskSet::Test), Some("m"), T0 + 3);
    assert_eq!(got.events, [desk_requested("m", DeskSet::Test)]);
    assert_eq!(waited(&state), waiting_for(&["x"], &[]));
    assert_eq!(holders(&state), (Some("l"), None));
    assert_fixed_point(&state, "m waits");

    let got = run(&mut state, &stopped("x"), Some("x"), T0 + 4);
    let events = [
        stop_reported("x"),
        granted("l", DeskSet::TestSole, &["p", "x"]),
    ];
    assert_eq!(got.events, events);
    assert_eq!(status(&state, "p"), StopRequested, "報告は要らない");
    assert_fixed_point(&state, "started");

    let got = run(&mut state, &load_done("l"), Some("l"), T0 + 5);
    let events = [
        test_freed("l", "returned"),
        returned("l", DeskSet::TestSole),
        resumed("p", "no-sole"),
        resumed("x", "no-sole"),
        granted("p", DeskSet::Test, &[]),
    ];
    assert_eq!(got.events, events);
    assert_eq!(status(&state, "p"), Working);
    assert_fixed_point(&state, "p holds");
}

#[test]
fn working_participants_who_wait_for_a_desk_are_not_asked_to_stop() {
    let mut state = state_with(&["l", "l2", "p", "s", "t"]);
    hold_test(&mut state, "t");
    queue_load(&mut state, "l", T0 + 1);
    queue_request(&mut state, "p", DeskSet::Test, T0 + 2);
    queue_load(&mut state, "l2", T0 + 3);
    queue_request(&mut state, "s", DeskSet::Sole, T0 + 4);
    let before = state.participants.clone();

    let got = run(&mut state, &leave("t"), None, T0 + 5);

    let events = [
        test_freed("t", "left"),
        left("t", "leave"),
        stop_phase_started("l"),
        granted("l", DeskSet::Test, &[]),
        granted("l", DeskSet::TestSole, &["l2", "p", "s"]),
    ];
    assert_eq!(got.events, events);
    for id in ["l", "l2", "p", "s"] {
        assert_eq!(state.participants[id], before[id], "{id}");
    }
    assert_eq!(queued(&state), ["p", "l2", "s"]);
    assert_fixed_point(&state, "started");
}

/// ひとり占めだけの申し込みが先頭なら、机を先に受けられる全体テストの申込者は止まっていると
/// 数えず、先頭が済むまで机の来ない後ろの負荷テストとひとり占めだけの申込者は数える。
#[test]
fn behind_a_sole_only_request_only_the_requests_with_sole_count_as_stopped() {
    let mut state = state_with(&["l", "m", "p", "s", "s2"]);
    hold_merge(&mut state, REPO, "m");
    queue_request(&mut state, "s", DeskSet::Sole, T0 + 1);
    queue_load(&mut state, "l", T0 + 2);
    queue_request(&mut state, "s2", DeskSet::Sole, T0 + 3);
    queue_request(&mut state, "p", DeskSet::Test, T0 + 4);
    assert_eq!(phase(&state), Some(("s", LoadPhase::Reserved)));
    assert_eq!(waited(&state), waiting_for(&[], &[(REPO, "m")]));
    assert_fixed_point(&state, "reserved");

    // p は停止要請を受け、停止要請中のまま机を受ける。
    let got = run(&mut state, &merged("m"), Some("m"), T0 + 5);
    let events = [
        merge_done("m", REPO),
        left("m", "merged"),
        stop_phase_started("s"),
        stop_requested("p", "s"),
        granted("p", DeskSet::Test, &[]),
    ];
    assert_eq!(got.events, events);
    assert_eq!(waited(&state), waiting_for(&["p"], &[]));
    assert_eq!(
        (status(&state, "l"), status(&state, "s2")),
        (Working, Working)
    );
    assert_fixed_point(&state, "p borrows");

    let got = run(&mut state, &stopped("p"), Some("p"), T0 + 6);
    let events = [
        stop_reported("p"),
        test_freed("p", "stopped"),
        granted("s", DeskSet::Sole, &["l", "p", "s2"]),
    ];
    assert_eq!(got.events, events);
    // ひとり占めの番が済むまで、空いている机を l は取らない。
    assert_eq!(holders(&state), (None, Some("s")));
    assert_eq!(queued(&state), ["l", "s2"]);
    assert_fixed_point(&state, "s holds");

    let got = run(&mut state, &load_done("s"), Some("s"), T0 + 7);
    let events = [
        returned("s", DeskSet::Sole),
        stop_phase_started("l"),
        granted("l", DeskSet::Test, &[]),
        stop_requested("s", "l"),
    ];
    assert_eq!(got.events, events);
    assert_eq!(waited(&state), waiting_for(&["s"], &[]));
    assert_fixed_point(&state, "l takes the desk");
}

/// ひとり占めの持ち主が居る間の数え方も、持ち主の机で同じに決まる。
#[test]
fn a_waiting_request_added_while_the_sole_desk_is_held_is_counted_by_the_holders_desks() {
    let new_request = |id: &str, desks| request(id, desks);

    // 負荷テストの最中に参加と同時に申し込んだ者には、どの組でも停止要請が出ない。
    for desks in [DeskSet::Test, DeskSet::Sole, DeskSet::TestSole] {
        let mut state = state_with(&["l"]);
        hold_load(&mut state, "l", &[]);
        let got = run(&mut state, &new_request("n", desks), Some("n"), T0 + 1);
        assert_eq!(got.events, [joined("n"), desk_requested("n", desks)]);
        assert_eq!(status(&state, "n"), Working);
        assert_fixed_point(&state, "load holder");
    }

    // ひとり占めだけの持ち主の間は、全体テストの申込者にだけ出る。
    let sole_only = || {
        let mut state = state_with(&["s"]);
        state.sole = sole_holder("s", PURPOSE, T0, T0, false, &[]);
        state
    };
    let mut state = sole_only();
    let cmd = new_request("n", DeskSet::Test);
    let got = run(&mut state, &cmd, Some("n"), T0 + 1);
    let events = [
        joined("n"),
        desk_requested("n", DeskSet::Test),
        stop_requested("n", "s"),
        granted("n", DeskSet::Test, &[]),
    ];
    assert_eq!(got.events, events);
    for desks in [DeskSet::Sole, DeskSet::TestSole] {
        let mut state = sole_only();
        let got = run(&mut state, &new_request("n", desks), Some("n"), T0 + 1);
        assert_eq!(got.events, [joined("n"), desk_requested("n", desks)]);
        assert_fixed_point(&state, "sole holder");
    }
}

#[test]
fn a_merge_holder_delays_the_start_but_not_the_take() {
    let started = granted("l", DeskSet::TestSole, &["x"]);
    let cases = [
        (
            merged("m"),
            vec![merge_done("m", REPO), left("m", "merged"), started.clone()],
        ),
        (
            request("m", DeskSet::Test),
            vec![desk_requested("m", DeskSet::Test), started],
        ),
    ];
    for (last, events) in cases {
        let mut state = state_with(&["l", "m", "m2", "w", "x"]);
        hold_merge(&mut state, REPO, "m");
        hold_merge(&mut state, "pasta", "m2");
        queue_merge(&mut state, REPO, "w", T0);

        let got = run(&mut state, &load_test("l"), Some("l"), T0 + 1);
        let asked = [
            desk_requested("l", DeskSet::TestSole),
            stop_phase_started("l"),
            granted("l", DeskSet::Test, &[]),
            stop_requested("x", "l"),
        ];
        assert_eq!(got.events, asked);

        // ほかの全員が止まっても、マージの持ち主が 1 人でも残る間は始めない。
        let got = run(&mut state, &stopped("x"), Some("x"), T0 + 2);
        assert_eq!(got.events, [stop_reported("x")]);
        let both = [(REPO, "m"), ("pasta", "m2")];
        assert_eq!(waited(&state), waiting_for(&[], &both));
        let got = run(&mut state, &merged("m2"), Some("m2"), T0 + 3);
        assert_eq!(
            got.events,
            [merge_done("m2", "pasta"), left("m2", "merged")]
        );
        assert_eq!(waited(&state), waiting_for(&[], &[(REPO, "m")]));
        assert_eq!(status(&state, "m"), Working);
        assert_fixed_point(&state, "the last merge holder");

        // 空いたマージの机の番は、始まった後も w に来ない。
        let got = run(&mut state, &last, Some("m"), T0 + 4);
        assert_eq!(got.events, events, "{last:?}");
        assert_eq!(holders(&state), (Some("l"), Some("l")));
        assert_eq!(state.merge[REPO].queue[0].id, "w");
        assert_eq!(status(&state, "w"), Working);
        assert_fixed_point(&state, "started");
    }
}

#[test]
fn a_requester_who_was_stopped_goes_back_to_work_only_when_its_load_test_starts() {
    for (stop, before) in [
        (ask_to_stop as fn(&mut State, &str, &str), StopRequested),
        (stop_for, Stopped),
    ] {
        let mut state = state_with(&["b", "c", "l"]);
        hold_load(&mut state, "c", &["b", "l"]);
        stop_for(&mut state, "b", "c");
        stop(&mut state, "l", "c");
        queue_load(&mut state, "l", T0 + 1);

        let got = run(&mut state, &load_done("c"), Some("c"), T0 + 2);
        let events = [
            test_freed("c", "returned"),
            returned("c", DeskSet::TestSole),
            stop_phase_started("l"),
            granted("l", DeskSet::Test, &[]),
            stop_requested("c", "l"),
        ];
        assert_eq!(got.events, events, "{before:?}");
        assert_eq!(holders(&state), (Some("l"), None));
        assert_eq!(status(&state, "l"), before);
        assert_eq!(waited(&state), waiting_for(&["c"], &[]));
        assert_fixed_point(&state, "taken");

        let got = run(&mut state, &stopped("c"), Some("c"), T0 + 3);
        let events = [
            stop_reported("c"),
            granted("l", DeskSet::TestSole, &["b", "c"]),
            resumed("l", "sole-granted"),
        ];
        assert_eq!(got.events, events, "{before:?}");
        assert_eq!(status(&state, "l"), Working);
        assert_fixed_point(&state, "started");
    }
}

#[test]
fn a_second_load_request_and_late_joiners_leave_the_desk_where_it_is() {
    let mut state = stop_waiting_for(&["l", "l2", "x"], "l");

    // 時計が戻って申し込みの時刻が l より早くなっても、机を取った l が候補のまま。
    let got = run(&mut state, &load_test("l2"), Some("l2"), T0);
    assert_eq!(got.events, [desk_requested("l2", DeskSet::TestSole)]);
    assert_eq!(phase(&state), Some(("l", LoadPhase::Stopping)));
    assert_eq!(holders(&state), (Some("l"), None));
    assert_eq!(waited(&state), waiting_for(&["x"], &[]));
    assert_eq!(
        state.participants["x"].stop_reason.as_ref().map(|r| &*r.by),
        Some("l")
    );
    assert_fixed_point(&state, "second load request");

    let got = run(&mut state, &watch("d", None, REPO, PID), Some("d"), T0 + 3);
    let events = [joined("d"), watch_registered("d"), stop_requested("d", "l")];
    assert_eq!(got.events, events);

    // 参加と同じ呼び出しで排他テストの机を申し込んだ者には停止要請を出さない。
    for (id, desks) in [("e", DeskSet::Test), ("f", DeskSet::TestSole)] {
        let got = run(&mut state, &request(id, desks), Some(id), T0 + 4);
        assert_eq!(got.events, [joined(id), desk_requested(id, desks)]);
        assert_eq!(status(&state, id), Working, "{id}");
    }
    assert_eq!(waited(&state), waiting_for(&["d", "x"], &[]));
    assert_fixed_point(&state, "late joiners");

    run(&mut state, &stopped("d"), Some("d"), T0 + 5);
    let got = run(&mut state, &stopped("x"), Some("x"), T0 + 6);
    let everyone = ["d", "e", "f", "l2", "x"];
    let events = [
        stop_reported("x"),
        granted("l", DeskSet::TestSole, &everyone),
    ];
    assert_eq!(got.events, events);
    assert_fixed_point(&state, "started");
}

#[test]
fn unstop_while_stop_waiting_asks_again_only_those_who_do_not_count_as_stopped() {
    let mut before = stop_waiting_for(&["l", "p", "x", "y"], "l");
    run(&mut before, &request("p", DeskSet::Test), Some("p"), T0 + 2);
    run(&mut before, &stopped("x"), Some("x"), T0 + 3);
    let unstop = |id: Option<&str>| Command::Unstop {
        id: id.map(str::to_owned),
    };

    let everyone = vec![
        unstopped("p"),
        unstopped("x"),
        unstopped("y"),
        stop_requested("x", "l"),
        stop_requested("y", "l"),
    ];
    let cases = [
        (None, everyone, Working),
        (
            Some("x"),
            vec![unstopped("x"), stop_requested("x", "l")],
            StopRequested,
        ),
        (Some("p"), vec![unstopped("p")], Working),
    ];
    for (id, events, p) in cases {
        let mut state = before.clone();
        let got = run(&mut state, &unstop(id), None, T0 + 9);
        assert_eq!(got.events, events, "{id:?}");
        assert_eq!(status(&state, "p"), p, "{id:?}");
        assert_eq!(state.test, before.test, "{id:?}");
        assert_eq!(state.requests, before.requests, "{id:?}");
        assert_eq!(phase(&state), Some(("l", LoadPhase::Stopping)), "{id:?}");
        assert_fixed_point(&state, "unstopped");
    }
}

/// 前の決まりで書かれた状態: 停止要請は出ているのに、机は停止要請中の者に貸されたまま。
#[test]
fn nobody_new_is_asked_until_the_candidate_gets_the_desk_lent_to_someone_else() {
    let mut state = state_with(&["b", "l", "x", "y"]);
    queue_load(&mut state, "l", T0 + 1);
    ask_to_stop(&mut state, "b", "l");
    hold_test(&mut state, "b");
    stop_for(&mut state, "x", "gone");
    let mut expected = state.clone();

    let got = run(&mut state, &Command::Tick, None, T0 + 2);

    // 前の候補の印は候補へ付け替わるが、「作業中」の y には出ない。
    stop_for(&mut expected, "x", "l");
    assert_eq!(state, expected);
    assert!(got.events.is_empty(), "{:?}", got.events);
    assert_fixed_point(&state, "lent");

    let got = run(&mut state, &give_back("b", None), Some("b"), T0 + 3);
    let events = [
        test_freed("b", "returned"),
        returned("b", DeskSet::Test),
        granted("l", DeskSet::Test, &[]),
        stop_requested("y", "l"),
    ];
    assert_eq!(got.events, events);
    assert_eq!(waited(&state), waiting_for(&["b", "y"], &[]));
    assert_fixed_point(&state, "taken");
}

/// 停止待ちの l が外れる全部の道と、負荷テストが済んだとき（`true`）。続きは、その呼び出しの
/// 先頭の出来事。
fn ways_out() -> Vec<(bool, Command, Vec<Event>)> {
    let named = [DeskSet::Test, DeskSet::Sole, DeskSet::TestSole].map(Some);
    let mut ways: Vec<_> = [None]
        .into_iter()
        .chain(named)
        .map(|desks| {
            let events = vec![test_freed("l", "returned"), returned("l", DeskSet::Test)];
            (false, give_back("l", desks), events)
        })
        .collect();
    let events = vec![test_freed("l", "cancelled"), cancelled("l")];
    ways.push((false, cancel("l"), events));
    let events = vec![test_freed("l", "left"), left("l", "leave")];
    ways.push((false, leave("l"), events));
    let both = returned("l", DeskSet::TestSole);
    let events = vec![test_freed("l", "returned"), both];
    ways.push((true, load_done("l"), events));
    ways
}

/// l が停止待ちで、`waiting` の順に申し込みが並び、x は「止まった」・y は「停止要請中」の状態から、
/// [`ways_out`] の 1 つを行う。その呼び出しの、先頭の出来事を除いた残りを返す。
fn after_way_out(
    waiting: &[(&str, DeskSet)],
    (started, cmd, head): (bool, Command, Vec<Event>),
) -> (State, Vec<Event>) {
    let mut ids = vec!["l", "x", "y"];
    ids.extend(waiting.iter().map(|(id, _)| *id));
    let mut state = stop_waiting_for(&ids, "l");
    run(&mut state, &stopped("x"), Some("x"), T0 + 2);
    for (nth, (id, desks)) in (3..).zip(waiting) {
        run(&mut state, &request(id, *desks), Some(id), T0 + nth);
    }
    if started {
        run(&mut state, &stopped("y"), Some("y"), T0 + 8);
    }
    let sole = started.then_some("l");
    assert_eq!(holders(&state), (Some("l"), sole), "{cmd:?}");

    let got = run(&mut state, &cmd, Some("l"), T0 + 9);

    assert_eq!((got.changed, got.verdict), (true, Verdict::Applied));
    assert!(!queued(&state).contains(&"l"), "{cmd:?}");
    assert_eq!(got.events[..head.len()], head, "{cmd:?}");
    assert_fixed_point(&state, &format!("{cmd:?}"));
    (state, got.events[head.len()..].to_vec())
}

#[test]
fn giving_up_with_nobody_next_resumes_everyone_and_hands_the_desk_in_request_order() {
    for way in ways_out() {
        let label = format!("{:?}", way.1);
        let waiting = [("q", DeskSet::Test), ("p", DeskSet::Test)];

        let (state, rest) = after_way_out(&waiting, way);

        let events = [
            resumed("p", "no-sole"),
            resumed("q", "no-sole"),
            resumed("x", "no-sole"),
            resumed("y", "no-sole"),
            granted("q", DeskSet::Test, &[]),
        ];
        assert_eq!(rest, events, "{label}");
        assert_eq!(holders(&state), (Some("q"), None), "{label}");
        assert_eq!(queued(&state), ["p"], "{label}");
        assert_eq!(phase(&state), None, "{label}");
    }
}

#[test]
fn giving_up_hands_the_desk_and_the_stop_requests_to_the_next_load_request() {
    for way in ways_out() {
        let label = format!("{:?}", way.1);
        let gone = matches!(way.1, Command::Leave { .. });
        let y = if way.0 { Stopped } else { StopRequested };
        let waiting = [("l2", DeskSet::TestSole), ("p", DeskSet::Test)];

        let (state, rest) = after_way_out(&waiting, way);

        // 誰も再開しない。新しく止まる必要があるのは、外れても参加したままの l だけ。
        let mut events = vec![stop_phase_started("l2"), granted("l2", DeskSet::Test, &[])];
        if !gone {
            events.push(stop_requested("l", "l2"));
        }
        assert_eq!(rest, events, "{label}");
        assert_eq!(holders(&state), (Some("l2"), None), "{label}");
        assert_eq!(phase(&state), Some(("l2", LoadPhase::Stopping)), "{label}");
        assert_eq!(status(&state, "x"), Stopped, "{label}");
        assert_eq!(status(&state, "y"), y, "{label}");
        for id in ["p", "x", "y"] {
            let reason = state.participants[id].stop_reason.as_ref();
            assert_eq!(reason.map(|r| &*r.by), Some("l2"), "{label} {id}");
        }
    }
}

#[test]
fn giving_up_lets_an_earlier_test_request_go_before_the_next_load_request() {
    for way in ways_out() {
        let label = format!("{:?}", way.1);
        let waiting = [("p", DeskSet::Test), ("l2", DeskSet::TestSole)];

        let (state, rest) = after_way_out(&waiting, way);

        let events = [
            granted("p", DeskSet::Test, &[]),
            resumed("p", "load-reserved"),
            resumed("x", "load-reserved"),
            resumed("y", "load-reserved"),
        ];
        assert_eq!(rest, events, "{label}");
        assert_eq!(holders(&state), (Some("p"), None), "{label}");
        assert_eq!(phase(&state), Some(("l2", LoadPhase::Reserved)), "{label}");
        // 次の候補は、自分の番まで元の状態のまま待つ。
        assert_eq!(status(&state, "l2"), StopRequested, "{label}");
    }
}

#[test]
fn the_stop_waiting_requester_keeps_its_desk_and_request_when_it_reports_stopped() {
    let mut state = state_with(&["c", "l"]);
    hold_load(&mut state, "c", &["l"]);
    ask_to_stop(&mut state, "l", "c");
    queue_load(&mut state, "l", T0 + 1);
    run(&mut state, &load_done("c"), Some("c"), T0 + 2);
    assert_eq!(holders(&state), (Some("l"), None));
    let before = state.clone();

    let got = run(&mut state, &stopped("l"), Some("l"), T0 + 3);

    assert_eq!(got, applied(true, vec![stop_reported("l")]));
    assert_eq!(status(&state, "l"), Stopped);
    assert_eq!(state.test, before.test);
    assert_eq!(state.requests, before.requests);
    assert_eq!(state.recent, before.recent);
    assert_eq!(waited(&state), waiting_for(&["c"], &[]));
    assert_fixed_point(&state, "reported");

    let got = run(&mut state, &stopped("c"), Some("c"), T0 + 4);
    let events = [
        stop_reported("c"),
        granted("l", DeskSet::TestSole, &["c"]),
        resumed("l", "sole-granted"),
    ];
    assert_eq!(got.events, events);
    assert_fixed_point(&state, "started");
}

#[test]
fn a_running_load_record_is_refused_while_a_load_request_is_stop_waiting() {
    let before = stop_waiting_for(&["l", "x"], "l");
    let text = "the test desk or the sole desk already has a holder";
    // 申込者自身・停止要請中の者・参加していない者。
    for id in ["l", "x", "new"] {
        let mut state = before.clone();
        let got = run(&mut state, &load_running(id), Some(id), T0 + 2);
        assert_eq!(state, before, "{id}");
        assert_not_applied(&got, id);
        assert_eq!(got.verdict, Verdict::NotApplied(text), "{id}");
    }
}

/// 申し込みを取り下げた者は止まっていないものに戻る。「作業中」なら同じ呼び出しで停止要請が出て、
/// 「停止要請中」ならそのまま報告を待つ。
#[test]
fn a_participant_who_withdraws_its_request_has_to_stop_again() {
    for desks in [DeskSet::Test, DeskSet::Sole, DeskSet::TestSole] {
        for asked in [false, true] {
            let label = format!("{desks:?} asked={asked}");
            let mut state = stop_waiting_for(&["l", "x"], "l");
            if asked {
                run(&mut state, &watch("p", None, REPO, PID), Some("p"), T0 + 2);
            }
            run(&mut state, &request("p", desks), Some("p"), T0 + 3);
            let before = if asked { StopRequested } else { Working };
            assert_eq!(status(&state, "p"), before, "{label}");
            assert_eq!(waited(&state), waiting_for(&["x"], &[]), "{label}");

            let got = run(&mut state, &cancel("p"), Some("p"), T0 + 4);

            let mut events = vec![cancelled("p")];
            if !asked {
                events.push(stop_requested("p", "l"));
            }
            assert_eq!(got.events, events, "{label}");
            assert_eq!(status(&state, "p"), StopRequested, "{label}");
            assert_eq!(waited(&state), waiting_for(&["p", "x"], &[]), "{label}");
            assert_fixed_point(&state, &label);

            let got = run(&mut state, &stopped("x"), Some("x"), T0 + 5);
            assert_eq!(got.events, [stop_reported("x")], "{label}");
            let got = run(&mut state, &stopped("p"), Some("p"), T0 + 6);
            let started = granted("l", DeskSet::TestSole, &["p", "x"]);
            assert_eq!(got.events, [stop_reported("p"), started], "{label}");
        }
    }
}

#[test]
fn withdrawing_while_the_load_test_runs_asks_to_stop_unless_it_was_recorded_as_running() {
    for running in [false, true] {
        let mut state = state_with(&["l", "p"]);
        if running {
            hold_running_load(&mut state, "l");
        } else {
            hold_load(&mut state, "l", &["p"]);
        }
        queue_request(&mut state, "p", DeskSet::Test, T0 + 1);
        assert_fixed_point(&state, "waiting");

        let got = run(&mut state, &cancel("p"), Some("p"), T0 + 2);

        let mut events = vec![cancelled("p")];
        if !running {
            events.push(stop_requested("p", "l"));
        }
        assert_eq!(got.events, events, "running={running}");
        assert_fixed_point(&state, "withdrawn");
    }
}

/// 後ろにひとり占めだけの申し込みが続くときは、停止要請を取り消さずに、待っていた全体テストへ机を渡す。
#[test]
fn a_finished_load_test_lends_the_desk_to_a_stop_requested_waiter_before_a_sole_only_request() {
    for (q_at, s_at) in [(2, 3), (3, 2)] {
        let label = format!("q={q_at} s={s_at}");
        let mut state = stop_waiting_for(&["l", "q", "s"], "l");
        let test = request("q", DeskSet::Test);
        run(&mut state, &test, Some("q"), T0 + q_at);
        let sole = request("s", DeskSet::Sole);
        run(&mut state, &sole, Some("s"), T0 + s_at);
        assert_eq!(holders(&state), (Some("l"), Some("l")), "{label}");

        let got = run(&mut state, &load_done("l"), Some("l"), T0 + 4);

        let lent = granted("q", DeskSet::Test, &[]);
        assert!(got.events.contains(&lent), "{label}: {:?}", got.events);
        assert_eq!(holders(&state), (Some("q"), None), "{label}");
        assert_eq!(status(&state, "q"), StopRequested, "{label}");
        let head = Some(("s", LoadPhase::Stopping));
        assert_eq!(phase(&state), head, "{label}");
        assert_eq!(waited(&state), waiting_for(&["l", "q"], &[]), "{label}");
        assert_fixed_point(&state, &label);
    }
}

/// 前の負荷テストのために止まったまま番を待つ `c` が取り下げても、`c` の古い理由は、もう一度並んだ
/// `l` のための停止要請とは数えない。数えると、`l` が早く並んだ `p` の全体テストを追い越す。
#[test]
fn a_withdrawn_head_does_not_leave_a_stop_reason_that_lets_the_next_load_request_overtake() {
    for (n_done, c_stopped) in [(false, false), (false, true), (true, false), (true, true)] {
        let label = format!("n_done={n_done} c_stopped={c_stopped}");
        let mut state = stop_waiting_for(&["c", "l", "n", "p"], "l");
        run(&mut state, &stopped("p"), Some("p"), T0 + 2);
        if c_stopped {
            run(&mut state, &stopped("c"), Some("c"), T0 + 2);
        }
        let test = request("n", DeskSet::Test);
        run(&mut state, &test, Some("n"), T0 + 3);
        run(&mut state, &load_test("c"), Some("c"), T0 + 4);
        assert_eq!(holders(&state), (Some("l"), Some("l")), "{label}");

        // `l` が済み、机は早い `n` へ渡る。`c` は止まったまま、自分の番を待つ。
        run(&mut state, &load_done("l"), Some("l"), T0 + 5);
        assert_eq!(holders(&state), (Some("n"), None), "{label}");
        assert_ne!(status(&state, "c"), Working, "{label}");
        let test = request("p", DeskSet::Test);
        run(&mut state, &test, Some("p"), T0 + 6);
        run(&mut state, &load_test("l"), Some("l"), T0 + 7);
        if n_done {
            run(&mut state, &give_back("n", None), Some("n"), T0 + 8);
            assert_eq!(phase(&state), Some(("c", LoadPhase::Stopping)), "{label}");
        }

        run(&mut state, &cancel("c"), Some("c"), T0 + 9);

        let holder = if n_done { "p" } else { "n" };
        assert_eq!(holders(&state), (Some(holder), None), "{label}");
        assert_eq!(phase(&state), Some(("l", LoadPhase::Reserved)), "{label}");
        for id in ["c", "l", "n", "p"] {
            assert_eq!(status(&state, id), Working, "{label} {id}");
        }
        assert_fixed_point(&state, &label);
        if !n_done {
            run(&mut state, &give_back("n", None), Some("n"), T0 + 10);
            assert_eq!(holders(&state), (Some("p"), None), "{label}");
        }
    }
}

/// 2026-12-22 に起きた順の写し: 全体テストを繰り返す `snap` が停止要請の後に何度も机を借り、
/// 止まらない `shell` も居て、`load` は約 37 分待っても始められずに取り下げた。経過の秒は、その日の
/// 記録のまま。
#[test]
fn a_test_repeater_cannot_borrow_the_desk_while_a_load_request_waits_for_the_others() {
    let mut state = state_with(&["balloon", "draw", "load", "shell", "snap", "viewer"]);
    let mut waiting_events = Vec::new();

    // 1. 申し込みの呼び出しで、申込者が机の持ち主になる。
    let got = run(&mut state, &load_test("load"), Some("load"), T0);
    let events = [
        desk_requested("load", DeskSet::TestSole),
        stop_phase_started("load"),
        granted("load", DeskSet::Test, &[]),
        stop_requested("balloon", "load"),
        stop_requested("draw", "load"),
        stop_requested("shell", "load"),
        stop_requested("snap", "load"),
        stop_requested("viewer", "load"),
    ];
    assert_eq!(got.events, events);
    assert_eq!(holders(&state), (Some("load"), None));

    // 2. 停止要請中の `snap` に机は渡らず、最初の申し込みから止まっていると数える。
    let cmd = request("snap", DeskSet::Test);
    let got = run(&mut state, &cmd, Some("snap"), T0 + 716);
    assert_eq!(got.events, [desk_requested("snap", DeskSet::Test)]);
    assert_eq!(holders(&state), (Some("load"), None));
    assert_eq!(status(&state, "snap"), StopRequested);
    let left = ["balloon", "draw", "shell", "viewer"];
    assert_eq!(waited(&state), waiting_for(&left, &[]));

    // 3. 止まらない `shell` が居る間は、ほかの全員が止まっても、時が過ぎても始まらない。
    for (id, at) in [("draw", 878), ("viewer", 1_523), ("balloon", 1_781)] {
        waiting_events.extend(run(&mut state, &stopped(id), Some(id), T0 + at).events);
        assert_eq!(holders(&state), (Some("load"), None), "{id}");
    }
    waiting_events.extend(run(&mut state, &Command::Tick, None, T0 + 2_200).events);
    let reports = ["draw", "viewer", "balloon"].map(stop_reported);
    assert_eq!(waiting_events, reports);
    assert_eq!(waited(&state), waiting_for(&["shell"], &[]));
    assert_eq!(queued(&state), ["load", "snap"]);

    // 4. 取り下げで全員が再開し、待っていた全体テストの申し込みに机が渡る。
    let got = run(&mut state, &cancel("load"), Some("load"), T0 + 2_207);
    let events = [
        test_freed("load", "cancelled"),
        cancelled("load"),
        resumed("balloon", "no-sole"),
        resumed("draw", "no-sole"),
        resumed("shell", "no-sole"),
        resumed("snap", "no-sole"),
        resumed("viewer", "no-sole"),
        granted("snap", DeskSet::Test, &[]),
    ];
    assert_eq!(got.events, events);
    assert_eq!(holders(&state), (Some("snap"), None));
    assert!(state.participants.values().all(|p| p.status == Working));
    assert_fixed_point(&state, "withdrawn");
}
