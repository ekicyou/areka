//! 純粋な判断（番の決まり（`plan_turns.rs`）・回収・番の決め直し・出来事）。
//! ファイルも時計もプロセスも触らない。
//!
//! 入口は [`apply`] 1 つ。いまの時刻と生死の答え（[`Presence`]）は引数で受けるので、同じ引数なら
//! いつ呼んでも同じ結果になる。状態が変わるたびに出来事（[`Event`]）を 1 件ずつ返し、ログへ
//! 書くのは呼び手の仕事。

use crate::error::Damage;
use crate::state::{
    DeskRequest, DeskSet, LastMerge, MergeRequest, Participant, ParticipantStatus, Recent,
    RecentKind, State, WaitKind, WaitRecord, WatchInfo,
};

#[path = "plan_turns.rs"]
mod turns;

pub use turns::{LoadPhase, blockers, load_phase};
use turns::{free_test, replan};
pub use turns::{held, merge_order, request_order};

/// 「作業中」の参加者の回収の訳。出来事の `why` と「最近の出来事」の `detail` に同じ綴りで載せる。
const WATCH_ABSENT: &str = "watch absent";
/// 「停止要請中」「止まった」の参加者の回収の訳。載せ方は [`WATCH_ABSENT`] と同じ。
const WAIT_ABSENT: &str = "wait absent";

/// 生死の口: その識別の、その種類の待ち（見張りを含む）のプロセスがいま居るか。
/// 実装は口の層が持ち、ここは尋ねるだけ。
pub trait Presence {
    fn is_present(&self, id: &str, kind: WaitKind) -> bool;
}

/// 状態を変えるコマンド。識別は「誰について」で、呼んだ者と違ってよい
/// （開発者が他の参加者の取り下げ・離脱を代わりに行える）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// 見張りの開始。参加を兼ねる（無ければ「作業中」で登録・あれば名前とリポジトリを更新）。
    /// `name` を省くと、初めての参加では識別が名前になり、2 度目からは元の名前のまま。
    Watch {
        id: String,
        name: Option<String>,
        repo: String,
        pid: u32,
    },
    /// マージの机の申し込み。参加を兼ねる。同じリポジトリをすでに待っている・持っているなら
    /// 二重に並べず、元の申し込みのままにする。
    Merge {
        id: String,
        name: Option<String>,
        repo: String,
        spec: String,
        bug: bool,
    },
    /// マージが済んだ: 持っている机を空け、直前のマージを記録し、参加を終える。
    Merged { id: String, pr: String, sha: String },
    /// 排他テストの机・ひとり占めの申し込み。参加を兼ねる。同じ組で待っている・持っているなら
    /// 二重に並べず、元の申し込みのままにする。申し込んだ者の状態（作業中・停止要請中・止まった）は
    /// 変えない。
    Request {
        id: String,
        name: Option<String>,
        repo: String,
        desks: DeskSet,
        purpose: String,
    },
    /// 返す。`None` はマージの机のほかの全部。負荷テストの申し込みを待ちながら排他テストの机を持つ者
    /// （停止待ち）は、どの机を名指しても申し込みごと取り下げる。ひとり占めも持つ者は、排他テストの
    /// 机だけを返せない。
    Return { id: String, desks: Option<DeskSet> },
    /// 「すでに走っている負荷テスト」の記録。参加を兼ねる。排他テストの机とひとり占めのどちらにも
    /// 持ち主が居なければ、停止要請を出さずに両方の持ち主にして走っている印を付ける。持ち主が
    /// 居れば何も変えない（参加もさせない）。
    LoadRunning {
        id: String,
        name: Option<String>,
        repo: String,
        purpose: String,
    },
    /// 「止まった」の報告。当てはまるのは「停止要請中」の参加者だけ。持っている排他テストの机は
    /// 空くが、停止待ちの申込者の机は残る。
    Stopped { id: String },
    /// 停止要請の取り消し: 「停止要請中」「止まった」の参加者を「作業中」へ戻す。`None` は全員。
    Unstop { id: Option<String> },
    /// 取り下げ: 申し込みと机を外す。参加者の記録は残す。
    Cancel { id: String },
    /// 離脱: 申し込み・机・待ちの記録を外し、参加者の記録を消す。
    Leave { id: String },
    /// 走っている待ち（マージ・負荷テスト・再開）の記録の登録。同じ識別・同じ種類の記録は
    /// 置き換え、種類が違えば並べる。見張りの記録は [`Command::Watch`] が置く。
    RegisterWait { record: WaitRecord },
    /// 待ち・見張りの記録の抹消（正常に終わる待ちが自分で呼ぶ）。記録が無ければ何も変えない。
    /// 見張りの記録を実際に消し、その参加者が「作業中」なら、見張りを立て直すまでの印を付ける。
    UnregisterWait { id: String, kind: WaitKind },
    /// 周期の一回り: 回収と番の決め直しだけを行う。
    Tick,
    /// そのリポジトリの記録を消す（`clear --repo`）: そのリポジトリの参加者を昇順に 1 人ずつ
    /// [`Command::Leave`] と同じに外し、そのリポジトリのマージの机に残る持ち主と待ち行列を外す
    /// （直前のマージの記録は残す）。
    ClearRepo { repo: String },
}

/// コマンドが当てはまったか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Applied,
    /// 当てはまらなかった（状態は変えていない）。文は ASCII で、端末へそのまま出す。
    NotApplied(&'static str),
}

/// 状態の変化 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Joined {
        id: String,
    },
    /// `why` は消えた訳の ASCII の名前。
    Left {
        id: String,
        why: &'static str,
    },
    Cancelled {
        id: String,
    },
    MergeRequested {
        repo: String,
        id: String,
        spec: String,
        bug: bool,
    },
    /// マージの番が来た。
    MergeGranted {
        repo: String,
        id: String,
    },
    Merged {
        repo: String,
        id: String,
        pr: String,
        sha: String,
    },
    DeskRequested {
        id: String,
        desks: DeskSet,
    },
    /// 机の番が来た。負荷テストの候補が停止要請の前に排他テストの机だけを取ったときも、`desks` を
    /// `Test` にして出す。`stopped` はひとり占めを含むときだけ中身が在る（そのとき止まっていた識別）。
    DeskGranted {
        id: String,
        desks: DeskSet,
        stopped: Vec<String>,
    },
    DeskReturned {
        id: String,
        desks: DeskSet,
    },
    /// 排他テストの机が空いた。`why` は `returned`・`stopped`・`reclaimed`・`cancelled`・`left`・
    /// `merged`。
    TestFreed {
        id: String,
        why: &'static str,
    },
    /// 「すでに走っている負荷テスト」が排他テストの机とひとり占めの持ち主として記録された。
    LoadRunning {
        id: String,
    },
    /// 停止要請が出た。`by` はひとり占めの候補（持ち主か、ひとり占めを含む最も早い申し込み）。
    StopRequested {
        id: String,
        by: String,
    },
    /// 候補の申し込みが停止の段へ進んだ。`id` は候補（申し込んだ者）。
    StopPhaseStarted {
        id: String,
    },
    Stopped {
        id: String,
    },
    /// 「作業中」へ戻った。`why` は戻った訳の ASCII の名前。
    Resumed {
        id: String,
        why: &'static str,
    },
    /// 停止要請の取り消しで「作業中」へ戻った。
    Unstopped {
        id: String,
    },
    /// 回収された（机・待ち行列・待ちの記録・参加者の記録が消えた）。`why` は訳の ASCII の文。
    Reclaimed {
        id: String,
        why: &'static str,
    },
    /// 待ち・見張りの記録が置かれた（置き換えを含む）。
    WaitRegistered {
        id: String,
        kind: WaitKind,
    },
    /// 待ち・見張りの記録が消えた。`why` は `ended`（自分で抹消した）か `absent`（殺されていた）。
    WaitRemoved {
        id: String,
        kind: WaitKind,
        why: &'static str,
    },
    /// 状態ファイルを空から作り直した。作るのは口の層で、判断は出さない。`backup` は読めなかった
    /// ファイルの退避先（ファイルが無かったので新しく作ったときは `None`）。`damage` は退避した
    /// 訳（ファイルが無かったので新しく作ったときは `None`）。
    Recovered {
        backup: Option<String>,
        damage: Option<Damage>,
    },
    /// 全部消した（`clear`）。作るのは口の層で、判断は出さない。`backup` は消す前のファイルの
    /// 退避先（状態ファイルが無かったときは `None`）。
    Cleared {
        backup: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// 状態が呼ぶ前と違うか（偽なら呼び手は何も書かない）。
    pub changed: bool,
    pub verdict: Verdict,
    pub events: Vec<Event>,
}

/// 判断の入口。毎回「回収 → コマンドの処理 → 番の決め直し」の順に行う。`caller` は呼んだ識別
/// （開発者の手の呼び出しは `None`）、`alive` は生死の口で、どちらも回収が使う。
pub fn apply(
    state: &mut State,
    cmd: &Command,
    caller: Option<&str>,
    now: u64,
    alive: &dyn Presence,
) -> Applied {
    let before = state.clone();
    let mut events = Vec::new();
    reclaim(state, caller, now, alive, &mut events);
    let verdict = match cmd {
        Command::Watch {
            id,
            name,
            repo,
            pid,
        } => {
            // 状態（作業中・停止要請中・止まった）は変えない。停止要請中・止まったのまま
            // 立て直した見張りは、それを読んで直ちに終わる。
            let participant = join(state, id, name.as_deref(), repo, now, &mut events);
            participant.watch = Some(WatchInfo {
                pid: *pid,
                since: now,
            });
            participant.awaiting_watch_since = None;
            let record = WaitRecord {
                id: id.clone(),
                kind: WaitKind::Watch,
                repo: Some(repo.clone()),
                pid: *pid,
                since: now,
            };
            put_wait(state, record, &mut events);
            Verdict::Applied
        }
        Command::Merge {
            id,
            name,
            repo,
            spec,
            bug,
        } => 'merge: {
            // 排他テストの机かひとり占めを持つ者は、返してから申し込む。断るときは
            // 状態を変えない（参加もさせない）ので、見るのは `join` より先。
            if held(state, id).is_some() {
                break 'merge Verdict::NotApplied("return the test and sole desks before merge");
            }
            // 机の申し込みを待つ者もマージの待ち行列に入れない。
            if state.requests.iter().any(|request| request.id == *id) {
                break 'merge Verdict::NotApplied(
                    "a desk request is waiting; merge after it is granted and returned",
                );
            }
            join(state, id, name.as_deref(), repo, now, &mut events);
            // 二重の判定はリポジトリごと（別のリポジトリの机は独立に申し込める）。
            let desk = state.merge.entry(repo.clone()).or_default();
            let holds = desk.holder.as_ref().is_some_and(|holder| holder.id == *id);
            if !holds && !desk.queue.iter().any(|request| request.id == *id) {
                desk.queue.push(MergeRequest {
                    id: id.clone(),
                    spec: spec.clone(),
                    bug: *bug,
                    requested: now,
                });
                events.push(Event::MergeRequested {
                    repo: repo.clone(),
                    id: id.clone(),
                    spec: spec.clone(),
                    bug: *bug,
                });
            }
            Verdict::Applied
        }
        Command::Merged { id, pr, sha } => {
            let mut held = false;
            for (repo, desk) in &mut state.merge {
                if let Some(holder) = desk.holder.take_if(|holder| holder.id == *id) {
                    held = true;
                    desk.last = Some(LastMerge {
                        pr: pr.clone(),
                        sha: sha.clone(),
                        spec: holder.spec,
                        at: now,
                    });
                    events.push(Event::Merged {
                        repo: repo.clone(),
                        id: id.clone(),
                        pr: pr.clone(),
                        sha: sha.clone(),
                    });
                }
            }
            if held {
                // 完了した spec のセッションは参加を終える。
                depart(state, id, "merged", "merged", now, &mut events);
                Verdict::Applied
            } else {
                Verdict::NotApplied("not the merge holder")
            }
        }
        Command::Request {
            id,
            name,
            repo,
            desks,
            purpose,
        } => turns::request(
            state,
            id,
            name.as_deref(),
            repo,
            *desks,
            purpose,
            now,
            &mut events,
        ),
        Command::Return { id, desks } => turns::give_back(state, id, *desks, now, &mut events),
        Command::LoadRunning {
            id,
            name,
            repo,
            purpose,
        } => turns::load_running(state, id, name.as_deref(), repo, purpose, now, &mut events),
        Command::Stopped { id } => match state.participants.get_mut(id) {
            Some(participant) if participant.status == ParticipantStatus::StopRequested => {
                participant.status = ParticipantStatus::Stopped;
                participant.since = now;
                events.push(Event::Stopped { id: id.clone() });
                // 止まった者は排他テストの机を持ち続けない。停止待ちの机だけは、自分の負荷テストの
                // ために取ってあるので残す。
                let waiting = turns::stop_waiting(state).is_some_and(|request| request.id == *id);
                if !waiting && state.test.as_ref().is_some_and(|holder| holder.id == *id) {
                    free_test(state, "stopped", now, &mut events);
                }
                Verdict::Applied
            }
            _ => Verdict::NotApplied("not asked to stop"),
        },
        Command::Unstop { id } => {
            // 取り消しの後は予約の段に見えてしまうので、停止の段の候補は取り消す前に求める。
            // 持ち主のための停止要請は、この後の番の決め直しが出し直す。
            let stopping = load_phase(state)
                .filter(|(_, phase)| *phase == LoadPhase::Stopping)
                .map(|(request, _)| request.clone());
            let mut any = false;
            for (key, participant) in state.participants.iter_mut() {
                let target = id.as_ref().is_none_or(|id| id == key);
                if target && back_to_work(participant, now) {
                    any = true;
                    events.push(Event::Unstopped { id: key.clone() });
                }
            }
            if any {
                if let Some(DeskRequest {
                    id, desks, purpose, ..
                }) = stopping
                {
                    turns::ask_to_stop(state, &id, desks, &purpose, now, &mut events);
                }
                Verdict::Applied
            } else {
                Verdict::NotApplied("nobody to unstop")
            }
        }
        Command::Cancel { id } => {
            if remove_from(state, id, "cancelled", now, &mut events) {
                events.push(Event::Cancelled { id: id.clone() });
            }
            Verdict::Applied
        }
        Command::Leave { id } => {
            depart(state, id, "leave", "left", now, &mut events);
            Verdict::Applied
        }
        Command::RegisterWait { record } => {
            put_wait(state, record.clone(), &mut events);
            Verdict::Applied
        }
        Command::UnregisterWait { id, kind } => {
            if drop_where(&mut state.waits, |wait| {
                wait.id == *id && wait.kind == *kind
            }) {
                events.push(Event::WaitRemoved {
                    id: id.clone(),
                    kind: *kind,
                    why: "ended",
                });
                // 終わりかけの見張りが抹消を呼ぶ直前に再開が入ると、この呼び出しの回収の段が
                // 「見張りが居る」と見て印を消している。見張りはここで終わるので、立て直すまで
                // 回収されないように付け直す（出来事は足さない）。
                if *kind == WaitKind::Watch
                    && let Some(participant) = state.participants.get_mut(id)
                    && participant.status == ParticipantStatus::Working
                {
                    participant.awaiting_watch_since = Some(now);
                }
            }
            Verdict::Applied
        }
        Command::Tick => Verdict::Applied,
        Command::ClearRepo { repo } => {
            // 規則は足さない: 外し方は `leave` のまま、空いた机の番と再開は続く番の決め直しが行う。
            let ids: Vec<String> = state
                .participants
                .iter()
                .filter(|(_, participant)| participant.repo == *repo)
                .map(|(id, _)| id.clone())
                .collect();
            for id in ids {
                depart(state, &id, "leave", "left", now, &mut events);
                state.push_recent(Recent {
                    at: now,
                    kind: RecentKind::Cleared,
                    id: Some(id),
                    detail: format!("repo={repo}"),
                });
            }
            // 残るのは参加者の記録の無い者・ほかのリポジトリの参加者の申し込み。机が無ければ作らない。
            if let Some(desk) = state.merge.get_mut(repo) {
                let holder = desk.holder.take().map(|holder| holder.id);
                let queued = desk.queue.drain(..).map(|request| request.id);
                for id in holder.into_iter().chain(queued) {
                    events.push(Event::Cancelled { id });
                }
            }
            Verdict::Applied
        }
    };
    replan(state, now, &mut events);
    Applied {
        changed: *state != before,
        verdict,
        events,
    }
}

/// 回収: 見張りの居ない「作業中」の参加者と、走らせていた待ちのプロセスが居なくなった
/// 「停止要請中」「止まった」の参加者（[`waits_are_dead`]）を、机・待ち行列・待ちの記録ごと外して
/// 記録を消し、「最近の出来事」に残す。続けて、プロセスの居ない（殺された）待ちの記録を消す
/// （先に消すと、待ちを殺された者と、初めから待っていない者を見分けられない）。
///
/// コマンドの処理より先に行うので、同じ呼び出しで登録する待ちの記録は、ここでは消えない。
fn reclaim(
    state: &mut State,
    caller: Option<&str>,
    now: u64,
    alive: &dyn Presence,
    events: &mut Vec<Event>,
) {
    let mut gone = Vec::new();
    let merging = |id: &str| {
        let mut queued = state.merge.values().flat_map(|desk| &desk.queue);
        queued.any(|request| request.id == id)
    };
    for (id, participant) in &mut state.participants {
        // 呼んだ識別は同じ呼び出しでは回収しない。
        let caller = caller == Some(id.as_str());
        if participant.status != ParticipantStatus::Working {
            // 見張りは停止要請で終わっているのが正常なので見ない。
            let stopped = participant.status == ParticipantStatus::Stopped;
            if !caller
                && waits_are_dead(
                    id,
                    stopped,
                    merging(id),
                    &state.requests,
                    &state.waits,
                    alive,
                )
            {
                gone.push((id.clone(), WAIT_ABSENT));
            }
            continue;
        }
        let present = alive.is_present(id, WaitKind::Watch);
        if participant.awaiting_watch_since.is_some() {
            // 再開してから見張りを立て直すまでは回収しない。見張りが居ると分かったら印だけ消す。
            if present {
                participant.awaiting_watch_since = None;
            }
        } else if !present && !caller {
            gone.push((id.clone(), WATCH_ABSENT));
        }
    }
    for (id, why) in gone {
        erase(state, &id, "reclaimed", now, events);
        state.push_recent(Recent {
            at: now,
            kind: RecentKind::Reclaimed,
            id: Some(id.clone()),
            detail: why.to_owned(),
        });
        events.push(Event::Reclaimed { id, why });
    }
    // 殺された待ち・見張りの記録: その識別の、その種類のプロセスが居ないもの（呼んだ識別のものも
    // 同じ。走っている待ちは自分のロックを握っているので「居る」と答えが返る）。
    state.waits.retain(|wait| {
        let present = alive.is_present(&wait.id, wait.kind);
        if !present {
            events.push(Event::WaitRemoved {
                id: wait.id.clone(),
                kind: wait.kind,
                why: "absent",
            });
        }
        present
    });
}

/// 「作業中」でない参加者の、今の状態に当てはまる待ち（「止まった」なら再開の待ち、机の申し込みか
/// マージの申し込みが並んでいれば、その番の待ち）の記録が在り、そのプロセスが 1 つも居ない。
///
/// 当てはまる記録が無ければ偽: 停止要請を受けて今のタスクを進めている者は待ちを走らせず、落ちた者と
/// 見分けが付かない。当てはまらない種類は、終わった待ちの消し損ねかもしれないので見ない。
fn waits_are_dead(
    id: &str,
    stopped: bool,
    merging: bool,
    requests: &[DeskRequest],
    waits: &[WaitRecord],
    alive: &dyn Presence,
) -> bool {
    let queued = requests.iter().any(|request| request.id == id);
    let fits = |kind| match kind {
        WaitKind::Resume => stopped,
        WaitKind::Request => queued,
        WaitKind::Merge => merging,
        WaitKind::Watch => false,
    };
    let of_id = waits.iter().filter(|wait| wait.id == id);
    let mut fitting = of_id.filter(|wait| fits(wait.kind)).peekable();
    fitting.peek().is_some() && fitting.all(|wait| !alive.is_present(id, wait.kind))
}

/// 参加を終える: [`erase`] で消し、何か消えたら出来事を 1 件。`freed` は排他テストの机を
/// 空けた訳。
fn depart(
    state: &mut State,
    id: &str,
    why: &'static str,
    freed: &'static str,
    now: u64,
    events: &mut Vec<Event>,
) {
    if erase(state, id, freed, now, events) {
        events.push(Event::Left {
            id: id.to_owned(),
            why,
        });
    }
}

/// その識別の申し込み・机・待ちの記録を外し、参加者の記録を消す。何か消えたら真。
/// 待ちの記録が消えることが、その識別の見張りと待ちが「記録が消えた」で終わる根拠。
fn erase(
    state: &mut State,
    id: &str,
    freed: &'static str,
    now: u64,
    events: &mut Vec<Event>,
) -> bool {
    let mut gone = remove_from(state, id, freed, now, events);
    gone |= drop_where(&mut state.waits, |wait| wait.id == id);
    gone |= state.participants.remove(id).is_some();
    gone
}

/// 参加: 無ければ「作業中」で登録し、あれば名前（渡されたときだけ）とリポジトリを更新する。
/// 参加者の記録を作るのはここだけ。
fn join<'a>(
    state: &'a mut State,
    id: &str,
    name: Option<&str>,
    repo: &str,
    now: u64,
    events: &mut Vec<Event>,
) -> &'a mut Participant {
    let participant = state.participants.entry(id.to_owned()).or_insert_with(|| {
        events.push(Event::Joined { id: id.to_owned() });
        Participant {
            id: id.to_owned(),
            name: id.to_owned(),
            since: now,
            ..Participant::default()
        }
    });
    if let Some(name) = name {
        participant.name = name.to_owned();
    }
    participant.repo = repo.to_owned();
    participant
}

/// 「停止要請中」「止まった」の参加者を「作業中」へ戻す（戻すのはここだけ）: 理由を消し、見張りを
/// 立て直すまでの印を付ける（見張りは停止要請で終わっているので、立て直すまでは回収しない）。
/// 戻したら真。「作業中」なら何もせず偽。
fn back_to_work(participant: &mut Participant, now: u64) -> bool {
    if participant.status == ParticipantStatus::Working {
        return false;
    }
    participant.status = ParticipantStatus::Working;
    participant.since = now;
    participant.stop_reason = None;
    participant.awaiting_watch_since = Some(now);
    true
}

/// [`back_to_work`] で戻し、戻したら表の鍵 `id` を載せた出来事 `Resumed` を 1 件。
fn resume(
    id: &str,
    participant: &mut Participant,
    why: &'static str,
    now: u64,
    events: &mut Vec<Event>,
) {
    if back_to_work(participant, now) {
        events.push(Event::Resumed {
            id: id.to_owned(),
            why,
        });
    }
}

/// 待ちの記録を置く。同じ識別・同じ種類の記録が在れば、その場で置き換える（種類が違えば並べる）。
/// 置いて状態が変わったら出来事を 1 件（同じ記録の置き直しは何も変えない）。
fn put_wait(state: &mut State, record: WaitRecord, events: &mut Vec<Event>) {
    let same = |wait: &&mut WaitRecord| wait.id == record.id && wait.kind == record.kind;
    let slot = state.waits.iter_mut().find(same);
    if slot.as_deref() == Some(&record) {
        return;
    }
    events.push(Event::WaitRegistered {
        id: record.id.clone(),
        kind: record.kind,
    });
    match slot {
        Some(wait) => *wait = record,
        None => state.waits.push(record),
    }
}

/// その識別の申し込みと机を、マージの机（全部のリポジトリ）・机の申し込み・排他テストの机・
/// ひとり占めから外す唯一の場所。外したら真。排他テストの机は [`free_test`] を通して訳 `freed`
/// を残す（取り下げ `cancelled`・離脱と `clear --repo` は `left`・マージ済み `merged`・
/// 回収 `reclaimed`）。
fn remove_from(
    state: &mut State,
    id: &str,
    freed: &'static str,
    now: u64,
    events: &mut Vec<Event>,
) -> bool {
    let mut removed = false;
    for desk in state.merge.values_mut() {
        removed |= drop_where(&mut desk.queue, |request| request.id == id);
        removed |= desk.holder.take_if(|holder| holder.id == id).is_some();
    }
    removed |= drop_where(&mut state.requests, |request| request.id == id);
    removed |= state.sole.take_if(|holder| holder.id == id).is_some();
    if state.test.as_ref().is_some_and(|holder| holder.id == id) {
        free_test(state, freed, now, events);
        removed = true;
    }
    removed
}

/// 当てはまる項目を落とす。1 つでも落としたら真。
fn drop_where<T>(items: &mut Vec<T>, mut gone: impl FnMut(&T) -> bool) -> bool {
    let before = items.len();
    items.retain(|item| !gone(item));
    items.len() != before
}

#[cfg(test)]
#[path = "plan_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "plan_desk_tests.rs"]
mod desk_tests;

#[cfg(test)]
#[path = "plan_stop_tests.rs"]
mod stop_tests;

#[cfg(test)]
#[path = "plan_reclaim_tests.rs"]
mod reclaim_tests;

#[cfg(test)]
#[path = "plan_clear_tests.rs"]
mod clear_tests;
