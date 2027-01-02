//! 受け口のスレッドと UI のスレッドが共有する、届いた頼みの箱。

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use wintf::ecs::world::TickWaker;

use super::wire::{BootAsk, RequestId};

/// 番号を覚えておく頼みの数。
const REMEMBERED: usize = 64;

/// 箱が頼みを受けるか。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Phase {
    #[default]
    Open,
    /// 終わる途中。`Open` へ戻ることがある。
    Closing,
    /// 閉じ切った。二度と開かない。
    Shut,
}

/// 頼みを箱へ入れた結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    Queued,
    /// 同じ番号の頼みを前に受けている。
    AlreadyQueued,
    Closing,
}

/// 列に入れた頼みの、待った後の行き先。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pickup {
    Picked,
    Closing,
    /// UI が取り出さないので、列から外した。
    NotPicked,
}

#[derive(Default)]
struct State {
    phase: Phase,
    /// UI が 1 度でも取り出しに来たか。
    ui_started: bool,
    queue: VecDeque<BootAsk>,
    /// 受けた頼みの番号（新しい物が後ろ）。
    seen: VecDeque<RequestId>,
}

impl State {
    fn is_queued(&self, id: RequestId) -> bool {
        self.queue.iter().any(|ask| ask.id == id)
    }

    fn forget(&mut self, id: RequestId) {
        self.seen.retain(|seen| *seen != id);
    }

    /// 残っている頼みを、番号の覚えごと外す。
    fn drop_queue(&mut self) -> Vec<BootAsk> {
        let dropped = Vec::from(std::mem::take(&mut self.queue));
        for ask in &dropped {
            self.forget(ask.id);
        }
        dropped
    }
}

/// 届いた頼みの箱。受け口のスレッドと UI のスレッドが `Arc` で共有する。
#[derive(Default)]
pub struct Inbox {
    state: Mutex<State>,
    /// 頼みが列から出たことの合図。
    left: Condvar,
}

impl Inbox {
    fn lock(&self) -> MutexGuard<'_, State> {
        // 錠を持ったまま倒れたスレッドが居ても、欄は代入だけなので読み続けてよい。
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 頼みを列へ足す。前に受けた番号なら足さず、閉じていれば断る。
    pub(crate) fn offer(&self, ask: BootAsk) -> Offer {
        let id = ask.id;
        let mut state = self.lock();
        // 覚えから押し出された番号も、列に残っていれば受けた物と数える。
        let known = state.seen.contains(&id) || state.is_queued(id);
        if !known {
            if state.phase != Phase::Open {
                return Offer::Closing;
            }
            state.queue.push_back(ask);
        }
        // 届き直した番号も新しい方へ移す。この後の `wait_picked` が見る前に押し出されないため。
        state.forget(id);
        state.seen.push_back(id);
        if state.seen.len() > REMEMBERED {
            state.seen.pop_front();
        }
        drop(state);
        if known {
            return Offer::AlreadyQueued;
        }
        TickWaker::new().wake();
        Offer::Queued
    }

    /// 頼みが列から出るのを `limit` まで待つ。UI が 1 度も取り出しに来ていなければ待たない。
    pub(crate) fn wait_picked(&self, id: RequestId, limit: Duration) -> Pickup {
        let deadline = Instant::now() + limit;
        let mut state = self.lock();
        while state.is_queued(id) {
            if !state.ui_started {
                return Pickup::Picked;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                state.queue.retain(|ask| ask.id != id);
                state.forget(id);
                return Pickup::NotPicked;
            }
            state = self
                .left
                .wait_timeout(state, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        if state.seen.contains(&id) {
            Pickup::Picked
        } else {
            Pickup::Closing
        }
    }

    /// 終わる途中か、閉じ切ったか。
    pub fn is_closing(&self) -> bool {
        self.lock().phase != Phase::Open
    }

    /// 終わる途中にするか、受ける方へ戻す。閉じるときは、残っていた頼みを外して返す（呼び手が記録する）。
    #[must_use]
    pub fn set_closing(&self, closing: bool) -> Vec<BootAsk> {
        self.change_phase(if closing { Phase::Closing } else { Phase::Open })
    }

    /// 閉じ切る。残っていた頼みを外して返す（呼び手が記録する）。
    #[must_use]
    pub fn shut(&self) -> Vec<BootAsk> {
        self.change_phase(Phase::Shut)
    }

    fn change_phase(&self, phase: Phase) -> Vec<BootAsk> {
        let mut state = self.lock();
        if state.phase == Phase::Shut {
            return Vec::new();
        }
        state.phase = phase;
        if phase == Phase::Open {
            return Vec::new();
        }
        let dropped = state.drop_queue();
        self.left.notify_all();
        dropped
    }

    /// 届いた頼みを、扱うために全部取り出す（届いた順）。
    pub fn take_all(&self) -> Vec<BootAsk> {
        let mut state = self.lock();
        state.ui_started = true;
        let taken = Vec::from(std::mem::take(&mut state.queue));
        self.left.notify_all();
        taken
    }

    /// 取り出した後、扱わずに捨てた頼みの番号を忘れる。
    pub fn forget(&self, id: RequestId) {
        self.lock().forget(id);
    }
}

#[cfg(test)]
#[path = "inbox_tests.rs"]
mod tests;
