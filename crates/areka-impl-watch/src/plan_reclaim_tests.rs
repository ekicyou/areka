//! 回収・待ちの記録・周期の一回りの決定論テスト。時刻と生死は引数で渡し、眠らない。
//!
//! 生死は偽の口（[`FakePresence`]）で、「居ない」は名指ししたものだけ。「作業中」の参加者の回収は
//! `WaitKind::Watch` の答えで決まり、ほかの種類の答えは、「作業中」でない参加者と見張りを立て直す
//! 前の参加者の回収と、待ちの記録の抹消に使う。

use super::test_support::{
    FakePresence, PID, PURPOSE, REPO, applied, ask_to_stop, give_back, granted, hold_load,
    hold_merge, hold_running_load, hold_test, load_done, merge, merge_granted, merge_requested,
    merged, queue_load, queue_merge, queue_request, queue_stop_waiting, resumed, returned, run,
    state_with, stop_for, stop_phase_started, test_freed, test_freed_record, wait_record,
    wait_registered,
};
use super::{Applied, Command, Event, apply};
use crate::state::{
    DeskSet, MergeDesk, ParticipantStatus, Recent, RecentKind, State, WaitKind, WaitRecord,
};
use crate::test_support::{T0, merge_holder, sole_holder, test_holder};

/// 周期の一回りを 1 回呼ぶ。
fn tick(state: &mut State, caller: Option<&str>, now: u64, presence: &FakePresence) -> Applied {
    apply(state, &Command::Tick, caller, now, presence)
}

/// その識別の見張りだけが居ない机。
fn no_watch(ids: &[&str]) -> FakePresence {
    ids.iter()
        .fold(FakePresence::all_present(), |presence, id| {
            presence.absent(id, WaitKind::Watch)
        })
}

fn register(id: &str, kind: WaitKind, pid: u32, since: u64) -> Command {
    Command::RegisterWait {
        record: WaitRecord {
            pid,
            since,
            ..wait_record(id, kind)
        },
    }
}

fn unregister(id: &str, kind: WaitKind) -> Command {
    Command::UnregisterWait {
        id: id.to_owned(),
        kind,
    }
}

/// 見張りの居ない「作業中」の参加者の回収。
fn reclaimed(id: &str) -> Event {
    reclaimed_for(id, "watch absent")
}

fn reclaimed_for(id: &str, why: &'static str) -> Event {
    Event::Reclaimed {
        id: id.to_owned(),
        why,
    }
}

/// 見張りの居ない「作業中」の参加者の回収の「最近の出来事」1 件。
fn reclaim_record(id: &str, at: u64) -> Recent {
    reclaim_record_for(id, "watch absent", at)
}

fn reclaim_record_for(id: &str, why: &str, at: u64) -> Recent {
    Recent {
        at,
        kind: RecentKind::Reclaimed,
        id: Some(id.to_owned()),
        detail: why.to_owned(),
    }
}

fn wait_removed(id: &str, kind: WaitKind, why: &'static str) -> Event {
    Event::WaitRemoved {
        id: id.to_owned(),
        kind,
        why,
    }
}

/// その識別の待ちの記録の種類の一覧（記録の並びの順）。
fn kinds(state: &State, id: &str) -> Vec<WaitKind> {
    let of_id = state.waits.iter().filter(|wait| wait.id == id);
    of_id.map(|wait| wait.kind).collect()
}

fn ids(state: &State) -> Vec<&str> {
    state.participants.keys().map(String::as_str).collect()
}

#[test]
fn a_merge_holder_without_a_watch_is_reclaimed_and_the_next_holder_comes_in_the_same_call() {
    // A は areka の机を持ったまま、C の持つ排他テストの机を申し込み、その待ちを走らせている。
    // B は areka を待つ。A の見張りだけが居ない（申し込みの待ちのプロセスは生きている＝待ちは
    // 居る印にならない）。
    let mut state = state_with(&["A", "B", "C"]);
    hold_merge(&mut state, "areka", "A");
    queue_merge(&mut state, "areka", "B", T0 + 1);
    hold_test(&mut state, "C");
    queue_request(&mut state, "A", DeskSet::Test, T0 + 2);
    state.waits.push(wait_record("A", WaitKind::Request));

    let got = tick(&mut state, Some("B"), T0 + 10, &no_watch(&["A"]));

    // A の机・申し込み（マージの机も排他テストの机の申し込みも）・待ちの記録（見張りも申し込みの
    // 待ちも）・参加者の記録が消え、回収が「最近の出来事」に識別・理由・時刻つきで残る。空いた机の
    // 次の番は同じ呼び出しで B に来る。
    let mut expected = state_with(&["B", "C"]);
    expected.merge.insert(
        "areka".to_owned(),
        MergeDesk {
            holder: merge_holder("B", T0 + 1, T0 + 10),
            ..MergeDesk::default()
        },
    );
    hold_test(&mut expected, "C");
    expected.recent = vec![reclaim_record("A", T0 + 10)];
    assert_eq!(state, expected);
    let events = vec![reclaimed("A"), merge_granted("B", "areka")];
    assert_eq!(got, applied(true, events));
}

#[test]
fn a_load_holder_without_a_watch_is_reclaimed_and_the_others_go_on_in_the_same_call() {
    // A が負荷テスト（排他テストの机とひとり占め）を持ち、B はそのために止まっている。C はマージを
    // 待っている。
    let mut state = state_with(&["A", "B", "C"]);
    hold_load(&mut state, "A", &["B"]);
    stop_for(&mut state, "B", "A");
    queue_merge(&mut state, REPO, "C", T0 + 1);

    let got = tick(&mut state, Some("C"), T0 + 10, &no_watch(&["A"]));

    // 2 つの机が外れ、排他テストの机は訳 `reclaimed` で空く。負荷テストが無くなったので、同じ
    // 呼び出しで B が再開し、C にマージの番が来る。
    let mut expected = state_with(&["B", "C"]);
    let b = expected.participants.get_mut("B").expect("B が居る");
    b.since = T0 + 10;
    b.awaiting_watch_since = Some(T0 + 10);
    expected.merge.insert(
        REPO.to_owned(),
        MergeDesk {
            holder: merge_holder("C", T0 + 1, T0 + 10),
            ..MergeDesk::default()
        },
    );
    expected.recent = vec![
        reclaim_record("A", T0 + 10),
        test_freed_record("A", "reclaimed", T0 + 10),
    ];
    assert_eq!(state, expected);
    let events = vec![
        test_freed("A", "reclaimed"),
        reclaimed("A"),
        resumed("B", "no-sole"),
        merge_granted("C", REPO),
    ];
    assert_eq!(got, applied(true, events));
}

#[test]
fn reclaiming_the_merge_holder_lets_the_waiting_load_test_start_in_the_same_call() {
    // C は排他テストの机を取っている。B が止まっていても、A がマージの机を持っている間は始まらない。
    let mut state = state_with(&["A", "B", "C"]);
    hold_merge(&mut state, REPO, "A");
    queue_stop_waiting(&mut state, "C", T0 + 1);
    stop_for(&mut state, "B", "C");

    let got = tick(&mut state, Some("C"), T0 + 10, &no_watch(&["A"]));

    assert_eq!(ids(&state), ["B", "C"]);
    let test = test_holder("C", PURPOSE, T0, T0);
    let sole = sole_holder("C", PURPOSE, T0 + 1, T0 + 10, false, &["B"]);
    assert_eq!((state.test, state.sole), (test, sole));
    assert!(state.requests.is_empty());
    let grant = granted("C", DeskSet::TestSole, &["B"]);
    assert_eq!(got, applied(true, vec![reclaimed("A"), grant]));
}

#[test]
fn an_ordinary_command_reclaims_first_then_works_then_replans() {
    // 見張りの居ない A が areka の机を持っている。B が申し込む。
    let mut state = state_with(&["A", "B"]);
    hold_merge(&mut state, REPO, "A");
    let cmd = merge("B", REPO, false);

    let got = apply(&mut state, &cmd, Some("B"), T0 + 10, &no_watch(&["A"]));

    // 回収 → 申し込み → 番の決め直しの順なので、B は並んだ同じ呼び出しで持ち主になる。
    assert_eq!(ids(&state), ["B"]);
    assert_eq!(
        state.merge[REPO].holder,
        merge_holder("B", T0 + 10, T0 + 10)
    );
    let events = vec![
        reclaimed("A"),
        merge_requested("B", REPO, false),
        merge_granted("B", REPO),
    ];
    assert_eq!(got, applied(true, events));
}

#[test]
fn the_caller_is_not_reclaimed_in_its_own_call() {
    // A も B も見張りが居ない。呼んだ識別だけが残る（開発者の呼び出し＝識別なしでは両方消える）。
    // 残った者の見張りの記録は、殺された待ちの記録として消える。
    let absent = "absent";
    let cases = [
        (
            Some("A"),
            vec!["A"],
            vec![reclaimed("B"), wait_removed("A", WaitKind::Watch, absent)],
        ),
        (
            Some("B"),
            vec!["B"],
            vec![reclaimed("A"), wait_removed("B", WaitKind::Watch, absent)],
        ),
        (None, vec![], vec![reclaimed("A"), reclaimed("B")]),
    ];
    for (caller, left, events) in cases {
        let mut state = state_with(&["A", "B"]);

        let got = tick(&mut state, caller, T0 + 10, &no_watch(&["A", "B"]));

        assert_eq!(ids(&state), left, "{caller:?}");
        assert_eq!(state.waits, vec![], "{caller:?}");
        assert_eq!(got, applied(true, events), "{caller:?}");
    }
}

#[test]
fn the_stop_requested_the_stopped_and_the_awaiting_are_not_reclaimed() {
    // C の負荷テストが走っている（走っている印つき＝誰にも停止要請を出さない）。A は停止要請中、
    // B は止まった、D は再開してから見張りを立て直すまでの印つき。3 人とも見張りは終わっていて、
    // その記録も無い。
    let mut state = state_with(&["A", "B", "C", "D"]);
    hold_running_load(&mut state, "C");
    ask_to_stop(&mut state, "A", "C");
    stop_for(&mut state, "B", "C");
    state
        .participants
        .get_mut("D")
        .expect("D が居る")
        .awaiting_watch_since = Some(T0 + 1);
    state.waits.retain(|wait| wait.id == "C");
    let before = state.clone();

    // 開発者の呼び出し（識別なし）でも、ほかの参加者の呼び出しでも回収しない。
    for caller in [None, Some("C")] {
        let got = tick(&mut state, caller, T0 + 10, &no_watch(&["A", "B", "D"]));

        assert_eq!(state, before, "{caller:?}");
        assert_eq!(got, applied(false, vec![]), "{caller:?}");
    }
}

/// A が「停止要請中」か「止まった」で、C の負荷テストの記録（走っている印つき＝番の決め直しは何も
/// しない）が済むのを待つ場面。
#[derive(Debug)]
struct Halted {
    /// 「止まった」（偽なら「停止要請中」）。
    stopped: bool,
    /// 番を待つ申し込み: 全体テスト（`Request`）か、2 つ目のリポジトリのマージ（`Merge`）。
    turn: Option<WaitKind>,
    /// A の待ちの記録と、そのプロセスが居るか。
    waits: Vec<(WaitKind, bool)>,
}

/// A がマージを待つリポジトリ。B の待つ [`REPO`] より後ろに並ぶ綴りにして、最初の机だけを見る
/// 誤りを見つける。
const SECOND_REPO: &str = "wintf";

impl Halted {
    /// A の外れた後の姿。
    fn state_without_a(&self) -> State {
        let mut state = state_with(&["B", "C"]);
        hold_running_load(&mut state, "C");
        if self.turn == Some(WaitKind::Merge) {
            queue_merge(&mut state, REPO, "B", T0 + 1);
            state.merge.entry(SECOND_REPO.to_owned()).or_default();
        }
        state
    }

    fn state(&self) -> State {
        let mut state = self.state_without_a();
        let alone = state_with(&["A"]);
        state.participants.extend(alone.participants);
        if self.stopped {
            stop_for(&mut state, "A", "C");
        } else {
            ask_to_stop(&mut state, "A", "C");
        }
        match self.turn {
            Some(WaitKind::Merge) => queue_merge(&mut state, SECOND_REPO, "A", T0 + 1),
            Some(_) => queue_request(&mut state, "A", DeskSet::Test, T0 + 1),
            None => {}
        }
        let records = self.waits.iter().map(|(kind, _)| wait_record("A", *kind));
        state.waits.extend(records);
        state
    }

    /// 記録の無い種類は「居ない」。
    fn presence(&self) -> FakePresence {
        let all = [
            WaitKind::Watch,
            WaitKind::Merge,
            WaitKind::Request,
            WaitKind::Resume,
        ];
        let absent = |kind: &WaitKind| !self.waits.contains(&(*kind, true));
        all.into_iter()
            .filter(absent)
            .fold(FakePresence::all_present(), |presence, kind| {
                presence.absent("A", kind)
            })
    }
}

#[test]
fn a_halted_participant_whose_fitting_waits_are_all_dead_is_reclaimed() {
    use WaitKind::{Merge, Request, Resume, Watch};
    // （止まった, 番を待つ申し込み, 待ちの記録とプロセスの有無）
    let cases = [
        (true, None, vec![(Resume, false)]),
        (false, Some(Request), vec![(Request, false)]),
        (true, Some(Request), vec![(Request, false)]),
        (true, Some(Request), vec![(Resume, false), (Request, false)]),
        (false, Some(Merge), vec![(Merge, false)]),
        (true, Some(Merge), vec![(Resume, false), (Merge, false)]),
        // 当てはまらない種類のプロセスは、居ても居る印にならない。
        (true, None, vec![(Watch, true), (Resume, false)]),
        (true, None, vec![(Resume, false), (Request, true)]),
        (false, Some(Request), vec![(Merge, true), (Request, false)]),
        (false, Some(Request), vec![(Resume, true), (Request, false)]),
    ];
    for (stopped, turn, waits) in cases {
        let scene = Halted {
            stopped,
            turn,
            waits,
        };
        // 開発者の呼び出し（識別なし）でも、ほかの参加者の呼び出しでも外れる。
        for caller in [None, Some("B")] {
            let mut state = scene.state();

            let got = tick(&mut state, caller, T0 + 10, &scene.presence());

            // 申し込みも、当てはまらない種類の記録も、参加者の記録と一緒に消える。
            let mut expected = scene.state_without_a();
            expected.recent = vec![reclaim_record_for("A", "wait absent", T0 + 10)];
            assert_eq!(state, expected, "{scene:?} {caller:?}");
            let events = vec![reclaimed_for("A", "wait absent")];
            assert_eq!(got, applied(true, events), "{scene:?} {caller:?}");
        }
    }
}

#[test]
fn a_halted_participant_without_a_dead_fitting_wait_is_not_reclaimed() {
    use WaitKind::{Merge, Request, Resume, Watch};
    let cases = [
        // 記録が無い。
        (false, None, vec![]),
        (false, Some(Request), vec![]),
        (true, None, vec![]),
        (true, Some(Request), vec![]),
        (false, Some(Merge), vec![]),
        // 当てはまる待ちのどれかが生きている。
        (true, None, vec![(Resume, true)]),
        (false, Some(Request), vec![(Request, true)]),
        (true, Some(Request), vec![(Resume, false), (Request, true)]),
        (true, Some(Request), vec![(Resume, true), (Request, false)]),
        (false, Some(Merge), vec![(Merge, true)]),
        (true, Some(Merge), vec![(Resume, false), (Merge, true)]),
        // 当てはまらない種類の古い記録だけが残る。
        (
            false,
            None,
            vec![
                (Watch, false),
                (Merge, false),
                (Request, false),
                (Resume, false),
            ],
        ),
        (
            false,
            Some(Request),
            vec![(Watch, false), (Merge, false), (Resume, false)],
        ),
        (
            true,
            None,
            vec![(Watch, false), (Merge, false), (Request, false)],
        ),
        (true, Some(Request), vec![(Watch, false), (Merge, false)]),
    ];
    for (stopped, turn, waits) in cases {
        let scene = Halted {
            stopped,
            turn,
            waits,
        };
        let mut state = scene.state();
        let mut expected = state.clone();

        let got = tick(&mut state, Some("B"), T0 + 10, &scene.presence());

        // 消えるのは、殺された待ちの記録だけ。
        let dead: Vec<_> = scene.waits.iter().filter(|(_, alive)| !alive).collect();
        expected
            .waits
            .retain(|wait| wait.id != "A" || !dead.contains(&&(wait.kind, false)));
        assert_eq!(state, expected, "{scene:?}");
        let removed = |(kind, _): &&(WaitKind, bool)| wait_removed("A", *kind, "absent");
        let events: Vec<_> = dead.iter().map(removed).collect();
        assert_eq!(got, applied(!dead.is_empty(), events), "{scene:?}");

        // 記録が消えた後の呼び出しでも外れない。
        let got = tick(&mut state, None, T0 + 20, &scene.presence());
        assert_eq!(state, expected, "{scene:?}");
        assert_eq!(got, applied(false, vec![]), "{scene:?}");
    }
}

#[test]
fn a_halted_merge_waiter_whose_wait_is_dead_is_reclaimed_and_the_next_waiter_gets_the_desk() {
    // 停止要請を受けた後にマージを申し込んだ A が、番を待つ間に落ちた。残ると、C が返した後に
    // マージの番が A に来て、B の番がいつまでも来ない。
    let mut state = state_with(&["A", "B", "C"]);
    hold_load(&mut state, "C", &[]);
    ask_to_stop(&mut state, "A", "C");
    queue_merge(&mut state, REPO, "A", T0 + 1);
    queue_merge(&mut state, REPO, "B", T0 + 2);
    state.waits.retain(|wait| wait.id != "A");
    state.waits.push(wait_record("A", WaitKind::Merge));
    let presence = no_watch(&["A"]).absent("A", WaitKind::Merge);

    let got = apply(&mut state, &load_done("C"), Some("C"), T0 + 10, &presence);

    let events = vec![
        reclaimed_for("A", "wait absent"),
        test_freed("C", "returned"),
        returned("C", DeskSet::TestSole),
        merge_granted("B", REPO),
    ];
    assert_eq!(got, applied(true, events));
    assert_eq!(ids(&state), ["B", "C"]);
}

#[test]
fn a_halted_caller_whose_waits_are_dead_is_not_reclaimed_in_its_own_call() {
    use WaitKind::{Request, Resume};
    for (stopped, turn, kind) in [(true, None, Resume), (false, Some(Request), Request)] {
        let scene = Halted {
            stopped,
            turn,
            waits: vec![(kind, false)],
        };
        let mut state = scene.state();
        let mut expected = state.clone();

        let got = tick(&mut state, Some("A"), T0 + 10, &scene.presence());

        expected.waits.retain(|wait| wait.id != "A");
        assert_eq!(state, expected, "{scene:?}");
        let events = vec![wait_removed("A", kind, "absent")];
        assert_eq!(got, applied(true, events), "{scene:?}");
    }
}

/// L が停止待ちで、B は止まり、C は停止要請中で今のタスクを進めている。L 自身の状態は `own`。
/// 返すのは、L の落ちた後の生死と、回収の訳。
fn dead_stop_waiting_requester(
    state: &mut State,
    own: ParticipantStatus,
) -> (FakePresence, &'static str) {
    queue_stop_waiting(state, "L", T0 + 1);
    stop_for(state, "B", "L");
    ask_to_stop(state, "C", "L");
    state
        .waits
        .retain(|wait| !["B", "C"].contains(&wait.id.as_str()));
    state.waits.push(wait_record("B", WaitKind::Resume));
    state.waits.push(wait_record("L", WaitKind::Request));
    let presence = no_watch(&["B", "C", "L"]).absent("L", WaitKind::Request);
    match own {
        ParticipantStatus::Working => return (presence, "watch absent"),
        // 前の負荷テストのために止められたまま申し込んだ姿。
        ParticipantStatus::StopRequested => ask_to_stop(state, "L", "Z"),
        ParticipantStatus::Stopped => stop_for(state, "L", "Z"),
    }
    state
        .waits
        .retain(|wait| (wait.id.as_str(), wait.kind) != ("L", WaitKind::Watch));
    (presence, "wait absent")
}

const STATUSES: [ParticipantStatus; 3] = [
    ParticipantStatus::Working,
    ParticipantStatus::StopRequested,
    ParticipantStatus::Stopped,
];

#[test]
fn reclaiming_the_stop_waiting_requester_resumes_everyone_when_no_load_test_is_next() {
    for own in STATUSES {
        let mut state = state_with(&["B", "C", "L", "P"]);
        let (presence, why) = dead_stop_waiting_requester(&mut state, own);
        queue_request(&mut state, "P", DeskSet::Test, T0 + 2);

        let got = tick(&mut state, Some("P"), T0 + 10, &presence);

        // 机と申し込みが外れ、同じ呼び出しで B と C が再開し、待っていた P に机が渡る。
        let events = vec![
            test_freed("L", "reclaimed"),
            reclaimed_for("L", why),
            resumed("B", "no-sole"),
            resumed("C", "no-sole"),
            granted("P", DeskSet::Test, &[]),
        ];
        assert_eq!(got, applied(true, events), "{own:?}");
        assert_eq!(ids(&state), ["B", "C", "P"], "{own:?}");
        assert!(state.requests.is_empty(), "{own:?}");
        let test = test_holder("P", PURPOSE, T0 + 2, T0 + 10);
        assert_eq!((&state.test, &state.sole), (&test, &None), "{own:?}");
        let recent = vec![
            reclaim_record_for("L", why, T0 + 10),
            test_freed_record("L", "reclaimed", T0 + 10),
        ];
        assert_eq!(state.recent, recent, "{own:?}");
        assert!(state.waits.iter().all(|wait| wait.id != "L"), "{own:?}");
    }
}

#[test]
fn reclaiming_the_stop_waiting_requester_hands_the_desk_to_the_next_load_test() {
    for own in STATUSES {
        let mut state = state_with(&["B", "C", "L", "N"]);
        let (presence, why) = dead_stop_waiting_requester(&mut state, own);
        queue_load(&mut state, "N", T0 + 2);

        let got = tick(&mut state, Some("N"), T0 + 10, &presence);

        // 誰も再開せず、停止要請の理由の主だけが N に替わる。
        let events = vec![
            test_freed("L", "reclaimed"),
            reclaimed_for("L", why),
            stop_phase_started("N"),
            granted("N", DeskSet::Test, &[]),
        ];
        assert_eq!(got, applied(true, events), "{own:?}");
        assert_eq!(ids(&state), ["B", "C", "N"], "{own:?}");
        let test = test_holder("N", PURPOSE, T0 + 2, T0 + 10);
        assert_eq!((&state.test, &state.sole), (&test, &None), "{own:?}");
        let halted = [
            ("B", ParticipantStatus::Stopped),
            ("C", ParticipantStatus::StopRequested),
        ];
        for (id, status) in halted {
            let participant = &state.participants[id];
            let by = participant.stop_reason.as_ref().map(|r| r.by.as_str());
            let expected = (status, Some("N"));
            assert_eq!((participant.status, by), expected, "{own:?} {id}");
        }
    }
}

#[test]
fn reclaiming_the_last_unstopped_waiter_of_a_sole_test_starts_it_in_the_same_call() {
    // S のひとり占めだけの申し込みが先頭。全体テストを待つ A は止まっていると数えないので、A が
    // 残ると、返った机は A に渡り、S は始まらない。
    let mut state = state_with(&["A", "B", "S"]);
    queue_request(&mut state, "S", DeskSet::Sole, T0 + 1);
    hold_test(&mut state, "B");
    ask_to_stop(&mut state, "B", "S");
    ask_to_stop(&mut state, "A", "S");
    queue_request(&mut state, "A", DeskSet::Test, T0 + 2);
    state.waits.retain(|wait| wait.id == "S");
    state.waits.push(wait_record("A", WaitKind::Request));
    let presence = no_watch(&["A", "B"]).absent("A", WaitKind::Request);
    let cmd = Command::Stopped { id: "B".to_owned() };

    let got = apply(&mut state, &cmd, Some("B"), T0 + 10, &presence);

    let events = vec![
        reclaimed_for("A", "wait absent"),
        Event::Stopped { id: "B".to_owned() },
        test_freed("B", "stopped"),
        granted("S", DeskSet::Sole, &["B"]),
    ];
    assert_eq!(got, applied(true, events));
    assert_eq!(ids(&state), ["B", "S"]);
}

#[test]
fn a_load_holder_with_the_awaiting_mark_and_no_watch_is_not_reclaimed() {
    // 止まっていた A が番を受けて「作業中」へ戻った直後: 印つきで、見張りはまだ立て直していない。
    // B は A の負荷テストのために止まっている。
    let mut state = state_with(&["A", "B"]);
    hold_load(&mut state, "A", &["B"]);
    stop_for(&mut state, "B", "A");
    state
        .participants
        .get_mut("A")
        .expect("A が居る")
        .awaiting_watch_since = Some(T0);
    state.waits.retain(|wait| wait.id == "B");
    let before = state.clone();

    let got = tick(&mut state, Some("B"), T0 + 10, &no_watch(&["A"]));

    // 負荷テストの最中に持ち主が外れない。
    assert_eq!(state, before);
    assert_eq!(got, applied(false, vec![]));
}

/// 番を待ったまま再開した A は、番が来るまで見張りを立て直さない。その間に落ちて残ると、A に机が
/// 渡ったまま誰も返さず、B の番が来ない。
#[test]
fn an_awaiting_participant_whose_turn_wait_is_dead_is_reclaimed_and_the_next_waiter_goes_on() {
    use WaitKind::{Merge, Request};
    for kind in [Request, Merge] {
        let mut state = state_with(&["A", "B", "C"]);
        if kind == Request {
            hold_test(&mut state, "C");
            queue_request(&mut state, "A", DeskSet::Test, T0 + 1);
            queue_request(&mut state, "B", DeskSet::Test, T0 + 2);
        } else {
            hold_merge(&mut state, REPO, "C");
            queue_merge(&mut state, REPO, "A", T0 + 1);
            queue_merge(&mut state, REPO, "B", T0 + 2);
        }
        let a = state.participants.get_mut("A").expect("A が居る");
        a.awaiting_watch_since = Some(T0 + 3);
        state.waits.retain(|wait| wait.id != "A");
        state.waits.push(wait_record("A", kind));

        // 番の待ちが生きている間と、A 自身の呼び出しでは外れない。
        let alive = no_watch(&["A"]);
        let dead = no_watch(&["A"]).absent("A", kind);
        for (caller, presence) in [(Some("B"), &alive), (Some("A"), &dead)] {
            let mut kept = state.clone();
            tick(&mut kept, caller, T0 + 10, presence);
            assert_eq!(kept.participants, state.participants, "{kind:?} {caller:?}");
            assert_eq!(kept.requests, state.requests, "{kind:?} {caller:?}");
            assert_eq!(kept.merge, state.merge, "{kind:?} {caller:?}");
        }

        let got = tick(&mut state, Some("B"), T0 + 10, &dead);
        let events = vec![reclaimed_for("A", "wait absent")];
        assert_eq!(got, applied(true, events), "{kind:?}");
        assert_eq!(ids(&state), ["B", "C"], "{kind:?}");

        let done = if kind == Request {
            give_back("C", None)
        } else {
            merged("C")
        };
        run(&mut state, &done, Some("C"), T0 + 11);
        let holder = if kind == Request {
            state.test.map(|holder| holder.id)
        } else {
            state.merge[REPO].holder.as_ref().map(|h| h.id.clone())
        };
        assert_eq!(holder.as_deref(), Some("B"), "{kind:?}");
    }
}

#[test]
fn an_awaiting_participant_whose_watch_is_present_loses_only_the_mark() {
    let mut state = state_with(&["A", "B"]);
    state
        .participants
        .get_mut("A")
        .expect("A が居る")
        .awaiting_watch_since = Some(T0 + 1);
    let mut expected = state.clone();

    let got = run(&mut state, &Command::Tick, Some("B"), T0 + 10);

    expected
        .participants
        .get_mut("A")
        .expect("A が居る")
        .awaiting_watch_since = None;
    assert_eq!(state, expected);
    assert_eq!(got, applied(true, vec![]));

    // 印が消えた後は、見張りが居なくなれば回収される。
    let got = tick(&mut state, Some("B"), T0 + 20, &no_watch(&["A"]));
    assert_eq!(ids(&state), ["B"]);
    assert_eq!(got, applied(true, vec![reclaimed("A")]));
}

#[test]
fn reclaim_records_come_newest_first_with_their_times() {
    let mut state = state_with(&["A", "B", "C"]);

    tick(&mut state, Some("C"), T0 + 10, &no_watch(&["A"]));
    tick(&mut state, Some("C"), T0 + 20, &no_watch(&["A", "B"]));

    assert_eq!(
        state.recent,
        vec![reclaim_record("B", T0 + 20), reclaim_record("A", T0 + 10)]
    );
}

#[test]
fn a_killed_wait_record_disappears_and_its_request_stays() {
    // A は B の持つ机を待っていて、その待ちのプロセスが殺された（ロックが解かれている）。
    let mut state = state_with(&["A", "B"]);
    hold_merge(&mut state, REPO, "B");
    queue_merge(&mut state, REPO, "A", T0 + 1);
    state.waits.push(wait_record("A", WaitKind::Merge));
    state.waits.push(wait_record("B", WaitKind::Merge));
    let mut expected = state.clone();
    let presence = FakePresence::all_present().absent("A", WaitKind::Merge);

    let got = tick(&mut state, Some("B"), T0 + 10, &presence);

    // 消えるのは、その識別の、その種類の記録だけ。A の見張りの記録も B のマージの待ちの記録も
    // 残る。申し込みと参加者の記録も残る（待ちを始め直せば引き継ぐ）。
    expected
        .waits
        .retain(|wait| (wait.id.as_str(), wait.kind) != ("A", WaitKind::Merge));
    assert_eq!(state, expected);
    assert_eq!(state.waits.len(), 3);
    let removed = wait_removed("A", WaitKind::Merge, "absent");
    assert_eq!(got, applied(true, vec![removed]));
}

#[test]
fn registering_a_wait_puts_its_record_and_the_same_kind_replaces_it() {
    let mut state = state_with(&["A"]);
    let registered = || applied(true, vec![wait_registered("A", WaitKind::Merge)]);

    let cmd = register("A", WaitKind::Merge, 10, T0 + 1);
    let got = run(&mut state, &cmd, Some("A"), T0 + 1);
    assert_eq!(got, registered());

    // 待ちを始め直すと、同じ識別・同じ種類の記録がその場で置き換わる。
    let again = register("A", WaitKind::Merge, 11, T0 + 5);
    let got = run(&mut state, &again, Some("A"), T0 + 5);
    assert_eq!(got, registered());
    let merge_wait = WaitRecord {
        pid: 11,
        since: T0 + 5,
        ..wait_record("A", WaitKind::Merge)
    };
    assert_eq!(
        state.waits,
        vec![wait_record("A", WaitKind::Watch), merge_wait]
    );

    // 同じ記録をもう一度登録しても何も変わらない。
    let got = run(&mut state, &again, Some("A"), T0 + 5);
    assert_eq!(got, applied(false, vec![]));
}

#[test]
fn wait_records_of_one_identity_and_different_kinds_stand_side_by_side() {
    let mut state = state_with(&["A", "B"]);
    for kind in [WaitKind::Merge, WaitKind::Request, WaitKind::Resume] {
        run(&mut state, &register("A", kind, PID, T0), Some("A"), T0);
        run(&mut state, &register("B", kind, PID, T0), Some("B"), T0);
    }
    let all = [
        WaitKind::Watch,
        WaitKind::Merge,
        WaitKind::Request,
        WaitKind::Resume,
    ];
    assert_eq!(kinds(&state, "A"), all);
    assert_eq!(kinds(&state, "B"), all);

    // 抹消も、その識別の、その種類の記録だけ。
    let got = run(
        &mut state,
        &unregister("A", WaitKind::Request),
        Some("A"),
        T0,
    );

    assert_eq!(
        kinds(&state, "A"),
        [WaitKind::Watch, WaitKind::Merge, WaitKind::Resume]
    );
    assert_eq!(kinds(&state, "B"), all);
    let removed = wait_removed("A", WaitKind::Request, "ended");
    assert_eq!(got, applied(true, vec![removed]));
}

#[test]
fn unregistering_a_wait_that_is_not_there_changes_nothing() {
    for cmd in [
        unregister("A", WaitKind::Merge),
        unregister("Z", WaitKind::Watch),
    ] {
        let mut state = state_with(&["A", "B"]);
        let before = state.clone();

        let got = run(&mut state, &cmd, Some("A"), T0 + 10);

        assert_eq!(state, before, "{cmd:?}");
        assert_eq!(got, applied(false, vec![]), "{cmd:?}");
    }
}

#[test]
fn a_registration_is_never_removed_by_the_reclaim_of_the_same_call() {
    // 殺された前の待ちの記録が残っていて、生死の口がまだ「居ない」と答える場合でも、回収は登録より
    // 先なので、消えるのは前の記録だけで、いま登録した記録は残る。
    let mut state = state_with(&["A"]);
    state.waits.push(wait_record("A", WaitKind::Merge));
    let presence = FakePresence::all_present().absent("A", WaitKind::Merge);
    let cmd = register("A", WaitKind::Merge, 99, T0 + 10);

    let got = apply(&mut state, &cmd, Some("A"), T0 + 10, &presence);

    let merge_wait = WaitRecord {
        pid: 99,
        since: T0 + 10,
        ..wait_record("A", WaitKind::Merge)
    };
    assert_eq!(
        state.waits,
        vec![wait_record("A", WaitKind::Watch), merge_wait]
    );
    let events = vec![
        wait_removed("A", WaitKind::Merge, "absent"),
        wait_registered("A", WaitKind::Merge),
    ];
    assert_eq!(got, applied(true, events));
}

#[test]
fn a_tick_with_nothing_to_do_changes_nothing() {
    // 全員に見張りが居て、机は持たれ、待ち行列は番を待っている。
    let mut state = state_with(&["A", "B"]);
    hold_merge(&mut state, REPO, "A");
    queue_merge(&mut state, REPO, "B", T0 + 1);
    let before = state.clone();

    for caller in [None, Some("B")] {
        let got = run(&mut state, &Command::Tick, caller, T0 + 10);

        assert_eq!(state, before, "{caller:?}");
        assert_eq!(got, applied(false, vec![]), "{caller:?}");
    }
}

// ---- 見張りの抹消と、見張りを立て直すまでの印 ----

#[test]
fn a_watch_that_removes_its_own_record_marks_its_working_participant_as_awaiting() {
    let mut state = state_with(&["A", "B"]);
    let mut expected = state.clone();
    let cmd = unregister("A", WaitKind::Watch);

    let got = run(&mut state, &cmd, Some("A"), T0 + 10);

    expected.waits.retain(|wait| wait.id != "A");
    expected
        .participants
        .get_mut("A")
        .expect("A が居る")
        .awaiting_watch_since = Some(T0 + 10);
    assert_eq!(state, expected);
    // 印が付いたことの出来事は無い（記録の抹消の 1 件だけ）。
    let removed = wait_removed("A", WaitKind::Watch, "ended");
    assert_eq!(got, applied(true, vec![removed]));
}

#[test]
fn a_wait_of_another_kind_that_removes_its_record_marks_nobody() {
    for kind in [WaitKind::Merge, WaitKind::Request, WaitKind::Resume] {
        let mut state = state_with(&["A", "B"]);
        state.waits.push(wait_record("A", kind));

        let got = run(&mut state, &unregister("A", kind), Some("A"), T0 + 10);

        assert_eq!(state, state_with(&["A", "B"]), "{kind:?}");
        let removed = wait_removed("A", kind, "ended");
        assert_eq!(got, applied(true, vec![removed]), "{kind:?}");
    }
}

#[test]
fn unregistering_a_watch_that_has_no_record_marks_nobody() {
    // A は「作業中」だが、見張りの記録はもう無い。
    let mut state = state_with(&["A", "B"]);
    state.waits.retain(|wait| wait.id != "A");
    let before = state.clone();
    let cmd = unregister("A", WaitKind::Watch);

    let got = run(&mut state, &cmd, Some("A"), T0 + 10);

    assert_eq!(state, before);
    assert_eq!(got, applied(false, vec![]));
}

#[test]
fn a_watch_that_removes_its_record_marks_nobody_unless_the_participant_is_working() {
    // C の負荷テストが走っている（走っている印つき＝この呼び出しで誰も戻らず、停止要請も出ない）。
    // A は停止要請中、B は止まった。Z は参加者の記録が無く、見張りの記録だけが残っている。
    let mut state = state_with(&["A", "B", "C"]);
    hold_running_load(&mut state, "C");
    ask_to_stop(&mut state, "A", "C");
    stop_for(&mut state, "B", "C");
    state.waits.push(wait_record("Z", WaitKind::Watch));

    for id in ["A", "B", "Z"] {
        let mut expected = state.clone();
        let cmd = unregister(id, WaitKind::Watch);

        let got = run(&mut state, &cmd, Some(id), T0 + 10);

        // 消えるのは見張りの記録だけ（参加者の記録は作られも変わりもしない）。
        expected.waits.retain(|wait| wait.id != id);
        assert_eq!(state, expected, "{id}");
        let removed = wait_removed(id, WaitKind::Watch, "ended");
        assert_eq!(got, applied(true, vec![removed]), "{id}");
    }
}

/// 停止要請を読んで終わりかけの見張りが抹消を呼ぶ直前に、再開が入った場合。
#[test]
fn a_watch_ending_right_after_its_participant_resumed_does_not_get_the_participant_reclaimed() {
    // A は再開した直後（「作業中」・印つき）で、終わりかけの見張りの記録がまだ在る。
    let mut state = state_with(&["A", "B"]);
    state
        .participants
        .get_mut("A")
        .expect("A が居る")
        .awaiting_watch_since = Some(T0 + 1);
    let cmd = unregister("A", WaitKind::Watch);

    // 見張りは自分のロックを握っているので、回収の段は「居る」と見て印を消す。続く抹消が、
    // 同じ呼び出しの中で印を付け直す。
    let got = run(&mut state, &cmd, Some("A"), T0 + 10);

    let removed = wait_removed("A", WaitKind::Watch, "ended");
    assert_eq!(got, applied(true, vec![removed]));
    assert_eq!(state.participants["A"].awaiting_watch_since, Some(T0 + 10));
    assert_eq!(state.waits, vec![wait_record("B", WaitKind::Watch)]);
    let before = state.clone();

    // 見張りが終わった後、立て直す前のほかの参加者の呼び出しは、A を回収しない。
    let got = tick(&mut state, Some("B"), T0 + 11, &no_watch(&["A"]));

    assert_eq!(state, before);
    assert_eq!(got, applied(false, vec![]));
}
