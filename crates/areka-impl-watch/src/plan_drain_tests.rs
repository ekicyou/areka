//! `plan::turns` の待ちが終わることのテスト: 新しい申し込みを止め、残りの手をどの順で行っても全員の待ちが終わる。
//! 待ちのプロセスを走らせていた 1 人が落ちても、残りの者の待ちは終わる。

use std::collections::HashSet;

use super::super::super::test_support::{FakePresence, give_back, merged, stopped, wait_record};
use super::super::{holds_merge, waits_merge};
use super::{
    DEPTH, IDS, OLD_DEPTH, PERMS, bare, explore, fresh_start, holds_desk, in_requests, key_as,
    old_starts, step_with, stop_waiting_id,
};
use crate::plan::Command;
use crate::state::{ParticipantStatus, State, WaitKind};
use crate::test_support::T0;

/// 出発点: 始まりからと古い形からの 2 つの全探索で届いた状態の全部。
fn reached_states() -> Vec<(State, String)> {
    let mut reached = explore(fresh_start(), DEPTH);
    reached.append(&mut explore(old_starts(), OLD_DEPTH));
    reached
}

/// `id` に残っている手の全部（新しい申し込みは無い）: 持っている机を全部返す・マージを終える・
/// 「止まった」を報告する。待っている者は諦めない: 停止待ちの申込者は机を返さず、机の番を待つ者は
/// `merged` も `stopped` も呼ばない。別のリポジトリのマージを待つ持ち主は、自分のマージを終えられる。
fn moves_of(state: &State, id: &str) -> Vec<Command> {
    let asks = in_requests(state, id);
    let participant = state.participants.get(id);
    let asked = participant.is_some_and(|p| p.status == ParticipantStatus::StopRequested);
    let mut moves = Vec::new();
    if holds_desk(state, id) && stop_waiting_id(state) != Some(id) {
        moves.push(give_back(id, None));
    }
    if holds_merge(state, id) && !asks {
        moves.push(merged(id));
    }
    if asked && !asks && !waits_merge(state, id) {
        moves.push(stopped(id));
    }
    moves
}

/// 誰も待っていない: 机の申し込みもマージの待ちも無く、参加者は全員「作業中」。`dead` は数えない。
fn nobody_waits(state: &State, dead: Option<&str>) -> bool {
    let others = |id: &str| dead != Some(id);
    let mut queues = state.merge.values().flat_map(|desk| &desk.queue);
    let mut participants = state.participants.iter();
    !state.requests.iter().any(|request| others(&request.id))
        && !queues.any(|waiting| others(&waiting.id))
        && participants.all(|(id, p)| !others(id) || p.status == ParticipantStatus::Working)
}

/// `id` が今の状態で走らせている待ちの種類。「作業中」なら見張りを立てているものとする。
/// 停止要請を受けて今のタスクを進めている者は、何も走らせていない。
fn running_waits(state: &State, id: &str) -> Vec<WaitKind> {
    let status = state.participants.get(id).map(|p| p.status);
    let kinds = [
        (WaitKind::Watch, status == Some(ParticipantStatus::Working)),
        (WaitKind::Resume, status == Some(ParticipantStatus::Stopped)),
        (WaitKind::Request, in_requests(state, id)),
        (WaitKind::Merge, waits_merge(state, id)),
    ];
    let running = kinds.into_iter().filter(|(_, running)| *running);
    running.map(|(kind, _)| kind).collect()
}

/// 残りの手を全部の順で進める深さ優先の探索。輪も行き詰まりも無いと分かった状態は `done` に入れ、
/// 二度たどらない。
#[derive(Default)]
struct Walk {
    done: HashSet<Vec<u8>>,
    /// 今の道の上の状態の鍵と、そこへ着いたときの `trail` の長さ。
    path: Vec<(Vec<u8>, usize)>,
    trail: String,
    /// 2 つ以上の手から選べた状態の数。
    forks: usize,
    /// 落ちた参加者（手を打たない）と、その待ちのプロセスがどれも居ない生死。
    dead: Option<&'static str>,
    presence: FakePresence,
}

impl Walk {
    fn start(&mut self, state: &State, trail: &str) {
        self.trail = format!("{trail} ここから残りの手:");
        self.visit(state);
    }

    /// `id` が、走らせていた待ちの記録 `waits` を残して落ちたところから始める。
    fn start_without(&mut self, id: &'static str, waits: &[WaitKind], state: &State, trail: &str) {
        use WaitKind::{Merge, Request, Resume, Watch};
        self.dead = Some(id);
        self.presence = [Watch, Merge, Request, Resume]
            .into_iter()
            .fold(FakePresence::all_present(), |presence, kind| {
                presence.absent(id, kind)
            });
        self.trail = format!("{trail} ここで {id} が落ちる（{waits:?}）。残りの者の手:");
        let mut state = state.clone();
        state.waits = waits.iter().map(|kind| wait_record(id, *kind)).collect();
        self.visit(&state);
    }

    /// [`bare`] に加え、落ちた者の回収を決める待ちの記録と印は残す。
    fn strip(&self, state: State) -> State {
        let of_dead = |id: &str| self.dead == Some(id);
        let mut waits = state.waits.clone();
        waits.retain(|wait| of_dead(&wait.id));
        let dead = self.dead.and_then(|id| state.participants.get(id));
        let awaiting = dead.and_then(|participant| participant.awaiting_watch_since);
        let mut state = bare(state);
        state.waits = waits;
        if let Some(dead) = self.dead.and_then(|id| state.participants.get_mut(id)) {
            dead.awaiting_watch_since = awaiting;
        }
        state
    }

    /// 参加者を入れ替えた姿は別の状態と数え、輪の手順を名前のまま読めるようにする。リポジトリの
    /// 入れ替えは同じと数えるが、輪は見逃さず、無い輪も出さない（判断はリポジトリの名前に依らず、
    /// 入れ替えた姿へ戻る手順は、もう一度くり返せば元の姿へ戻る）。落ちた者が外れた後は、誰も
    /// 落ちていないときと同じ状態になる。
    fn key(&self, state: &State) -> Vec<u8> {
        let mut key = key_as(state, &PERMS[0]);
        if let Some((id, dead)) = self
            .dead
            .and_then(|id| Some((id, state.participants.get(id)?)))
        {
            key.extend(id.bytes());
            key.push(u8::from(dead.awaiting_watch_since.is_some()));
            key.extend(state.waits.iter().map(|wait| wait.kind as u8));
        }
        key
    }

    /// 残っている手と行き先の全部。落ちた者が居れば、状態を変える周期の一回りも手に数える。
    fn next(&self, state: &State) -> Vec<(Command, State)> {
        let alive = IDS.iter().filter(|id| self.dead != Some(id));
        let mut commands: Vec<_> = alive.flat_map(|id| moves_of(state, id)).collect();
        commands.extend(self.dead.map(|_| Command::Tick));
        let stepped = commands.into_iter().filter_map(|cmd| {
            let (after, got) = step_with(state, &cmd, &self.presence, &self.trail);
            (got.changed || cmd != Command::Tick).then(|| (cmd, self.strip(after)))
        });
        stepped.collect()
    }

    fn visit(&mut self, state: &State) {
        let key = self.key(state);
        if self.done.contains(&key) {
            return;
        }
        if let Some((_, since)) = self.path.iter().find(|(known, _)| *known == key) {
            let (before, round) = self.trail.split_at(*since);
            panic!("同じ状態に戻る輪が在る: {before} 【輪の始まり】{round} 【始まりへ戻る】");
        }
        let moves = self.next(state);
        assert!(
            !moves.is_empty() || nobody_waits(state, self.dead),
            "待っている者が残ったまま手が尽きた: {}: {state:?}",
            self.trail
        );
        self.forks += usize::from(moves.len() > 1);
        let here = self.trail.len();
        self.path.push((key.clone(), here));
        for (cmd, after) in &moves {
            self.trail.push_str(&format!(" {cmd:?};"));
            self.visit(after);
            self.trail.truncate(here);
        }
        self.path.pop();
        self.done.insert(key);
    }
}

/// debug で、出発点を作る分を合わせて約 1.5 秒（[`DEPTH`] と同じ機械で測った値）。
#[test]
fn every_order_of_the_remaining_moves_ends_every_wait() {
    let mut walk = Walk::default();
    for (state, trail) in reached_states() {
        walk.start(&state, &trail);
    }
    // 順の選べる状態を実際に通っている（1 通りの順しか無いなら、この検査は何も足さない）。
    assert!(
        walk.forks > 1_000,
        "手を選べた状態の数: {} / {}",
        walk.forks,
        walk.done.len()
    );
}

/// 待ちのプロセスを走らせていた 1 人が落ちても、残りの者の手と周期の一回りだけで、残りの者の待ちが
/// 終わる。落とさないのは、待ちのプロセスを走らせていない「停止要請中」の者（ひとり占めだけの
/// 申し込みが先頭のときに排他テストの机を受けて、持ったまま落ちた者を含む）: 今のタスクを進めている
/// 者と見分けが付かず、自動では外れない。
///
/// 「作業中」の者は、見張りを立てているものとしても、再開してから見張りを立て直すまでの間に番を
/// 待っているものとしても落とす。その間に何も待たずに落ちた者は、生きている者と見分けが付かず
/// 外れないので、ここでは確かめていない。
///
/// [`reached_states`] の状態から 16,777 通りに落とし、15,601 状態をたどる。debug で、出発点を作る分を
/// 合わせて約 3 秒（[`DEPTH`] と同じ機械での見込み）。
#[test]
fn a_participant_that_dies_while_waiting_never_leaves_the_others_waiting() {
    let mut walk = Walk::default();
    let (mut halted, mut takers, mut awaiting) = (0, 0, 0);
    for (state, trail) in reached_states() {
        for id in IDS {
            let waits = running_waits(&state, id);
            if waits.is_empty() {
                continue;
            }
            let working = state.participants[id].status == ParticipantStatus::Working;
            halted += usize::from(!working);
            takers += usize::from(!working && stop_waiting_id(&state) == Some(id));
            walk.start_without(id, &waits, &state, &trail);
            // 再開してから見張りを立て直すまでの間に、番を待ったまま落ちる。
            let turns: Vec<_> = waits
                .into_iter()
                .filter(|k| *k != WaitKind::Watch)
                .collect();
            if working && !turns.is_empty() {
                let mut state = state.clone();
                let dead = state.participants.get_mut(id).expect("落ちる者");
                dead.awaiting_watch_since = Some(T0);
                awaiting += 1;
                walk.start_without(id, &turns, &state, &trail);
            }
        }
    }
    // 「作業中」でない者と、そのうちの停止待ちの申込者も、実際に落としている。
    assert!(
        halted > 1_000 && takers > 100 && awaiting > 1_000 && walk.forks > 1_000,
        "落とした数: {halted}（停止待ち {takers}・再開の直後 {awaiting}）、手を選べた状態の数: {}",
        walk.forks
    );
}
