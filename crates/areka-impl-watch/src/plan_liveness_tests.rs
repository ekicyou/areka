//! `plan::turns` の行き詰まりの無さのテスト: 名前のある場面と、参加者 3 人の小さな
//! 全探索。支えは親の `plan_test_support.rs` を読むだけ。

use std::collections::{BTreeSet, HashSet};

use super::super::test_support::{
    assert_not_applied, cancel, give_back, leave, load_running, load_test, merge, merged, request,
    run, state_with, stopped,
};
use super::{blockers, holds_merge, load_phase, replan, stop_waiting, waits_merge};
use crate::plan::{Command, Event, LoadPhase, Verdict};
use crate::state::{DeskSet, MergeDesk, ParticipantStatus, State};
use crate::test_support::T0;

/// 全探索の深さ（手数）。debug の `cargo test -p areka-impl-watch` の中で 0.7〜0.8 秒（7 は 0.8〜0.9 秒）
/// と確かめた値。機械の速さで変えない。
const DEPTH: usize = 6;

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
    match load_phase(state) {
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
            let stray = state.participants.iter().find(|(key, participant)| {
                **key != request.id
                    && participant.status != ParticipantStatus::Working
                    && participant
                        .stop_reason
                        .as_ref()
                        .is_none_or(|reason| reason.by != request.id)
            });
            assert!(stray.is_none(), "停止の段で理由の主が候補でない: {trail}");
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
        events.extend(run(state, &cmd, None, T0).events);
        if let Some(id) = merging {
            events.extend(run(state, &merged(&id), None, T0).events);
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
            let mut after = state.clone();
            if !run(&mut after, cmd, None, T0).changed {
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

#[test]
fn every_reachable_state_keeps_the_invariants_and_drains_cooperatively() {
    let commands = alphabet();
    let start = bare(state_with(&IDS));
    let mut drained = HashSet::new();
    let mut seen = HashSet::from([key(&start)]);
    let mut frontier = vec![(start, String::new())];
    // 行き先の計算は段ごとに分けて並べて回し、段の順に繋ぐ（重複の除き方と順は一人で回すのと同じ）。
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    for depth in 0..=DEPTH {
        for (state, trail) in &frontier {
            check_invariants(state, trail);
            drive_cooperatively(&mut state.clone(), &mut drained, trail);
        }
        if depth == DEPTH {
            break;
        }
        let chunk = frontier.len().div_ceil(threads).max(1);
        let found: Vec<_> = std::thread::scope(|scope| {
            let parts = frontier.chunks(chunk);
            let workers: Vec<_> = parts
                .map(|part| scope.spawn(|| expand(part, &commands)))
                .collect();
            let joined = workers.into_iter().map(|w| w.join().expect("探索の糸"));
            joined.collect()
        });
        let found = found.into_iter().flatten();
        frontier = found
            .filter(|(key, ..)| seen.insert(key.clone()))
            .map(|(_, state, trail)| (state, trail))
            .collect();
    }
    // 探索が字母を実際に使えている（机・マージ・止まりが組み合わさる状態まで届く）。
    assert!(seen.len() > 1_000, "到達した状態の数: {}", seen.len());
}
