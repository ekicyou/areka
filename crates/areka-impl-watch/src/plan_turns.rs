//! 判断の中核の子: 机の申し込み・返し・走っている負荷テストの記録・排他テストの机の空け・番の
//! 決め直し（候補の段ごとに「排他テストの机を取る → 停止要請」か再開 → 渡せる申し込みへ渡すを
//! 繰り返す → マージの番）と、待ち行列の番の来る順。親の `plan.rs` と同じく、ファイルも時計も
//! プロセスもログも触らない。
//!
//! 候補（ひとり占めを含む最も早い申し込み）の段は状態に書かず、呼ぶたびに求める:
//! 申込者が排他テストの机を持つひとり占めを含む申し込み（停止待ち）が在れば、それが候補で停止の段。
//! 無ければ、候補のほかに「作業中」でなく停止要請の理由の主が候補の参加者が居れば停止の段、
//! 居なければ予約の段。予約の段では誰も止めず、待つ相手（候補が排他テストの机を含むならその机の
//! 持ち主、含まないならマージの机の持ち主）が居なくなった呼び出しで停止の段へ進む。停止の段では、
//! 排他テストの机を含む候補が先にその机を取り（申し込みは残す）、その後で停止要請を出す。
//!
//! 止まっていると数える者: 「止まった」の者と、候補（ひとり占めの持ち主が居ればその番）が済むまで
//! 机の来ない申し込みを待つ者。候補か持ち主の組が排他テストの机を含むなら待っている者の全員、
//! 含まないならひとり占めを含む申し込みを待つ者だけ。数える者には停止要請を出さない。
//!
//! 番の決まり:
//!
//! 1. ひとり占めだけの申し込みと排他テストの机だけの申し込みは、1 回で渡す。両方を含む申し込みは、
//!    停止の段へ進むときに排他テストの机を取り、4 が満ちたときにひとり占めを受けて待ち行列から
//!    外れる。待つ相手が初めから居なければ、どちらも同じ呼び出しの中で済む。
//! 2. 早い順に見て、渡せる最初の申し込みに渡すを、渡せるものが無くなるまで繰り返す。
//! 3. 排他テストの机だけの申し込みに渡せる: 持ち主が居ない、かつ申し込んだ者が「止まった」でない、
//!    かつ場面ごとに
//!    - 候補が無い: 誰でも。
//!    - 予約の段: 候補より前に並ぶ者か、どこかのリポジトリのマージの持ち主。
//!    - 停止の段: 「停止要請中」の者か、マージの持ち主（候補が机を取っていれば誰にも渡らない）。
//!    - ひとり占めの持ち主が居る: ひとり占めを含む申し込みが待たれていなければ誰でも、待たれて
//!      いれば停止の段と同じ。
//! 4. ひとり占めが渡せる: 停止の段の候補だけで、排他テストの机を含むなら自分が持ち主で、止まる
//!    必要のある全員とマージの持ち主の全員が、止まっていると数えられる。
//! 5. ひとり占めを受けた者は、止まっていても「作業中」へ戻す（排他テストの机を取っただけでは
//!    戻さない）。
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

/// 返す。`None` はマージの机のほかの全部。停止待ちの申込者は、どの机を名指しても申し込みごと
/// 取り下げる。再開は続く番の決め直しが行う。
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
    // 申し込みを残して机だけを空けると、続く番の決め直しが同じ者に机を渡し直す。
    if stop_waiting(state).is_some_and(|request| request.id == id) {
        drop_where(&mut state.requests, |request| request.id == id);
        free_test(state, "returned", now, events);
        events.push(Event::DeskReturned {
            id: id.to_owned(),
            desks: DeskSet::Test,
        });
        return Verdict::Applied;
    }
    let give = desks.unwrap_or(holds);
    let owns = (!give.has_test() || holds.has_test()) && (!give.has_sole() || holds.has_sole());
    if !owns {
        return Verdict::NotApplied("not the holder of that desk");
    }
    // 排他テストの机だけを外すと、計測の最中に別の者がその机を受けられるので、1 組のまま返させる。
    if holds == DeskSet::TestSole && give == DeskSet::Test {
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

/// 番を決め直す: 候補の段ごとに「排他テストの机を取る → 停止要請」か再開 → 渡せる最初の
/// 申し込みへ渡すを繰り返す → 候補が無ければマージの番。何度呼んでも同じ結果になる。
pub(super) fn replan(state: &mut State, now: u64, events: &mut Vec<Event>) {
    // 渡すことは候補を変えない（ひとり占めを含む申し込みは停止の段の候補にしか渡らず、渡せば同じ
    // 識別のまま持ち主になる）。だから段ごとの停止要請と再開を見回しの前に置ける。
    let Some((head, phase)) = load_phase(state).map(|(request, phase)| (request.clone(), phase))
    else {
        if let Some(sole) = &state.sole {
            if !sole.running {
                let (id, purpose) = (sole.id.clone(), sole.purpose.clone());
                let desks = held(state, &id).unwrap_or(DeskSet::Sole);
                ask_to_stop(state, &id, desks, &purpose, now, events);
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
    // 候補自身の理由も候補にする: 前の候補の理由が残ると、この候補が取り下げた後、前の候補の次の
    // 申し込みが、もう停止要請を出したものとして停止の段に見える。
    let own = state.participants.get_mut(&head.id);
    if let Some(own) = own.filter(|own| own.status != ParticipantStatus::Working) {
        own.stop_reason = Some(StopReason {
            by: head.id.clone(),
            purpose: head.purpose.clone(),
        });
    }
    if phase == LoadPhase::Reserved {
        // 早く並んだ申し込みが空いた排他テストの机を先に取り、その後で進める条件を見る。
        grant_all(state, Turn::Reserved(&head.id), now, events);
        if !blockers(state, &head, phase).is_clear() {
            for (key, participant) in state.participants.iter_mut() {
                if *key != head.id {
                    resume(key, participant, "load-reserved", now, events);
                }
            }
            // 再開した者の早い申し込みを同じ呼び出しで渡す（固定点を保つ）。
            grant_all(state, Turn::Reserved(&head.id), now, events);
            return;
        }
        events.push(Event::StopPhaseStarted {
            id: head.id.clone(),
        });
    }
    // 申し込みは残す: 待ちは申し込みが在る限り終わらないので、始まる前に番が来たと伝わらない。
    if head.desks.has_test() && state.test.is_none() {
        put_test_holder(state, &head, now);
        events.push(Event::DeskGranted {
            id: head.id.clone(),
            desks: DeskSet::Test,
            stopped: Vec::new(),
        });
    }
    ask_to_stop(state, &head.id, head.desks, &head.purpose, now, events);
    grant_all(state, Turn::Stopping(&head.id), now, events);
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

impl LoadPhase {
    /// 端末と読み物に出す段の綴り。
    pub const fn as_str(self) -> &'static str {
        match self {
            LoadPhase::Reserved => "reserved",
            LoadPhase::Stopping => "stopping",
        }
    }
}

/// 停止待ちの申し込み（ひとり占めを含む申し込みのうち、申込者が排他テストの机を持つもの）。
pub(super) fn stop_waiting(state: &State) -> Option<&DeskRequest> {
    let holder = state.test.as_ref()?;
    let mut requests = state.requests.iter();
    requests.find(|request| request.desks.has_sole() && request.id == holder.id)
}

/// 待たれている候補の申し込みと段。ひとり占めの持ち主が居るか、ひとり占めを含む申し込みが
/// 無ければ `None`。
pub fn load_phase(state: &State) -> Option<(&DeskRequest, LoadPhase)> {
    if state.sole.is_some() {
        return None;
    }
    // 時計が戻って後の申し込みの時刻が早くなっても、机を取った候補を替えない。
    if let Some(request) = stop_waiting(state) {
        return Some((request, LoadPhase::Stopping));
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

/// 先頭の申し込み（ひとり占めの持ち主が居ればその番）の机の組が `head` のとき、`id` を止まっていると
/// 数えるか。先頭が済むまで机の来ない申し込みを待つ者は、報告が無くても数える。
fn counts_as_stopped(state: &State, id: &str, head: DeskSet) -> bool {
    let participant = state.participants.get(id);
    let reported = participant.is_some_and(|p| p.status == ParticipantStatus::Stopped);
    let mut own = state.requests.iter().filter(|request| request.id == id);
    reported || own.any(|request| head.has_test() || request.desks.has_sole())
}

/// 候補を先へ進ませない相手（予約の段なら停止の段へ、停止の段ならひとり占めの番へ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blockers<'a> {
    /// 排他テストの机の持ち主（予約の段の、排他テストの机を含む候補だけ）。
    pub test: Option<&'a str>,
    /// まだ止まっていない参加者（停止の段だけ）。識別の昇順。
    pub participants: Vec<&'a str>,
    /// 済むのを待っているマージの机（リポジトリ, 持ち主）。リポジトリの昇順。
    pub merges: Vec<(&'a str, &'a str)>,
}

impl Blockers<'_> {
    /// 進める条件が満ちている。
    pub fn is_clear(&self) -> bool {
        self.test.is_none() && self.participants.is_empty() && self.merges.is_empty()
    }
}

/// 段 `phase` の候補 `request` を先へ進ませない相手を求める。
pub fn blockers<'a>(state: &'a State, request: &DeskRequest, phase: LoadPhase) -> Blockers<'a> {
    let merges = state.merge.iter().filter_map(|(repo, desk)| {
        let holder = desk.holder.as_ref()?;
        Some((repo.as_str(), holder.id.as_str()))
    });
    match phase {
        LoadPhase::Reserved if request.desks.has_test() => Blockers {
            test: state.test.as_ref().map(|holder| holder.id.as_str()),
            participants: Vec::new(),
            merges: Vec::new(),
        },
        LoadPhase::Reserved => Blockers {
            test: None,
            participants: Vec::new(),
            merges: merges.collect(),
        },
        LoadPhase::Stopping => {
            let moving = |id: &str| !counts_as_stopped(state, id, request.desks);
            Blockers {
                test: None,
                participants: need_stop(state, &request.id)
                    .filter(|id| moving(id))
                    .collect(),
                merges: merges.filter(|(_, id)| moving(id)).collect(),
            }
        }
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
/// 識別の昇順。
fn need_stop<'a>(state: &'a State, candidate: &str) -> impl Iterator<Item = &'a str> {
    let ids = state.participants.keys().map(String::as_str);
    ids.filter(move |id| *id != candidate && !holds_merge(state, id) && !waits_merge(state, id))
}

/// 候補のための停止要請: 止まる必要のある参加者のうち、止まっていると数えない「作業中」の者に
/// 停止要請を出し、候補のほかの「作業中」でない参加者の理由を候補へ付け替える。`head` は候補が
/// 求めている（持っている）机の組。
pub(super) fn ask_to_stop(
    state: &mut State,
    candidate: &str,
    head: DeskSet,
    purpose: &str,
    now: u64,
    events: &mut Vec<Event>,
) {
    // 候補が要る排他テストの机をまだ持っていなければ、新しい停止要請を出さない。理由の付け替えは
    // 続ける（止めると、残っている停止要請の理由の主が候補でなくなり、段の根拠が崩れる）。
    let ready = !head.has_test() || state.test.as_ref().is_some_and(|h| h.id == candidate);
    let asked: Vec<String> = need_stop(state, candidate)
        .filter(|id| ready && !counts_as_stopped(state, id, head))
        .map(str::to_owned)
        .collect();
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
        } else if asked.contains(key) {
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

/// 渡せる申し込みが無くなるまで渡す。渡すたびに申し込みが減るので、申し込みの数を
/// 超えて回らない。
fn grant_all(state: &mut State, turn: Turn<'_>, now: u64, events: &mut Vec<Event>) {
    while grant_one(state, turn, now, events) {}
}

/// 申し込みの早い順に見て、渡せる最初の申し込みへ番を渡し、待ち行列から外す。渡したら真。
fn grant_one(state: &mut State, turn: Turn<'_>, now: u64, events: &mut Vec<Event>) -> bool {
    let first = request_order(&state.requests)
        .into_iter()
        .find(|&nth| grantable(state, &state.requests[nth], turn));
    let Some(nth) = first else {
        return false;
    };
    let request = state.requests.remove(nth);
    let sole = request.desks.has_sole();
    // ひとり占めの番では、止まる必要のある全員が止まっていると数えられる（決まり 4）ので、それが
    // 止まった一覧。
    let stopped = if sole {
        need_stop(state, &request.id).map(str::to_owned).collect()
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
    // ひとり占めと並べた排他テストの机は、停止待ちに入ったときに取ってある。
    if !sole {
        put_test_holder(state, &request, now);
    }
    true
}

/// 申し込んだ者を排他テストの机の持ち主にする。
fn put_test_holder(state: &mut State, request: &DeskRequest, now: u64) {
    state.test = Some(TestHolder {
        id: request.id.clone(),
        purpose: request.purpose.clone(),
        requested: request.requested,
        granted: now,
    });
}

/// その申し込みに、場面 `turn` で番を渡せるか（決まり 3・4）。
fn grantable(state: &State, request: &DeskRequest, turn: Turn<'_>) -> bool {
    if request.desks.has_sole() {
        let Turn::Stopping(candidate) = turn else {
            return false;
        };
        let test = state.test.as_ref();
        return request.id == candidate
            && (!request.desks.has_test() || test.is_some_and(|holder| holder.id == candidate))
            && blockers(state, request, LoadPhase::Stopping).is_clear();
    }
    // 排他テストの机だけの申し込み。
    if state.test.is_some() {
        return false;
    }
    let participant = state.participants.get(&request.id);
    let own = participant.map_or(ParticipantStatus::Working, |participant| participant.status);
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

#[cfg(test)]
#[path = "plan_take_tests.rs"]
mod take_tests;
