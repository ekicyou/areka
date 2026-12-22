//! 待ちの終わりの判定の決定論テスト。状態を組み立てて（出来事の続く流れは判断に通して作って）
//! 渡すだけで、ファイルも時計も触らない。
//!
//! 組み立てる参加者の名前と机の申し込みの内容は日本語（端末へ出てはならない値）。終わりの 1 行は
//! [`judged`] が毎回「ASCII だけ・1 行」を確かめる。

use super::test_support::{merge, request, resume, watch};
use super::{WaitEnd, WaitSpec, judge};
use crate::plan::{self, Command, Presence, Verdict};
use crate::state::{
    DeskRequest, DeskSet, LastMerge, MergeDesk, MergeHolder, MergeRequest, Participant,
    ParticipantStatus, State, StopReason, WaitKind,
};
use crate::test_support::{T0, merge_holder, sole_holder, test_holder};

const WORKING: ParticipantStatus = ParticipantStatus::Working;
const STOP_REQUESTED: ParticipantStatus = ParticipantStatus::StopRequested;
const STOPPED: ParticipantStatus = ParticipantStatus::Stopped;

const ALREADY_STOPPED: &str = "already stopped; run stopped --wait or resume";

fn done(line: &str) -> Option<WaitEnd> {
    Some(WaitEnd::Done(line.to_owned()))
}

fn gone(why: &'static str) -> Option<WaitEnd> {
    Some(WaitEnd::Gone(why))
}

/// 状態ファイルが在るときの判定。終わりの 1 行と「消えた」の理由が ASCII だけの 1 行であることを
/// 毎回確かめる。
fn judged(spec: &WaitSpec, state: &State) -> Option<WaitEnd> {
    let end = judge(spec, Some(state));
    let text = match &end {
        Some(WaitEnd::Done(line)) => line.as_str(),
        Some(WaitEnd::Gone(why)) => why,
        None => "",
    };
    assert!(
        text.chars().all(|c| (' '..='~').contains(&c)),
        "not one printable ASCII line: {text:?}"
    );
    end
}

/// 名前が日本語の参加者だけを持つ状態。
fn state_with(people: &[(&str, ParticipantStatus)]) -> State {
    let mut state = State::empty();
    for (id, status) in people {
        state.participants.insert(
            (*id).to_owned(),
            Participant {
                id: (*id).to_owned(),
                name: format!("{id} の見張り役"),
                repo: "areka".to_owned(),
                status: *status,
                since: T0,
                ..Participant::default()
            },
        );
    }
    state
}

/// 停止要請の理由を付ける（内容は日本語）。
fn stop_reason(state: &mut State, id: &str, by: &str) {
    state.participants.get_mut(id).unwrap().stop_reason = Some(StopReason {
        by: by.to_owned(),
        purpose: "負荷の計測 5 回".to_owned(),
    });
}

fn merge_request(id: &str) -> MergeRequest {
    MergeRequest {
        id: id.to_owned(),
        spec: format!("spec-{id}"),
        bug: false,
        requested: T0 + 10,
    }
}

/// `T0 + 10` に申し込み `T0 + 11` に番の来たマージの持ち主。
fn granted_holder(id: &str) -> Option<MergeHolder> {
    merge_holder(id, T0 + 10, T0 + 11)
}

/// 排他テストの机の持ち主にする。
fn hold_test(state: &mut State, id: &str) {
    state.test = test_holder(id, "全体テスト", T0 + 20, T0 + 30);
}

/// ひとり占めの持ち主にする（番が来たときに止まっていた識別つき）。
fn hold_sole(state: &mut State, id: &str, stopped: &[&str]) {
    state.sole = sole_holder(id, "負荷の計測 5 回", T0 + 20, T0 + 30, false, stopped);
}

fn last_merge() -> Option<LastMerge> {
    Some(LastMerge {
        pr: "281".to_owned(),
        sha: "414d43eb".to_owned(),
        spec: "impl-watch".to_owned(),
        at: 1_791_594_000,
    })
}

fn desk_request(id: &str, desks: DeskSet) -> DeskRequest {
    DeskRequest {
        id: id.to_owned(),
        desks,
        purpose: "負荷の計測 5 回".to_owned(),
        requested: T0 + 20,
    }
}

// ---- 見張り ----

#[test]
fn watch_keeps_waiting_while_working() {
    let mut state = state_with(&[("A", WORKING), ("B", STOP_REQUESTED)]);
    assert_eq!(judged(&watch("A"), &state), None);

    // 机を持っていても・並んでいても、見張りは終わらない。
    state.merge.entry("areka".to_owned()).or_default().holder = granted_holder("A");
    state.requests.push(desk_request("A", DeskSet::Test));
    assert_eq!(judged(&watch("A"), &state), None);
    state.requests.clear();
    hold_test(&mut state, "A");
    hold_sole(&mut state, "A", &["B"]);
    assert_eq!(judged(&watch("A"), &state), None);
}

#[test]
fn watch_ends_with_who_asked_when_a_stop_is_requested() {
    let mut state = state_with(&[("B", STOP_REQUESTED), ("C", WORKING), ("D", WORKING)]);
    // 停止要請の理由は出したときのまま（いまの候補が D に替わっていても C のまま）。
    stop_reason(&mut state, "B", "C");
    state.requests.push(desk_request("D", DeskSet::TestSole));

    assert_eq!(judged(&watch("B"), &state), done("stop requested by C"));
}

#[test]
fn watch_ends_at_once_when_already_stopped() {
    let mut state = state_with(&[("B", STOPPED), ("C", WORKING)]);
    stop_reason(&mut state, "B", "C");

    assert_eq!(judged(&watch("B"), &state), done(ALREADY_STOPPED));
}

#[test]
fn watch_is_gone_when_the_participant_record_is_missing() {
    let state = state_with(&[("B", STOP_REQUESTED)]);

    assert_eq!(judged(&watch("A"), &state), gone("removed"));
}

/// 手で直した状態ファイル: 「停止要請中」なのに理由が無い・誰のものかが空。
/// 見張りは終わり（状態は「作業中」でない）、誰のものかは識別に使えない字 `?` で示す。
#[test]
fn watch_ends_with_a_question_mark_when_the_stop_reason_is_not_recorded() {
    let mut state = state_with(&[("B", STOP_REQUESTED)]);
    assert_eq!(judged(&watch("B"), &state), done("stop requested by ?"));

    stop_reason(&mut state, "B", "");
    assert_eq!(judged(&watch("B"), &state), done("stop requested by ?"));
}

// ---- マージの待ち ----

#[test]
fn merge_keeps_waiting_while_queued() {
    let mut state = state_with(&[("A", WORKING), ("B", WORKING)]);
    state.merge.insert(
        "areka".to_owned(),
        MergeDesk {
            holder: granted_holder("B"),
            queue: vec![merge_request("A")],
            last: last_merge(),
        },
    );

    assert_eq!(judged(&merge("A", "areka"), &state), None);

    // 持ち主が居なくても、並んでいる間は番ではない（番を決めるのは判断の側）。
    state.merge.get_mut("areka").unwrap().holder = None;
    assert_eq!(judged(&merge("A", "areka"), &state), None);
}

#[test]
fn merge_is_granted_with_the_last_merge_on_the_line() {
    let mut state = state_with(&[("A", WORKING), ("B", WORKING)]);
    state.merge.insert(
        "areka".to_owned(),
        MergeDesk {
            holder: granted_holder("A"),
            queue: vec![merge_request("B")],
            last: last_merge(),
        },
    );

    assert_eq!(
        judged(&merge("A", "areka"), &state),
        done("granted merge repo=areka; last: PR#281 414d43eb impl-watch 2026-10-10T01:00:00Z")
    );
}

#[test]
fn merge_is_granted_with_last_none_when_the_repo_has_no_merge_yet() {
    let mut state = state_with(&[("A", WORKING)]);
    state.merge.insert(
        "areka".to_owned(),
        MergeDesk {
            holder: granted_holder("A"),
            ..MergeDesk::default()
        },
    );
    // 別のリポジトリの直前のマージは載せない。
    state.merge.insert(
        "pasta".to_owned(),
        MergeDesk {
            last: last_merge(),
            ..MergeDesk::default()
        },
    );

    assert_eq!(
        judged(&merge("A", "areka"), &state),
        done("granted merge repo=areka; last: none")
    );
}

#[test]
fn merge_is_gone_when_neither_queued_nor_holding_in_this_repo() {
    // 机そのものが無い。
    let mut state = state_with(&[("A", WORKING), ("B", WORKING), ("C", WORKING)]);
    assert_eq!(judged(&merge("A", "areka"), &state), gone("request gone"));

    // この机には他人だけが居る。
    state.merge.insert(
        "areka".to_owned(),
        MergeDesk {
            holder: granted_holder("B"),
            queue: vec![merge_request("C")],
            last: last_merge(),
        },
    );
    assert_eq!(judged(&merge("A", "areka"), &state), gone("request gone"));

    // 別のリポジトリに並んでいる・持っているのは、このリポジトリの待ちには数えない。
    state.merge.insert(
        "pasta".to_owned(),
        MergeDesk {
            queue: vec![merge_request("A")],
            ..MergeDesk::default()
        },
    );
    assert_eq!(judged(&merge("A", "areka"), &state), gone("request gone"));
    state.merge.insert(
        "pasta".to_owned(),
        MergeDesk {
            holder: granted_holder("A"),
            ..MergeDesk::default()
        },
    );
    assert_eq!(judged(&merge("A", "areka"), &state), gone("request gone"));
    assert_eq!(
        judged(&merge("A", "pasta"), &state),
        done("granted merge repo=pasta; last: none")
    );
}

/// 参加者の記録が無ければ、机に名前が残っていても「消えた」（手で直した状態ファイル）。
#[test]
fn merge_is_gone_when_the_participant_record_is_missing() {
    let mut state = state_with(&[("B", WORKING)]);
    state.merge.insert(
        "areka".to_owned(),
        MergeDesk {
            queue: vec![merge_request("A")],
            ..MergeDesk::default()
        },
    );
    assert_eq!(judged(&merge("A", "areka"), &state), gone("request gone"));

    state.merge.get_mut("areka").unwrap().holder = granted_holder("A");
    assert_eq!(judged(&merge("A", "areka"), &state), gone("request gone"));
}

// ---- 机の申し込みの待ち ----

#[test]
fn request_keeps_waiting_while_queued() {
    let mut state = state_with(&[
        ("A", STOPPED),
        ("B", STOPPED),
        ("C", WORKING),
        ("D", WORKING),
    ]);
    hold_test(&mut state, "D");
    hold_sole(&mut state, "D", &["A", "B"]);
    state.requests.push(desk_request("C", DeskSet::Test));

    assert_eq!(judged(&request("C"), &state), None);

    state.test = None;
    state.sole = None;
    assert_eq!(judged(&request("C"), &state), None);
}

#[test]
fn request_is_granted_test_without_a_stopped_list() {
    let mut state = state_with(&[("A", STOPPED), ("C", WORKING), ("D", WORKING)]);
    hold_test(&mut state, "C");
    state.requests.push(desk_request("D", DeskSet::Test));
    assert_eq!(judged(&request("C"), &state), done("granted test"));

    // ほかの識別のひとり占めの止まった一覧は、排他テストの机だけの番の行に載らない。
    hold_sole(&mut state, "D", &["A"]);
    state.requests.clear();
    assert_eq!(judged(&request("C"), &state), done("granted test"));
}

#[test]
fn request_is_granted_test_sole_with_the_stopped_ids_on_the_line() {
    let mut state = state_with(&[
        ("A", STOPPED),
        ("B", STOPPED),
        ("C", WORKING),
        ("D", WORKING),
    ]);
    hold_test(&mut state, "C");
    hold_sole(&mut state, "C", &["A", "B"]);
    state.requests.push(desk_request("D", DeskSet::Test));

    assert_eq!(
        judged(&request("C"), &state),
        done("granted test,sole; stopped: A, B")
    );
}

#[test]
fn request_is_granted_sole_with_stopped_none_when_nobody_had_to_stop() {
    let mut state = state_with(&[("C", WORKING)]);
    hold_sole(&mut state, "C", &[]);
    assert_eq!(
        judged(&request("C"), &state),
        done("granted sole; stopped: none")
    );

    hold_test(&mut state, "C");
    assert_eq!(
        judged(&request("C"), &state),
        done("granted test,sole; stopped: none")
    );
}

#[test]
fn request_is_gone_when_neither_queued_nor_holding() {
    let mut state = state_with(&[("A", WORKING), ("C", WORKING), ("D", WORKING)]);
    assert_eq!(judged(&request("C"), &state), gone("request gone"));

    // 机には他人だけが居る・マージの机を持っていても机の申し込みの番ではない。
    hold_test(&mut state, "D");
    hold_sole(&mut state, "D", &["C"]);
    state.requests.push(desk_request("A", DeskSet::Test));
    state.merge.entry("areka".to_owned()).or_default().holder = granted_holder("C");
    assert_eq!(judged(&request("C"), &state), gone("request gone"));
}

#[test]
fn request_is_gone_when_the_participant_record_is_missing() {
    let mut state = state_with(&[("A", WORKING)]);
    state.requests.push(desk_request("C", DeskSet::Test));
    assert_eq!(judged(&request("C"), &state), gone("request gone"));

    state.requests.clear();
    hold_test(&mut state, "C");
    hold_sole(&mut state, "C", &["A"]);
    assert_eq!(judged(&request("C"), &state), gone("request gone"));
}

// ---- 停止待ち（申込者が排他テストの机を持ち、ほかの参加者が止まるのを待つ） ----

/// 誰のどの待ちも「居る」と答える生死（回収で誰も外れない）。
struct AllPresent;

impl Presence for AllPresent {
    fn is_present(&self, _: &str, _: WaitKind) -> bool {
        true
    }
}

/// `id` が呼んだ 1 回を判断に通す（断られたら失敗）。
fn call(state: &mut State, id: &str, cmd: Command) {
    let applied = plan::apply(state, &cmd, Some(id), T0 + 20, &AllPresent);
    assert_eq!(applied.verdict, Verdict::Applied, "{cmd:?}");
}

fn ask(state: &mut State, id: &str, desks: DeskSet) {
    let cmd = Command::Request {
        id: id.to_owned(),
        name: None,
        repo: "areka".to_owned(),
        desks,
        purpose: "負荷の計測 5 回".to_owned(),
    };
    call(state, id, cmd);
}

/// C が負荷テストを申し込んで机を取り、作業中の A・B に停止要請が出た状態。
fn stop_waiting_c() -> State {
    let mut state = state_with(&[("A", WORKING), ("B", WORKING), ("C", WORKING)]);
    ask(&mut state, "C", DeskSet::TestSole);
    assert_eq!(state.test.as_ref().map(|h| h.id.as_str()), Some("C"));
    state
}

#[test]
fn a_load_request_wait_does_not_end_while_others_have_yet_to_stop() {
    let mut state = stop_waiting_c();
    // 机は持っていても、番はまだ来ていない。
    assert_eq!(judged(&request("C"), &state), None);

    call(&mut state, "A", Command::Stopped { id: "A".to_owned() });
    assert_eq!(judged(&request("C"), &state), None);
}

/// A は停止の報告をせず、全体テストを申し込んで待つことで止まっていると数えられる。
#[test]
fn a_started_load_test_lists_the_test_waiter_and_then_hands_it_the_desk() {
    let mut state = stop_waiting_c();
    ask(&mut state, "A", DeskSet::Test);
    assert_eq!(judged(&request("C"), &state), None);

    call(&mut state, "B", Command::Stopped { id: "B".to_owned() });

    assert_eq!(
        judged(&request("C"), &state),
        done("granted test,sole; stopped: A, B")
    );
    assert_eq!(judged(&request("A"), &state), None);

    let give_back = Command::Return {
        id: "C".to_owned(),
        desks: None,
    };
    call(&mut state, "C", give_back);

    assert_eq!(judged(&request("A"), &state), done("granted test"));
}

#[test]
fn a_load_request_wait_is_gone_when_the_stop_waiting_requester_cancels_or_returns() {
    let id = || "C".to_owned();
    let ways_out = [
        Command::Cancel { id: id() },
        Command::Return {
            id: id(),
            desks: None,
        },
    ];
    for way_out in ways_out {
        let mut state = stop_waiting_c();
        call(&mut state, "C", way_out.clone());

        assert_eq!(
            judged(&request("C"), &state),
            gone("request gone"),
            "{way_out:?}"
        );
    }
}

// ---- 再開の待ち ----

#[test]
fn resume_keeps_waiting_while_stopped() {
    let mut state = state_with(&[("A", STOPPED), ("C", WORKING)]);
    stop_reason(&mut state, "A", "C");

    assert_eq!(judged(&resume("A"), &state), None);
}

/// 止まっている間に停止要請が取り消されて出し直された・「止まった」をまだ報告していない。
#[test]
fn resume_ends_with_who_asked_when_the_stop_is_requested_again() {
    let mut state = state_with(&[("B", STOP_REQUESTED), ("C", WORKING), ("D", WORKING)]);
    // 誰のものかは、記録された停止要請の理由から取る（いまの候補が D に替わっていても C のまま）。
    stop_reason(&mut state, "B", "C");
    state.requests.push(desk_request("D", DeskSet::TestSole));

    assert_eq!(
        judged(&resume("B"), &state),
        done("stop requested again by C")
    );
}

/// 見張りと同じく、理由が無い・誰のものかが空の停止要請（手で直した状態ファイル）は `?` で示す。
#[test]
fn resume_ends_with_a_question_mark_when_the_stop_reason_is_not_recorded() {
    let mut state = state_with(&[("B", STOP_REQUESTED)]);
    let asked_again = || done("stop requested again by ?");
    assert_eq!(judged(&resume("B"), &state), asked_again());

    stop_reason(&mut state, "B", "");
    assert_eq!(judged(&resume("B"), &state), asked_again());
}

#[test]
fn resume_ends_when_back_to_work() {
    let state = state_with(&[("A", WORKING), ("B", STOPPED)]);

    assert_eq!(judged(&resume("A"), &state), done("resumed"));
}

#[test]
fn resume_is_gone_when_the_participant_record_is_missing() {
    let state = state_with(&[("B", STOPPED)]);

    assert_eq!(judged(&resume("A"), &state), gone("removed"));
}

// ---- 状態ファイルが無い・値が ASCII でない ----

/// 状態ファイルが無い（`clear` や退避の改名の一瞬を含む）は、4 種とも「消えた」。
#[test]
fn every_kind_is_gone_when_there_is_no_state_file() {
    assert_eq!(judge(&watch("A"), None), gone("removed"));
    assert_eq!(judge(&merge("A", "areka"), None), gone("request gone"));
    assert_eq!(judge(&request("A"), None), gone("request gone"));
    assert_eq!(judge(&resume("A"), None), gone("removed"));
}

/// 手で直した状態ファイルから ASCII の外の識別・リポジトリ・spec が来ても、行は ASCII のまま。
#[test]
fn lines_stay_ascii_when_hand_edited_values_are_not_ascii() {
    let mut state = state_with(&[("A", WORKING), ("B", STOP_REQUESTED)]);
    stop_reason(&mut state, "B", "係");
    assert_eq!(
        judged(&watch("B"), &state),
        done("stop requested by \\u{4fc2}")
    );
    assert_eq!(
        judged(&resume("B"), &state),
        done("stop requested again by \\u{4fc2}")
    );

    let mut last = last_merge();
    last.as_mut().unwrap().spec = "係".to_owned();
    state.merge.insert(
        "倉".to_owned(),
        MergeDesk {
            holder: granted_holder("A"),
            queue: Vec::new(),
            last,
        },
    );
    assert_eq!(
        judged(&merge("A", "倉"), &state),
        done("granted merge repo=\\u{5009}; last: PR#281 414d43eb \\u{4fc2} 2026-10-10T01:00:00Z")
    );

    hold_test(&mut state, "A");
    hold_sole(&mut state, "A", &["係", "B"]);
    assert_eq!(
        judged(&request("A"), &state),
        done("granted test,sole; stopped: \\u{4fc2}, B")
    );
}
