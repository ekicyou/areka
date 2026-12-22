//! `plan::turns` の行き詰まりの無さのテスト: 名前のある場面と、参加者 3 人の小さな
//! 全探索（始まりからと、古い実行ファイルが残した形から）。支えは親の `plan_test_support.rs` を読むだけ。

use std::collections::{BTreeSet, HashSet};
use std::iter;

use super::super::test_support::{
    FakePresence, assert_not_applied, cancel, give_back, hold_merge, hold_sole, hold_test, leave,
    load_running, load_test, merge, merged, queue_merge, queue_request, request, run, state_with,
    stop_for, stopped,
};
use super::{blockers, held, holds_merge, load_phase, replan, stop_waiting, waits_merge};
use crate::plan::{Applied, Command, Event, LoadPhase, Verdict, apply};
use crate::state::{DeskSet, MergeDesk, Participant, ParticipantStatus, State};
use crate::test_support::T0;

/// 始まりからの全探索の深さ（手数）。debug で 1,736 状態・0.2〜0.3 秒（7 は 2,054 状態・0.3 秒、
/// 14 は 3,261 状態・0.5〜0.6 秒）。どれも 4 コアの Linux の仮想マシンで、検査まで含めて測った値。
/// 機械の速さで変えない。
const DEPTH: usize = 6;

/// 古い形からの全探索の深さ（手数）。同じ測り方で、8,669 の形から 4,036 状態・1.3 秒（うち形を作る
/// 分が 0.7〜0.8 秒。14 は 5,059 状態・1.4〜1.5 秒）。機械の速さで変えない。
const OLD_DEPTH: usize = 2;

/// 協力的な進め方の手数の上限（3 人がそれぞれ申し込み・受け・返し・マージを済ませるのに足りる）。
const COOP_STEPS: usize = 40;

/// 全探索の参加者とリポジトリ。
const IDS: [&str; 3] = ["A", "B", "C"];
const REPOS: [&str; 2] = ["r1", "r2"];

/// 字母: `merge`（2 つのリポジトリ）・`request` の 3 つの組・名前なしの `return`・
/// 名指しの `return`（`test`・`sole`）・`loadrunning`・`merged`・`stopped`・`cancel`・`leave`・
/// 全員の `unstop`。
fn alphabet() -> Vec<Command> {
    let mut commands = vec![Command::Unstop { id: None }];
    for id in IDS {
        for repo in REPOS {
            commands.push(merge(id, repo, false));
        }
        for desks in [DeskSet::Test, DeskSet::Sole, DeskSet::TestSole] {
            commands.push(request(id, desks));
        }
        commands.push(give_back(id, None));
        commands.push(give_back(id, Some(DeskSet::Test)));
        commands.push(give_back(id, Some(DeskSet::Sole)));
        commands.push(load_running(id));
        commands.push(merged(id));
        commands.push(stopped(id));
        commands.push(cancel(id));
        commands.push(leave(id));
    }
    commands
}

/// 判断に効かず複製を重くするだけの項目（最近の出来事・見張りと待ちの記録・名前・リポジトリ・
/// 内容・spec・直前のマージ・停止要請の内容）を空にする。停止要請の理由の主は段を決めるので残す。
/// 生死の口は全員「居る」と答えるので、空にしても回収は起きず、番の決め方も変わらない。
fn bare(mut state: State) -> State {
    state.recent.clear();
    state.waits.clear();
    for participant in state.participants.values_mut() {
        participant.name.clear();
        participant.repo.clear();
        participant.watch = None;
        participant.awaiting_watch_since = None;
        if let Some(reason) = participant.stop_reason.as_mut() {
            reason.purpose.clear();
        }
    }
    for desk in state.merge.values_mut() {
        desk.last = None;
        desk.queue
            .iter_mut()
            .for_each(|request| request.spec.clear());
        if let Some(holder) = desk.holder.as_mut() {
            holder.spec.clear();
        }
    }
    state
        .requests
        .iter_mut()
        .for_each(|request| request.purpose.clear());
    if let Some(holder) = state.test.as_mut() {
        holder.purpose.clear();
    }
    if let Some(holder) = state.sole.as_mut() {
        holder.purpose.clear();
        holder.stopped.clear();
    }
    state
}

/// 参加者 3 人の入れ替え（`PERMS[k][n]` は `IDS[n]` の新しい番号）。先頭は入れ替えなし。
const PERMS: [[u8; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

/// 重複を除く鍵: 判断に効く項目だけを並べたバイト列を、参加者 3 人の入れ替え（6 通り）で最も
/// 小さいものにする（判断は名前に依らない）。リポジトリ 2 つの入れ替えは [`key_as`] が吸収する。
fn key(state: &State) -> Vec<u8> {
    let keys = PERMS.iter().map(|perm| key_as(state, perm));
    keys.min().expect("6 通り")
}

/// 参加者を `perm` で付け替えた鍵。時刻は固定・生死は全員「居る」なので、参加者は状態だけ・
/// 申し込みとマージの待ちは並びの順だけが効く。名前・内容・最近の出来事・直前のマージ・見張りの
/// 記録・空のマージの机は判断に効かないので外す。リポジトリ同士は独立なので、2 つの机の綴りは
/// 並べ替えてから繋ぐ。
fn key_as(state: &State, perm: &[u8; 3]) -> Vec<u8> {
    let code = |id: &str| match IDS.iter().position(|known| *known == id) {
        Some(nth) => b'a' + perm[nth],
        None => id.as_bytes()[0],
    };
    let holder = |id: Option<&String>| id.map_or(b'-', |id| code(id));
    let mut key = vec![b'-'; 6];
    for (nth, id) in IDS.iter().enumerate() {
        if let Some(participant) = state.participants.get(*id) {
            let slot = usize::from(perm[nth]);
            key[slot] = match participant.status {
                ParticipantStatus::Working => b'w',
                ParticipantStatus::StopRequested => b'q',
                ParticipantStatus::Stopped => b's',
            };
            key[3 + slot] = holder(participant.stop_reason.as_ref().map(|reason| &reason.by));
        }
    }
    key.push(holder(state.test.as_ref().map(|holder| &holder.id)));
    key.push(holder(state.sole.as_ref().map(|holder| &holder.id)));
    key.push(u8::from(
        state.sole.as_ref().is_some_and(|sole| sole.running),
    ));
    for request in &state.requests {
        key.push(code(&request.id));
        key.push(u8::from(request.desks.has_test()) + 2 * u8::from(request.desks.has_sole()));
    }
    let mut desks: Vec<Vec<u8>> = REPOS
        .iter()
        .map(|repo| {
            let desk = state.merge.get(*repo);
            let empty = |desk: &&MergeDesk| desk.holder.is_none() && desk.queue.is_empty();
            let mut seg = vec![b'|'];
            if let Some(desk) = desk.filter(|desk| !empty(desk)) {
                seg.push(holder(desk.holder.as_ref().map(|holder| &holder.id)));
                seg.extend(desk.queue.iter().map(|waiting| code(&waiting.id)));
            }
            seg
        })
        .collect();
    desks.sort();
    key.extend(desks.concat());
    key
}

fn in_requests(state: &State, id: &str) -> bool {
    state.requests.iter().any(|request| request.id == id)
}

fn holds_desk(state: &State, id: &str) -> bool {
    state.test.as_ref().is_some_and(|holder| holder.id == id)
        || state.sole.as_ref().is_some_and(|holder| holder.id == id)
}

/// 停止待ちの申込者。
fn stop_waiting_id(state: &State) -> Option<&str> {
    stop_waiting(state).map(|request| request.id.as_str())
}

/// 到達した状態の不変の決まりと固定点。`trail` は失敗の見出しに出す手順。
fn check_invariants(state: &State, trail: &str) {
    let taker = stop_waiting_id(state);
    let mut seen = BTreeSet::new();
    for request in &state.requests {
        assert!(
            !holds_desk(state, &request.id) || taker == Some(request.id.as_str()),
            "停止待ちでない者が申し込みを待ちながら机を持つ: {trail}"
        );
        assert!(seen.insert(&request.id), "申し込みが 2 つ: {trail}");
    }
    assert!(
        taker.is_none() || state.sole.is_none(),
        "停止待ちの申込者とひとり占めの持ち主が同時に居る: {trail}"
    );
    if let Some(sole) = state.sole.as_ref().filter(|sole| sole.running) {
        let test = state.test.as_ref().map(|holder| holder.id.as_str());
        assert_eq!(test, Some(sole.id.as_str()), "走っている印の組: {trail}");
    }
    // 待ちの輪が生まれない形。
    let owners = state.test.iter().map(|holder| &holder.id);
    let owners = owners.chain(state.sole.iter().map(|holder| &holder.id));
    let blocked: BTreeSet<&String> = owners
        .chain(state.requests.iter().map(|request| &request.id))
        .collect();
    for (repo, desk) in &state.merge {
        if let Some(holder) = desk.holder.as_ref() {
            let participant = state.participants.get(&holder.id);
            let status = participant.map(|participant| participant.status);
            assert_eq!(
                status,
                Some(ParticipantStatus::Working),
                "{repo} のマージの机の持ち主が作業中でない: {trail}"
            );
        }
        for waiting in &desk.queue {
            assert!(
                !blocked.contains(&waiting.id),
                "{} が {repo} のマージを待ちながら机を持つか申し込む: {trail}",
                waiting.id
            );
        }
    }
    let phase = load_phase(state);
    if let Some((request, _)) = phase {
        // 候補自身も含む: 前の候補の理由が残ると、取り下げた後の段の根拠を誤らせる。
        let stray = state.participants.values().find(|participant| {
            let reason = participant.stop_reason.as_ref();
            participant.status != ParticipantStatus::Working
                && reason.is_none_or(|reason| reason.by != request.id)
        });
        assert!(stray.is_none(), "止まっている理由の主が候補でない: {trail}");
    }
    match phase {
        Some((request, LoadPhase::Reserved)) => {
            let clear = blockers(state, request, LoadPhase::Reserved).is_clear();
            assert!(!clear, "予約の段で進める条件が満ちている: {trail}");
            let idle = state.participants.iter().find(|(key, participant)| {
                **key != request.id && participant.status != ParticipantStatus::Working
            });
            assert!(
                idle.is_none(),
                "予約の段で候補のほかが作業中でない: {trail}"
            );
        }
        Some((request, LoadPhase::Stopping)) => {
            let clear = blockers(state, request, LoadPhase::Stopping).is_clear();
            assert!(!clear, "停止の段で始める条件が満ちている: {trail}");
            assert!(
                !request.desks.has_test() || state.test.is_some(),
                "停止の段で候補の要る排他テストの机が空いている: {trail}"
            );
        }
        None => {}
    }
    // 固定点: `replan` を 2 度続けて呼んだ 2 度目は何も変えない。
    let mut once = state.clone();
    replan(&mut once, T0, &mut Vec::new());
    let mut twice = once.clone();
    let mut events = Vec::new();
    replan(&mut twice, T0, &mut events);
    assert_eq!(once, twice, "固定点: {trail}");
    assert!(events.is_empty(), "固定点の出来事: {trail}: {events:?}");
}

/// 全員が居る机で判断を 1 回呼び、呼んだ後の状態と返事を返す。
fn step(before: &State, cmd: &Command, trail: &str) -> (State, Applied) {
    step_with(before, cmd, &FakePresence::all_present(), trail)
}

/// 生死を渡して判断を 1 回呼び、呼んだ後の状態と返事を返す。出来事は [`check_events`] で確かめる。
fn step_with(
    before: &State,
    cmd: &Command,
    presence: &FakePresence,
    trail: &str,
) -> (State, Applied) {
    let mut after = before.clone();
    let got = apply(&mut after, cmd, None, T0, presence);
    check_events(before, cmd, &after, &got.events, trail);
    (after, got)
}

/// 状態の変わり目の出来事。止まっているかの数え方は、本番の関数を使わずに書き下す（使うと、
/// 数え方の誤りを同じ誤りで見逃す）。
fn check_events(before: &State, cmd: &Command, after: &State, events: &[Event], trail: &str) {
    // `id` が申し込んだ机の組（持っていれば、その組）。
    let wanted = |id: &str| {
        let waiting = before.requests.iter().find(|request| request.id == id);
        let asking = match cmd {
            Command::Request { id: own, desks, .. } if own == id => Some(*desks),
            _ => None,
        };
        let known = waiting.map(|request| request.desks);
        known.or_else(|| held(before, id)).or(asking)
    };
    let mut holder = before.test.as_ref().map(|holder| holder.id.as_str());
    for (nth, event) in events.iter().enumerate() {
        // この出来事の時点で、組 `head` の番が済むまで机の来ない申し込みを `id` が待つか。
        // 同じ呼び出しの後の方で番の来た申し込みも、この時点では待っている。
        let waits_for = |id: &str, head: DeskSet| {
            let left = after.requests.iter().find(|request| request.id == id);
            let later = events[nth..].iter().find_map(|event| match event {
                Event::DeskGranted { id: own, desks, .. } if own == id => Some(*desks),
                _ => None,
            });
            let own = left.map(|request| request.desks).or(later);
            own.is_some_and(|own| head.has_test() || own.has_sole())
        };
        match event {
            Event::TestFreed { .. } => holder = None,
            Event::LoadRunning { id } => holder = Some(id),
            Event::StopRequested { id, by } => {
                let head = wanted(by).expect("停止要請の主は申し込んだか持っている");
                assert!(
                    !head.has_test() || holder == Some(by.as_str()),
                    "{by} が排他テストの机を持つ前に {id} へ停止要請が出た: {trail} {cmd:?}"
                );
                assert!(
                    !waits_for(id, head) && !waits_merge(after, id),
                    "待っている {id} へ停止要請が出た: {trail} {cmd:?}"
                );
            }
            Event::DeskGranted { id, desks, .. } => {
                if desks.has_test() {
                    holder = Some(id);
                }
                if !desks.has_sole() {
                    continue;
                }
                let moving = after.participants.iter().find(|(key, participant)| {
                    *key != id
                        && participant.status != ParticipantStatus::Stopped
                        && !waits_for(key, *desks)
                        && (holds_merge(after, key) || !waits_merge(after, key))
                });
                let moving = moving.map(|(key, _)| key);
                assert_eq!(
                    moving, None,
                    "止まっていない者が居るのに {id} のひとり占めが渡った: {trail} {cmd:?}"
                );
            }
            _ => {}
        }
    }
}

/// 協力的な進め方の次の 1 手（状態だけで決まる）。待っている者は諦めない: 停止待ちの申込者は机を
/// 返さず、申し込みかマージの番を待つ者は「止まった」を報告しない（どちらかを許すと、互いに待ち合う
/// 状態が在っても先へ進んでしまい、見つからない）。返す者がマージの持ち主なら、続けて `merged`
/// まで進める（完了の手順の本筋: `request --desk test` → 受けたら返す → `merged`）。
fn cooperative_move(state: &State) -> Option<Command> {
    // 排他テストの机（停止待ちの申込者を除く）とひとり占めの持ち主は返す。
    let taker = stop_waiting_id(state);
    let holder = state.test.as_ref().map(|holder| holder.id.as_str());
    if let Some(id) = holder.filter(|id| taker != Some(*id)) {
        return Some(give_back(id, None));
    }
    if let Some(id) = state.sole.as_ref().map(|holder| &holder.id) {
        return Some(give_back(id, None));
    }
    // マージの持ち主は `request --desk test` を申し込む。別のリポジトリのマージを待つ間は断られる
    // ので、排他テストを飛ばして `merged` へ進む（待ちの行列からも外れる）。
    for desk in state.merge.values() {
        let Some(id) = desk.holder.as_ref().map(|holder| &holder.id) else {
            continue;
        };
        if in_requests(state, id) {
            continue;
        }
        return Some(if waits_merge(state, id) {
            merged(id)
        } else {
            request(id, DeskSet::Test)
        });
    }
    // 何も待っていない停止要請中の者は `stopped`。止まった者は待つ。
    let asked = state.participants.iter().find(|(key, participant)| {
        participant.status == ParticipantStatus::StopRequested
            && !in_requests(state, key)
            && !waits_merge(state, key)
    });
    asked.map(|(key, _)| stopped(key))
}

/// 協力的な進め方を上限まで進め、出来事を返す。申し込みとマージの待ち・持ち主が全部空にならなければ赤。
/// `drained` は空になると確かめた状態の鍵（進め方は状態だけで決まるので、途中で出会えばそこで済む）。
fn drive_cooperatively(
    state: &mut State,
    drained: &mut HashSet<Vec<u8>>,
    trail: &str,
) -> Vec<Event> {
    let mut path = Vec::new();
    let mut events = Vec::new();
    for _ in 0..COOP_STEPS {
        let raw = key_as(state, &PERMS[0]);
        if drained.contains(&raw) {
            break;
        }
        path.push(raw);
        let Some(cmd) = cooperative_move(state) else {
            break;
        };
        let merging = match &cmd {
            Command::Return { id, .. } if holds_merge(state, id) => Some(id.clone()),
            _ => None,
        };
        for cmd in iter::once(cmd).chain(merging.as_deref().map(merged)) {
            let (after, got) = step(state, &cmd, trail);
            *state = after;
            events.extend(got.events);
        }
    }
    let empty = state.requests.is_empty()
        && state.test.is_none()
        && state.sole.is_none()
        && state
            .merge
            .values()
            .all(|desk| desk.holder.is_none() && desk.queue.is_empty());
    let known = drained.contains(&key_as(state, &PERMS[0]));
    assert!(
        empty || known,
        "協力的な進め方で空にならない: {trail}: {state:?}"
    );
    drained.extend(path);
    events
}

/// 机の番が来た識別と机の組（出来事の順）。
fn granted_desks(events: &[Event]) -> Vec<(String, DeskSet)> {
    let granted = events.iter().filter_map(|event| match event {
        Event::DeskGranted { id, desks, .. } => Some((id.clone(), *desks)),
        _ => None,
    });
    granted.collect()
}

/// 名前のある場面: マージの持ち主 M の排他テストの申し込み・L の負荷テストの待ち・U の UI テストの
/// 申し込みを `order` の順に重ね（U は L の後）、手ごとの L の段が `phases`（申し込みの前と、番が
/// 来た後は `None`）で、予約の段の間は U が作業中のままであることと、協力的な進め方で全部が
/// `grants` の順に渡ることを確かめる。
fn overlapping_scene(order: [&str; 3], phases: [Option<LoadPhase>; 3], grants: &[(&str, DeskSet)]) {
    let mut state = state_with(&["L", "M", "U"]);
    run(&mut state, &merge("M", "r1", false), Some("M"), T0);
    assert!(holds_merge(&state, "M"));
    let mut events = Vec::new();
    let mut asked = false;
    for (who, expected) in order.into_iter().zip(phases) {
        let cmd = match who {
            "L" => load_test(who),
            _ => request(who, DeskSet::Test),
        };
        let got = run(&mut state, &cmd, Some(who), T0);
        assert_eq!(got.verdict, Verdict::Applied, "{who} の申し込み: {order:?}");
        events.extend(got.events);
        let phase = load_phase(&state).map(|(request, phase)| (request.id.as_str(), phase));
        let expected = expected.map(|phase| ("L", phase));
        assert_eq!(phase, expected, "{who} の後: {order:?}");
        // U が止められるのは、L が机を取ったときに U がまだ申し込んでいない順だけ。
        asked |= who == "L" && stop_waiting_id(&state) == Some("L");
        let status = if asked {
            ParticipantStatus::StopRequested
        } else {
            ParticipantStatus::Working
        };
        assert_eq!(state.participants["U"].status, status, "{who}: {order:?}");
    }
    let trail = format!("{order:?}");
    check_invariants(&state, &trail);
    events.extend(drive_cooperatively(&mut state, &mut HashSet::new(), &trail));
    let grants = grants.iter().map(|(id, desks)| ((*id).to_owned(), *desks));
    assert_eq!(
        granted_desks(&events),
        grants.collect::<Vec<_>>(),
        "{order:?}"
    );
    assert!(
        !state.participants.contains_key("M"),
        "M はマージを済ませた"
    );
}

#[test]
fn merge_holder_test_load_wait_and_stop_requested_ui_test_all_drain() {
    use LoadPhase::{Reserved, Stopping};
    let took = ("L", DeskSet::Test);
    let started = ("L", DeskSet::TestSole);
    let (m, u) = (("M", DeskSet::Test), ("U", DeskSet::Test));
    // 机が空いていれば L が取り、M と U は申し込んだだけで止まっていると数えられる。最後の申し込みで
    // L が始まり、済めば早い順に受ける。
    let phases = [Some(Stopping), Some(Stopping), None];
    overlapping_scene(["L", "U", "M"], phases, &[took, started, u, m]);
    overlapping_scene(["L", "M", "U"], phases, &[took, started, m, u]);
    // M が先に机を借りていれば、返るまで誰も止めない。L が取った後も、M の `merged` までは始まらない。
    let phases = [None, Some(Reserved), Some(Reserved)];
    overlapping_scene(["M", "L", "U"], phases, &[m, took, started, u]);
}

#[test]
fn test_holder_merge_and_merge_waiter_request_are_refused_and_change_nothing() {
    // 排他テストの机の持ち主の `merge`。
    let mut state = state_with(&["A", "B"]);
    run(&mut state, &request("A", DeskSet::Test), Some("A"), T0);
    assert!(holds_desk(&state, "A"));
    let got = run(&mut state, &merge("A", "r1", false), Some("A"), T0);
    assert_not_applied(&got, "排他テストの机の持ち主の merge");

    // マージを待つ者の `request`。
    let mut waiter = state_with(&["A", "B"]);
    run(&mut waiter, &merge("A", "r1", false), Some("A"), T0);
    run(&mut waiter, &merge("B", "r1", false), Some("B"), T0);
    assert!(waiter.merge["r1"].queue.iter().any(|q| q.id == "B"));
    for desks in [DeskSet::Test, DeskSet::Sole, DeskSet::TestSole] {
        let got = run(&mut waiter, &request("B", desks), Some("B"), T0);
        assert_not_applied(&got, "マージを待つ者の request");
    }
}

/// 1 つの段の状態から字母の全部の手を打ち、状態が変わった行き先を（鍵, 状態, 手順）で返す。
fn expand(part: &[(State, String)], commands: &[Command]) -> Vec<(Vec<u8>, State, String)> {
    // 生の鍵（入れ替えをしない）で一度見た行き先は、入れ替えの 6 通りを数え直さない。
    let mut raw = HashSet::new();
    let mut out = Vec::new();
    for (state, trail) in part {
        for cmd in commands {
            let (after, got) = step(state, cmd, trail);
            if !got.changed {
                continue;
            }
            let after = bare(after);
            if raw.insert(key_as(&after, &PERMS[0])) {
                out.push((key(&after), after, format!("{trail} {cmd:?};")));
            }
        }
    }
    out
}

/// `starts`（状態, 手順）から字母の手を `depth` 手まで打って届く状態の全部（始まりを含み、重複を
/// 除く）を、届くまでの手順と共に返す。打った手の出来事はすべて [`check_events`] を通る。
fn explore(starts: Vec<(State, String)>, depth: usize) -> Vec<(State, String)> {
    let commands = alphabet();
    let mut seen = HashSet::new();
    let mut fresh = |found: Vec<(Vec<u8>, State, String)>| {
        let new = found
            .into_iter()
            .filter(|(key, ..)| seen.insert(key.clone()));
        new.map(|(_, state, trail)| (state, trail))
            .collect::<Vec<_>>()
    };
    let keyed = starts
        .into_iter()
        .map(|(state, trail)| (key(&state), state, trail));
    let mut frontier = fresh(keyed.collect());
    let mut reached = Vec::new();
    // 行き先の計算は段ごとに分けて並べて回し、段の順に繋ぐ（重複の除き方と順は一人で回すのと同じ）。
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    for _ in 0..depth {
        let chunk = frontier.len().div_ceil(threads).max(1);
        let found: Vec<_> = std::thread::scope(|scope| {
            let parts = frontier.chunks(chunk);
            let workers: Vec<_> = parts
                .map(|part| scope.spawn(|| expand(part, &commands)))
                .collect();
            let joined = workers.into_iter().map(|w| w.join().expect("探索の糸"));
            joined.flatten().collect()
        });
        reached.append(&mut frontier);
        frontier = fresh(found);
    }
    reached.append(&mut frontier);
    reached
}

/// 始まり: 3 人とも「作業中」で、机も申し込みも無い。
fn fresh_start() -> Vec<(State, String)> {
    vec![(bare(state_with(&IDS)), String::new())]
}

/// 届いた状態の全部で、不変の決まりと、協力的な進め方で空になることを確かめる。
fn check_reached(reached: &[(State, String)]) {
    let mut drained = HashSet::new();
    for (state, trail) in reached {
        check_invariants(state, trail);
        drive_cooperatively(&mut state.clone(), &mut drained, trail);
    }
}

#[test]
fn every_reachable_state_keeps_the_invariants_and_drains_cooperatively() {
    let reached = explore(fresh_start(), DEPTH);
    check_reached(&reached);
    // 探索が字母を実際に使えている（机・マージ・止まりが組み合わさる状態まで届く）。
    assert!(reached.len() > 1_000, "到達した状態の数: {}", reached.len());
}

/// 参加者 1 人の姿。
#[derive(Debug, Clone, Copy)]
struct Seat {
    status: ParticipantStatus,
    request: Option<DeskSet>,
    test: bool,
    sole: bool,
    /// [`REPOS`] ごとの、マージの机の持ち主（`Some(true)`）か待つ者（`Some(false)`）か。
    merge: [Option<bool>; 2],
}

impl Seat {
    fn working(&self) -> bool {
        self.status == ParticipantStatus::Working
    }

    /// マージの机を持つか待つ（停止要請を受けない）。
    fn merging(&self) -> bool {
        self.merge != [None; 2]
    }

    /// 1 人の中で決まりに合う。
    fn legal(&self) -> bool {
        let holds = self.merge.contains(&Some(true));
        let waits = self.merge.contains(&Some(false));
        let desk = self.test || self.sole;
        let stop_waiting = self.request == Some(DeskSet::TestSole) && self.test && !self.sole;
        let sole = self.sole || self.request.is_some_and(DeskSet::has_sole);
        (self.request.is_none() || !desk || stop_waiting)
            && !(waits && (desk || self.request.is_some()))
            && !(holds && sole)
            && (self.working() || !(self.sole || holds))
            && (self.status != ParticipantStatus::Stopped || !self.test || stop_waiting)
    }
}

/// 参加者 1 人の姿の全部（`None` は参加していない）。
fn seats() -> Vec<Option<Seat>> {
    use ParticipantStatus::{StopRequested, Stopped, Working};
    let places = [None, Some(true), Some(false)];
    let requests = [DeskSet::Test, DeskSet::Sole, DeskSet::TestSole].map(Some);
    let mut seats = vec![None];
    for status in [Working, StopRequested, Stopped] {
        for request in [None].into_iter().chain(requests) {
            for (test, sole) in [(false, false), (true, false), (false, true), (true, true)] {
                for merge in places.iter().flat_map(|a| places.map(|b| [*a, b])) {
                    let seat = Seat {
                        status,
                        request,
                        test,
                        sole,
                        merge,
                    };
                    seats.extend(seat.legal().then_some(Some(seat)));
                }
            }
        }
    }
    seats
}

/// 3 人の姿を、古い実行ファイルが残しうる状態にする（残しえなければ空）。`running` なら、2 つの机の
/// 持ち主は `loadrunning` の記録とする。止めた者が 1 人に決まらない者が居れば、その組み合わせごとに
/// 1 つ。申し込みと待ちの並びは [`IDS`] の順だけでよい（ほかの並びは、名前を付け替えた姿として
/// 出てくる）。
fn old_states(seats: [Option<Seat>; 3], running: bool) -> Vec<State> {
    let present: Vec<_> = (0..3)
        .filter_map(|nth| Some((IDS[nth], seats[nth]?)))
        .collect();
    let crowded = |has: &dyn Fn(&Seat) -> bool| present.iter().filter(|(_, s)| has(s)).count() > 1;
    if crowded(&|seat| seat.test)
        || crowded(&|seat| seat.sole)
        || (0..2).any(|repo| crowded(&|seat| seat.merge[repo] == Some(true)))
    {
        return Vec::new();
    }
    // 先頭: ひとり占めの持ち主、居なければひとり占めを含む最も早い申し込みの申込者。誰も居なければ、
    // 番の決め方は古い版と同じなので、始まりからの探索に任せる。
    let asks = |seat: &Seat| seat.request.is_some_and(DeskSet::has_sole);
    let owner = present.iter().find(|(_, seat)| seat.sole);
    let Some(&(head, first)) = owner.or_else(|| present.iter().find(|(_, seat)| asks(seat))) else {
        return Vec::new();
    };
    // 古い版は、机を待つ者も含めて、マージの机に関わらない全員に停止要請を出すか（停止の段と
    // ひとり占めの間）、先頭のほかは誰も止めない（予約の段）。停止待ちの申込者が居て誰も止まって
    // いない形は、ほかの全員が何かを待つときだけ残る（古い見回りは負荷テストを始められない）。
    // 走っている負荷テストの記録の間は、停止要請も再開も無いので、ほかの者の姿を絞らない。
    let others = || present.iter().filter(|(id, _)| *id != head);
    let asked = others().all(|(_, seat)| !seat.working() || seat.merging());
    let waits = |seat: &Seat| seat.request.is_some() || seat.merging();
    let unasked = |seat: &Seat| seat.working() && (!first.test || waits(seat));
    let reserved = !first.sole && others().all(|(_, seat)| unasked(seat));
    let second_taker = others().any(|(_, seat)| seat.test && seat.request.is_some());
    let left = if running {
        first.sole && first.test
    } else {
        !second_taker && (asked || reserved)
    };
    if !left {
        return Vec::new();
    }
    let ids: Vec<&str> = present.iter().map(|(id, _)| *id).collect();
    let mut state = state_with(&ids);
    for &(id, seat) in &present {
        if let Some(desks) = seat.request {
            queue_request(&mut state, id, desks, T0);
        }
        if seat.test {
            hold_test(&mut state, id);
        }
        if seat.sole {
            hold_sole(&mut state, id, &[]);
        }
        for (repo, place) in REPOS.iter().zip(seat.merge) {
            match place {
                None => {}
                Some(true) => hold_merge(&mut state, repo, id),
                Some(false) => queue_merge(&mut state, repo, id, T0),
            }
        }
    }
    if let Some(sole) = state.sole.as_mut() {
        sole.running = running;
    }
    let mut states = vec![bare(state)];
    for &(id, seat) in present.iter().filter(|(_, seat)| !seat.working()) {
        // 理由の主は先頭へ付け替わる。先頭自身と、走っている負荷テストの記録の間は、前のまま残る。
        let kept = running || id == head;
        let reasons = IDS.iter().filter(|by| **by != id && (kept || **by == head));
        let halt = |by: &&str| {
            let mut states = states.clone();
            for state in &mut states {
                stop_for(state, id, by);
                state.participants.get_mut(id).expect("参加者").status = seat.status;
            }
            states
        };
        states = reasons.flat_map(halt).collect();
    }
    states.into_iter().map(bare).collect()
}

/// 古い実行ファイルが残した形で確かめた場面の数。
#[derive(Debug, Default)]
struct Inherited {
    /// 空いた机を先頭の申込者が取った。
    took: usize,
    /// 停止要請中の者・マージの机の持ち主・走っている負荷テストの持ち主が机を持っていたので、
    /// それぞれ返った呼び出しで取った。
    lent_to_asked: usize,
    lent_to_merging: usize,
    lent_to_running: usize,
    /// 停止要請を受けた、排他テストの机を待つ者を、止まっていると数えた。
    asked_waiter: usize,
}

/// 古い実行ファイルが残した形で周期の一回りを 1 回行い、その後の状態を返す。すでに停止の段なら、
/// 誰も再開せず、先頭の負荷テストの申込者が空いた机を取る（貸されたままか、走っている負荷テストが
/// 在れば、返った呼び出しで取る）。
fn take_over(state: &State, trail: &str, seen: &mut Inherited) -> State {
    let (after, _) = step(state, &Command::Tick, trail);
    let mut requests = state.requests.iter();
    let head = requests.find(|request| request.desks.has_sole());
    let running = state.sole.as_ref().is_some_and(|sole| sole.running);
    let Some(head) = head.filter(|_| state.sole.is_none() || running) else {
        return after;
    };
    let halted = state.participants.iter().filter(|(id, participant)| {
        **id != head.id && participant.status != ParticipantStatus::Working
    });
    let halted: Vec<_> = halted.collect();
    let by_head = |participant: &Participant| {
        let reason = participant.stop_reason.as_ref();
        reason.is_some_and(|reason| reason.by == head.id)
    };
    if !halted.iter().any(|(_, participant)| by_head(participant)) {
        return after;
    }
    let still_halted = |after: &State| {
        for (id, participant) in &halted {
            let status = after.participants[*id].status;
            assert_eq!(status, participant.status, "{id} の状態が変わった: {trail}");
        }
    };
    still_halted(&after);
    if !head.desks.has_test() {
        return after;
    }
    let holder = |state: &State| state.test.as_ref().map(|holder| holder.id.clone());
    if let Some(lent) = holder(state).filter(|id| *id != head.id) {
        assert_eq!(holder(&after), Some(lent.clone()), "貸した机: {trail}");
        let (back, _) = step(&after, &give_back(&lent, None), &format!("{trail} Tick;"));
        assert_eq!(holder(&back).as_ref(), Some(&head.id), "返った机: {trail}");
        still_halted(&back);
        let scene = if running {
            &mut seen.lent_to_running
        } else if holds_merge(state, &lent) {
            &mut seen.lent_to_merging
        } else {
            &mut seen.lent_to_asked
        };
        *scene += 1;
    } else {
        assert_eq!(holder(&after).as_ref(), Some(&head.id), "空いた机: {trail}");
        seen.took += usize::from(state.test.is_none());
    }
    let blocking = blockers(&after, head, LoadPhase::Stopping).participants;
    for request in state.requests.iter().filter(|own| own.id != head.id) {
        let id = request.id.as_str();
        assert!(!blocking.contains(&id), "申し込みを待つ {id}: {trail}");
        let asked = state.participants[id].status == ParticipantStatus::StopRequested;
        seen.asked_waiter += usize::from(asked && request.desks.has_test());
    }
    after
}

/// 古い形からの始まり: 3 人の姿の組み合わせから、古い実行ファイルが残しうる形を作り（残しえない
/// ものも混じる）、周期の一回りを 1 回通した後の状態にする。残しうる形のうち次の 3 つは作らず、
/// 始まりからの探索に任せる: ひとり占めを持つ者も申し込む者も居ない・マージの机の持ち主が負荷テストを
/// 走らせている・2 人が 2 つのリポジトリのマージを違う順で待つ。
fn old_starts() -> Vec<(State, String)> {
    let seats = seats();
    let mut known = HashSet::new();
    let mut seen = Inherited::default();
    let mut starts = Vec::new();
    for a in &seats {
        for (b, c) in seats.iter().flat_map(|b| seats.iter().map(move |c| (b, c))) {
            let shapes = [false, true].map(|running| old_states([*a, *b, *c], running));
            for state in shapes.into_iter().flatten() {
                if known.insert(key(&state)) {
                    let trail = format!("古い形 {state:?};");
                    let after = take_over(&state, &trail, &mut seen);
                    starts.push((bare(after), format!("{trail} Tick;")));
                }
            }
        }
    }
    let lent = [
        seen.lent_to_asked,
        seen.lent_to_merging,
        seen.lent_to_running,
    ];
    let scenes = [seen.took, seen.asked_waiter].into_iter().chain(lent);
    assert!(scenes.min() > Some(0), "確かめていない場面が在る: {seen:?}");
    starts
}

#[test]
fn every_state_left_by_the_previous_exe_is_taken_over_and_drains_cooperatively() {
    check_reached(&explore(old_starts(), OLD_DEPTH));
}

#[path = "plan_drain_tests.rs"]
mod drain_tests;
