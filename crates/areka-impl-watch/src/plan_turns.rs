//! 判断の中核の子: 机の申し込み・返し・走っている負荷テストの記録・排他テストの机の空け・番の
//! 決め直し（候補の段ごとに停止要請か再開 → 渡せる申し込みへ渡すを繰り返す → マージの番）と、
//! 待ち行列の番の来る順。親の `plan.rs` と同じく、ファイルも時計もプロセスもログも触らない。
//!
//! 候補（ひとり占めを含む最も早い申し込み）の段は状態に書かず、呼ぶたびに求める:
//! 候補のほかに、「作業中」でなく停止要請の理由の主が候補の参加者が居れば停止の段、居なければ
//! 予約の段。予約の段では誰も止めず、進める条件（マージの机の持ち主が居ない・候補が排他テストの
//! 机を含むならその机も空き）が満ちた呼び出しで停止の段へ進み、停止要請を出す。
//!
//! 番の決まり:
//!
//! 1. 申し込みに並べた机が全部渡せるときだけ、同じ呼び出しの中で全部を渡す（一部だけ渡さない）。
//! 2. 早い順に見て、渡せる最初の申し込みに渡すを、渡せるものが無くなるまで繰り返す（渡せない
//!    申し込みのために机を取っておかない）。
//! 3. 排他テストの机が渡せる: 持ち主が居ない、かつ申し込んだ者が「止まった」でない、かつ場面ごとに
//!    - 候補が無い: 誰でも。
//!    - 予約の段: 候補より前に並ぶ者か、どこかのリポジトリのマージの持ち主。
//!    - 停止の段: 「停止要請中」の者か、マージの持ち主。
//!    - ひとり占めの持ち主が居る: ひとり占めを含む申し込みが待たれていなければ誰でも、待たれて
//!      いれば停止の段と同じ。
//!
//!    ひとり占めを含む申し込み自身の排他テストの机には但し書きを掛けない。
//! 4. ひとり占めが渡せる: 停止の段の候補だけで、止まる必要のある全員が「止まった」、かつどの
//!    リポジトリにもマージの持ち主が居ない。
//! 5. ひとり占めを含まない申し込みは、申し込んだ者が「止まった」なら渡さない。ひとり占めを含む
//!    申し込みは渡し、そのとき「作業中」へ戻す。
//! 6. マージの番は、候補（ひとり占めの持ち主か、ひとり占めを含む申し込み）が在る間は出さない。

use super::{Event, Verdict, drop_where, join, resume};
use crate::state::{
    DeskRequest, DeskSet, MergeDesk, MergeHolder, MergeRequest, ParticipantStatus, Recent,
    RecentKind, SoleHolder, State, StopReason, TestHolder,
};

/// 持ちながらの申し込みの断り。
const HELD: &str = "desks are held; only a merge holder may add the test desk";

/// 申し込み（参加を兼ねる）。状態を変えない断りは参加より先に見る。
#[allow(clippy::too_many_arguments)]
pub(super) fn request(
    state: &mut State,
    id: &str,
    name: Option<&str>,
    repo: &str,
    desks: DeskSet,
    purpose: &str,
    now: u64,
    events: &mut Vec<Event>,
) -> Verdict {
    // 1. 自分の申し込みが待っている。
    if let Some(waiting) = state.requests.iter().find(|request| request.id == id) {
        return if waiting.desks == desks {
            Verdict::Applied
        } else {
            Verdict::NotApplied("a different desk request is already waiting")
        };
    }
    // 2. 机を持つ: 同じ組なら直ちに番。
    if let Some(holds) = held(state, id) {
        return if holds == desks {
            Verdict::Applied
        } else {
            Verdict::NotApplied(HELD)
        };
    }
    // 3. マージの机を持つ: 足せるのは排他テストの机だけ。
    if holds_merge(state, id) && desks != DeskSet::Test {
        return Verdict::NotApplied(HELD);
    }
    // 3a. マージの机を待つ。
    if waits_merge(state, id) {
        return Verdict::NotApplied(
            "a merge request is waiting; request desks after the merge desk is granted",
        );
    }
    // 4. 参加して末尾へ並ぶ。申し込んだ者の状態（作業中・停止要請中・止まった）は変えない。
    join(state, id, name, repo, now, events);
    state.requests.push(DeskRequest {
        id: id.to_owned(),
        desks,
        purpose: purpose.to_owned(),
        requested: now,
    });
    events.push(Event::DeskRequested {
        id: id.to_owned(),
        desks,
    });
    Verdict::Applied
}

/// 返す。`None` はマージの机のほかの全部。再開は続く番の決め直しが行う。
pub(super) fn give_back(
    state: &mut State,
    id: &str,
    desks: Option<DeskSet>,
    now: u64,
    events: &mut Vec<Event>,
) -> Verdict {
    let Some(holds) = held(state, id) else {
        return match desks {
            Some(_) => Verdict::NotApplied("not the holder of that desk"),
            None => Verdict::NotApplied("holds no desk to return"),
        };
    };
    let give = desks.unwrap_or(holds);
    let owns = (!give.has_test() || holds.has_test()) && (!give.has_sole() || holds.has_sole());
    if !owns {
        return Verdict::NotApplied("not the holder of that desk");
    }
    // 走っている負荷テストの記録は 2 つの机を 1 組で持つ（状態の不変）。排他テストの机だけを
    // 外すと、走っている計測の最中に別の者が排他テストの机を受けられるので、1 組のまま返させる。
    let running = state.sole.as_ref().is_some_and(|sole| sole.running);
    if running && give == DeskSet::Test {
        return Verdict::NotApplied("a running load test returns test and sole together");
    }
    if give.has_sole() {
        state.sole = None;
    }
    if give.has_test() {
        free_test(state, "returned", now, events);
    }
    events.push(Event::DeskReturned {
        id: id.to_owned(),
        desks: give,
    });
    Verdict::Applied
}

/// 走っている負荷テストの記録: 両方の机が空いていれば、停止要請を出さずに両方の持ち主にする。
/// 断るときは状態を変えない（参加もさせない）。
pub(super) fn load_running(
    state: &mut State,
    id: &str,
    name: Option<&str>,
    repo: &str,
    purpose: &str,
    now: u64,
    events: &mut Vec<Event>,
) -> Verdict {
    if state.test.is_some() || state.sole.is_some() {
        return Verdict::NotApplied("the test desk or the sole desk already has a holder");
    }
    // マージの机を待つ者は持ち主にしない（持ち主はマージの待ち行列に居ない形を保つ）。
    if waits_merge(state, id) {
        return Verdict::NotApplied(
            "a merge request is waiting; record the running load after the merge desk is granted",
        );
    }
    let participant = join(state, id, name, repo, now, events);
    events.push(Event::LoadRunning { id: id.to_owned() });
    // 止まっていた者も、自分の負荷テストのために「作業中」へ戻る（番を受けた持ち主と同じ）。
    resume(id, participant, "load-running", now, events);
    drop_where(&mut state.requests, |request| request.id == id);
    state.test = Some(TestHolder {
        id: id.to_owned(),
        purpose: purpose.to_owned(),
        requested: now,
        granted: now,
    });
    state.sole = Some(SoleHolder {
        id: id.to_owned(),
        purpose: purpose.to_owned(),
        requested: now,
        granted: now,
        running: true,
        stopped: Vec::new(),
    });
    Verdict::Applied
}

/// 排他テストの机を空ける唯一の道: 持ち主を外し、出来事 `TestFreed` と最近の出来事に訳を残す。
/// 持ち主が居なければ何もしない。
pub(super) fn free_test(state: &mut State, why: &'static str, now: u64, events: &mut Vec<Event>) {
    let Some(holder) = state.test.take() else {
        return;
    };
    events.push(Event::TestFreed {
        id: holder.id.clone(),
        why,
    });
    state.push_recent(Recent {
        at: now,
        kind: RecentKind::TestFreed,
        id: Some(holder.id),
        detail: why.to_owned(),
    });
}

/// 番を決め直す: 候補の段ごとに停止要請か再開 → 渡せる最初の申し込みへ渡すを繰り返す →
/// 候補が無ければマージの番。何度呼んでも同じ結果になる。
pub(super) fn replan(state: &mut State, now: u64, events: &mut Vec<Event>) {
    // 渡すことは候補を変えない（ひとり占めを含む申し込みは停止の段の候補にしか渡らず、渡せば同じ
    // 識別のまま持ち主になる）。だから段ごとの停止要請と再開を見回しの前に置ける。
    let Some((id, purpose, phase)) = load_phase(state)
        .map(|(request, phase)| (request.id.clone(), request.purpose.clone(), phase))
    else {
        if let Some(sole) = &state.sole {
            let (id, purpose, running) = (sole.id.clone(), sole.purpose.clone(), sole.running);
            if !running {
                ask_to_stop(state, &id, &purpose, now, events);
            }
            grant_all(state, Turn::Held, now, events);
            return;
        }
        for (key, participant) in state.participants.iter_mut() {
            resume(key, participant, "no-sole", now, events);
        }
        grant_all(state, Turn::Free, now, events);
        grant_merges(state, now, events);
        return;
    };
    if phase == LoadPhase::Reserved {
        // 早く並んだ申し込みが空いた排他テストの机を先に取り、その後で進める条件を見る。
        grant_all(state, Turn::Reserved(&id), now, events);
        let clear =
            load_phase(state).is_some_and(|(request, _)| blockers(state, request).is_clear());
        if !clear {
            for (key, participant) in state.participants.iter_mut() {
                if *key != id {
                    resume(key, participant, "load-reserved", now, events);
                }
            }
            // 再開した者の早い申し込みを同じ呼び出しで渡す（固定点を保つ）。
            grant_all(state, Turn::Reserved(&id), now, events);
            return;
        }
        events.push(Event::StopPhaseStarted { id: id.clone() });
    }
    ask_to_stop(state, &id, &purpose, now, events);
    grant_all(state, Turn::Stopping(&id), now, events);
    // ひとり占めが渡ると場面が変わる。残りの申し込みを同じ呼び出しで見直す（固定点を保つ）。
    if state.sole.is_some() {
        grant_all(state, Turn::Held, now, events);
    }
}

/// 番の決め直しの中の場面（状態には書かない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn<'a> {
    /// 候補が無い。
    Free,
    /// ひとり占めの持ち主が居る。
    Held,
    /// 候補の申し込みが予約の段。
    Reserved(&'a str),
    /// 候補の申し込みが停止の段。
    Stopping(&'a str),
}

/// ひとり占めを含む申し込みの段（状態には書かず、呼ぶたびに求める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadPhase {
    Reserved,
    Stopping,
}

/// 待たれている候補の申し込みと段。ひとり占めの持ち主が居るか、ひとり占めを含む申し込みが
/// 無ければ `None`。
pub fn load_phase(state: &State) -> Option<(&DeskRequest, LoadPhase)> {
    if state.sole.is_some() {
        return None;
    }
    let request = request_order(&state.requests)
        .into_iter()
        .map(|nth| &state.requests[nth])
        .find(|request| request.desks.has_sole())?;
    // 候補自身は前の負荷テストのために止まっていることがあるので見ない。
    let stopping = state.participants.iter().any(|(key, participant)| {
        *key != request.id
            && participant.status != ParticipantStatus::Working
            && participant
                .stop_reason
                .as_ref()
                .is_some_and(|reason| reason.by == request.id)
    });
    let phase = if stopping {
        LoadPhase::Stopping
    } else {
        LoadPhase::Reserved
    };
    Some((request, phase))
}

/// 候補を停止の段へ進ませない相手。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blockers<'a> {
    /// 排他テストの机の持ち主（候補が排他テストの机を含むときだけ）。
    pub test: Option<&'a str>,
    /// 持ち主の居るマージの机（リポジトリ, 持ち主）。リポジトリの昇順。
    pub merges: Vec<(&'a str, &'a str)>,
}

impl Blockers<'_> {
    /// 進める条件が満ちている。
    pub fn is_clear(&self) -> bool {
        self.test.is_none() && self.merges.is_empty()
    }
}

/// 候補を停止の段へ進ませない相手を求める。
pub fn blockers<'a>(state: &'a State, request: &DeskRequest) -> Blockers<'a> {
    let test = state
        .test
        .as_ref()
        .filter(|_| request.desks.has_test())
        .map(|holder| holder.id.as_str());
    let merges = state.merge.iter().filter_map(|(repo, desk)| {
        let holder = desk.holder.as_ref()?;
        Some((repo.as_str(), holder.id.as_str()))
    });
    Blockers {
        test,
        merges: merges.collect(),
    }
}

/// どこかのリポジトリでマージの机を持つ。
fn holds_merge(state: &State, id: &str) -> bool {
    let holds = |desk: &MergeDesk| desk.holder.as_ref().is_some_and(|h| h.id == id);
    state.merge.values().any(holds)
}

/// どこかのリポジトリでマージの机を待つ。
fn waits_merge(state: &State, id: &str) -> bool {
    let waits = |desk: &MergeDesk| desk.queue.iter().any(|request| request.id == id);
    state.merge.values().any(waits)
}

/// 止まる必要のある参加者: 候補・マージの持ち主・マージ待ち（どのリポジトリでも）を除く全員。
fn need_stop(state: &State, candidate: &str) -> Vec<String> {
    let exempt = |id: &str| id == candidate || holds_merge(state, id) || waits_merge(state, id);
    let ids = state.participants.keys().filter(|id| !exempt(id));
    ids.cloned().collect()
}

/// 候補のための停止要請: 止まる必要のある参加者のうち「作業中」の者に停止要請を出し、
/// 候補のほかの「作業中」でない参加者の理由を候補へ付け替える。
pub(super) fn ask_to_stop(
    state: &mut State,
    candidate: &str,
    purpose: &str,
    now: u64,
    events: &mut Vec<Event>,
) {
    let need = need_stop(state, candidate);
    let reason = || StopReason {
        by: candidate.to_owned(),
        purpose: purpose.to_owned(),
    };
    for (key, participant) in state.participants.iter_mut() {
        if key == candidate {
            continue;
        }
        if participant.status != ParticipantStatus::Working {
            // 前の候補の印が残ると、後で別の候補が選ばれたときに停止の段の根拠を誤らせる。
            // 状態と時刻は変えないので、走っている待ちは終わらない。
            if participant
                .stop_reason
                .as_ref()
                .is_none_or(|r| r.by != candidate)
            {
                participant.stop_reason = Some(reason());
            }
        } else if need.contains(key) {
            participant.status = ParticipantStatus::StopRequested;
            participant.since = now;
            participant.stop_reason = Some(reason());
            events.push(Event::StopRequested {
                id: key.clone(),
                by: candidate.to_owned(),
            });
        }
    }
}

/// 渡せる申し込みが無くなるまで渡す。渡すたびに机が埋まるか申し込みが減るので、申し込みの数を
/// 超えて回らない。
fn grant_all(state: &mut State, turn: Turn<'_>, now: u64, events: &mut Vec<Event>) {
    while grant_one(state, turn, now, events) {}
}

/// 申し込みの早い順に見て、渡せる最初の申し込みへ並べた机を全部渡す。渡したら真。
fn grant_one(state: &mut State, turn: Turn<'_>, now: u64, events: &mut Vec<Event>) -> bool {
    let first = request_order(&state.requests)
        .into_iter()
        .find(|&nth| grantable(state, &state.requests[nth], turn));
    let Some(nth) = first else {
        return false;
    };
    let request = state.requests.remove(nth);
    let sole = request.desks.has_sole();
    // ひとり占めの番では、止まる必要のある全員が「止まった」（決まり 4）なので、それが止まった一覧。
    let stopped = if sole {
        need_stop(state, &request.id)
    } else {
        Vec::new()
    };
    events.push(Event::DeskGranted {
        id: request.id.clone(),
        desks: request.desks,
        stopped: stopped.clone(),
    });
    if sole {
        // 止まっていた者が番を受けたら、自分の負荷テストのために「作業中」へ戻る（決まり 5）。
        if let Some(participant) = state.participants.get_mut(&request.id) {
            resume(&request.id, participant, "sole-granted", now, events);
        }
        state.sole = Some(SoleHolder {
            id: request.id.clone(),
            purpose: request.purpose.clone(),
            requested: request.requested,
            granted: now,
            running: false,
            stopped,
        });
    }
    if request.desks.has_test() {
        state.test = Some(TestHolder {
            id: request.id,
            purpose: request.purpose,
            requested: request.requested,
            granted: now,
        });
    }
    true
}

/// その申し込みに、場面 `turn` で並べた机が全部渡せるか（決まり 1・3〜5）。
fn grantable(state: &State, request: &DeskRequest, turn: Turn<'_>) -> bool {
    if request.desks.has_test() && state.test.is_some() {
        return false;
    }
    let status = |id: &str| {
        let participant = state.participants.get(id);
        participant.map_or(ParticipantStatus::Working, |participant| participant.status)
    };
    if request.desks.has_sole() {
        let Turn::Stopping(candidate) = turn else {
            return false;
        };
        let merging = state.merge.values().any(|desk| desk.holder.is_some());
        let stopped = |id: &String| status(id) == ParticipantStatus::Stopped;
        return request.id == candidate
            && !merging
            && need_stop(state, &request.id).iter().all(stopped);
    }
    // 排他テストの机だけの申し込み。
    let own = status(&request.id);
    if own == ParticipantStatus::Stopped {
        return false;
    }
    let asked_or_merging =
        || own == ParticipantStatus::StopRequested || holds_merge(state, &request.id);
    match turn {
        Turn::Free => true,
        Turn::Held => {
            !state.requests.iter().any(|other| other.desks.has_sole()) || asked_or_merging()
        }
        Turn::Reserved(candidate) => {
            // 同じ秒は行列の前が先（`pos=` と同じ順）。
            let order = request_order(&state.requests);
            let rank = |id: &str| order.iter().position(|&nth| state.requests[nth].id == id);
            rank(&request.id) < rank(candidate) || holds_merge(state, &request.id)
        }
        Turn::Stopping(_) => asked_or_merging(),
    }
}

/// マージの番: 持ち主の居ないリポジトリごとに、バグ優先 → 申し込みの時刻が早い順で 1 人を
/// 持ち主にする。リポジトリ同士は独立。
fn grant_merges(state: &mut State, now: u64, events: &mut Vec<Event>) {
    for (repo, desk) in &mut state.merge {
        if desk.holder.is_some() {
            continue;
        }
        let Some(&first) = merge_order(&desk.queue).first() else {
            continue;
        };
        let request = desk.queue.remove(first);
        events.push(Event::MergeGranted {
            repo: repo.clone(),
            id: request.id.clone(),
        });
        desk.holder = Some(MergeHolder {
            id: request.id,
            spec: request.spec,
            bug: request.bug,
            requested: request.requested,
            granted: now,
        });
    }
}

/// その識別が持つ排他テストの机・ひとり占めの組（持っていなければ `None`）。`wait` と `cli` も使う。
pub fn held(state: &State, id: &str) -> Option<DeskSet> {
    let test = state.test.as_ref().is_some_and(|holder| holder.id == id);
    let sole = state.sole.as_ref().is_some_and(|holder| holder.id == id);
    DeskSet::from_parts(test, sole)
}

/// マージの待ち行列の、番の来る順の添字: バグ優先 → 申し込みの早い順・同点は行列の前。
/// 番を選ぶ鍵はここにしか書かない（読み物と `pos=` も同じ順で並べる）。
pub fn merge_order(queue: &[MergeRequest]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..queue.len()).collect();
    order.sort_by_key(|&index| (!queue[index].bug, queue[index].requested));
    order
}

/// 机の申し込みの来る順の添字: 申し込みの早い順・同点は行列の前（読み物と `pos=` も同じ順）。
pub fn request_order(requests: &[DeskRequest]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by_key(|&index| requests[index].requested);
    order
}

#[cfg(test)]
#[path = "plan_turns_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "plan_liveness_tests.rs"]
mod liveness_tests;

#[cfg(test)]
#[path = "plan_phase_tests.rs"]
mod phase_tests;
