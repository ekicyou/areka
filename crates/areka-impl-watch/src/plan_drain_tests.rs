//! `plan::turns` の待ちが終わることのテスト: 新しい申し込みを止め、残りの手をどの順で行っても全員の待ちが終わる。

use std::collections::HashSet;

use super::super::super::test_support::{give_back, merged, stopped};
use super::super::{holds_merge, waits_merge};
use super::{
    DEPTH, IDS, OLD_DEPTH, PERMS, bare, explore, fresh_start, holds_desk, in_requests, key_as,
    old_starts, step, stop_waiting_id,
};
use crate::plan::Command;
use crate::state::{ParticipantStatus, State};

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

/// 誰も待っていない: 机の申し込みもマージの待ちも無く、参加者は全員「作業中」。
fn nobody_waits(state: &State) -> bool {
    let mut statuses = state.participants.values().map(|p| p.status);
    state.requests.is_empty()
        && state.merge.values().all(|desk| desk.queue.is_empty())
        && statuses.all(|status| status == ParticipantStatus::Working)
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
}

impl Walk {
    fn start(&mut self, state: &State, trail: &str) {
        self.trail = format!("{trail} ここから残りの手:");
        self.visit(state);
    }

    fn visit(&mut self, state: &State) {
        // 参加者を入れ替えた姿は別の状態と数え、輪の手順を名前のまま読めるようにする。リポジトリの
        // 入れ替えは同じと数えるが、輪は見逃さず、無い輪も出さない（判断はリポジトリの名前に依らず、
        // 入れ替えた姿へ戻る手順は、もう一度くり返せば元の姿へ戻る）。
        let key = key_as(state, &PERMS[0]);
        if self.done.contains(&key) {
            return;
        }
        if let Some((_, since)) = self.path.iter().find(|(known, _)| *known == key) {
            let (before, round) = self.trail.split_at(*since);
            panic!("同じ状態に戻る輪が在る: {before} 【輪の始まり】{round} 【始まりへ戻る】");
        }
        let moves: Vec<_> = IDS.iter().flat_map(|id| moves_of(state, id)).collect();
        assert!(
            !moves.is_empty() || nobody_waits(state),
            "待っている者が残ったまま手が尽きた: {}: {state:?}",
            self.trail
        );
        self.forks += usize::from(moves.len() > 1);
        let here = self.trail.len();
        self.path.push((key.clone(), here));
        for cmd in &moves {
            let (after, _) = step(state, cmd, &self.trail);
            self.trail.push_str(&format!(" {cmd:?};"));
            self.visit(&bare(after));
            self.trail.truncate(here);
        }
        self.path.pop();
        self.done.insert(key);
    }
}

/// debug で、出発点 5,772 の状態（始まりから 1,736・古い形から 4,036。重なりを含む）から 6,097 状態を
/// たどって 0.1 秒、出発点を作る分を合わせて 1.4〜1.5 秒（[`DEPTH`] と同じ機械で測った値）。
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
