//! 容量を保つ受け口: std の `mpsc::channel` と同じ形で、伸びた箱を縮めずに使い回す。
//!
//! std の連結は送るたびに塊を確保しうるので、待機の毎フレームの通り道（seriko の inbox・
//! 描画の指令）にはこの受け口を使う。上限なし・送りは詰まらない・FIFO・切断の振る舞いと
//! 誤りの型は std と同じ。積まれた数の高水位までの容量は再確保しない。
//!
//! 列は 2 本ある。定常の列（[`RetainedSender::send`]）は伸びた容量を保ち、トークの列
//! （[`RetainedSender::send_burst`]）は受け口の持ち主が空になった後に返す
//! （[`RetainedReceiver::release_burst`]）。受ける順は列をまたいで送った順。

use std::collections::VecDeque;
use std::sync::mpsc::{RecvError, RecvTimeoutError, SendError, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

struct State<T> {
    steady: VecDeque<(u64, T)>,
    burst: VecDeque<(u64, T)>,
    next_seq: u64,
    burst_taken: u64,
    senders: usize,
    receiver_alive: bool,
}

impl<T> State<T> {
    fn push(&mut self, value: T, burst: bool) {
        let lane = if burst {
            &mut self.burst
        } else {
            &mut self.steady
        };
        lane.push_back((self.next_seq, value));
        self.next_seq += 1;
    }

    fn pop(&mut self) -> Option<T> {
        let from_burst = match (self.steady.front(), self.burst.front()) {
            (Some((steady, _)), Some((burst, _))) => burst < steady,
            (None, Some(_)) => true,
            (_, None) => false,
        };
        let lane = if from_burst {
            self.burst_taken += 1;
            &mut self.burst
        } else {
            &mut self.steady
        };
        lane.pop_front().map(|(_, value)| value)
    }
}

struct Shared<T> {
    state: Mutex<State<T>>,
    ready: Condvar,
}

impl<T> Shared<T> {
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 容量を保つ受け口と送り口の対を作る。
pub fn retained_channel<T>() -> (RetainedSender<T>, RetainedReceiver<T>) {
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            steady: VecDeque::new(),
            burst: VecDeque::new(),
            next_seq: 0,
            burst_taken: 0,
            senders: 1,
            receiver_alive: true,
        }),
        ready: Condvar::new(),
    });
    (
        RetainedSender {
            shared: Arc::clone(&shared),
        },
        RetainedReceiver { shared },
    )
}

/// 容量を保つ送り口（[`std::sync::mpsc::Sender`] と同じ振る舞い）。
pub struct RetainedSender<T> {
    shared: Arc<Shared<T>>,
}

impl<T> RetainedSender<T> {
    /// 値を積む。受け口が捨てられていれば値を [`SendError`] に包んで返す。
    pub fn send(&self, value: T) -> Result<(), SendError<T>> {
        self.push(value, false)
    }

    /// 値をトークの列へ積む（受ける順は [`Self::send`] の値と合わせて送った順）。
    ///
    /// トークの山のように、終われば容量を返したい送りに使う。
    pub fn send_burst(&self, value: T) -> Result<(), SendError<T>> {
        self.push(value, true)
    }

    fn push(&self, value: T, burst: bool) -> Result<(), SendError<T>> {
        let mut state = self.shared.lock();
        if !state.receiver_alive {
            return Err(SendError(value));
        }
        state.push(value, burst);
        drop(state);
        self.shared.ready.notify_one();
        Ok(())
    }
}

impl<T> Clone for RetainedSender<T> {
    fn clone(&self) -> Self {
        self.shared.lock().senders += 1;
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<T> Drop for RetainedSender<T> {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        state.senders -= 1;
        let last = state.senders == 0;
        drop(state);
        if last {
            self.shared.ready.notify_all();
        }
    }
}

/// 容量を保つ受け口（[`std::sync::mpsc::Receiver`] と同じ振る舞い・定常の列の伸びた容量は縮めない）。
pub struct RetainedReceiver<T> {
    shared: Arc<Shared<T>>,
}

impl<T> RetainedReceiver<T> {
    /// 値が来るまで待つ。送り口が全部捨てられ、積み残しも無ければ [`RecvError`]。
    pub fn recv(&self) -> Result<T, RecvError> {
        let mut state = self.shared.lock();
        loop {
            if let Some(value) = state.pop() {
                return Ok(value);
            }
            if state.senders == 0 {
                return Err(RecvError);
            }
            state = self
                .shared
                .ready
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// `timeout` まで待つ。
    pub fn recv_timeout(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
        let Some(deadline) = Instant::now().checked_add(timeout) else {
            return self
                .recv()
                .map_err(|RecvError| RecvTimeoutError::Disconnected);
        };
        let mut state = self.shared.lock();
        loop {
            if let Some(value) = state.pop() {
                return Ok(value);
            }
            if state.senders == 0 {
                return Err(RecvTimeoutError::Disconnected);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(RecvTimeoutError::Timeout);
            }
            state = self
                .shared
                .ready
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// 待たずに 1 つ受ける。
    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        let mut state = self.shared.lock();
        match state.pop() {
            Some(value) => Ok(value),
            None if state.senders == 0 => Err(TryRecvError::Disconnected),
            None => Err(TryRecvError::Empty),
        }
    }

    /// 定常の列の今の容量（積める数）。
    pub fn capacity(&self) -> usize {
        self.shared.lock().steady.capacity()
    }

    /// トークの列の今の容量（積める数）。
    pub fn burst_capacity(&self) -> usize {
        self.shared.lock().burst.capacity()
    }

    /// トークの列から受けた値の通算の数（減らない）。
    pub fn burst_taken(&self) -> u64 {
        self.shared.lock().burst_taken
    }

    /// トークの列が空なら、その容量を返す（積み残しがあれば何もしない）。
    pub fn release_burst(&self) {
        let mut state = self.shared.lock();
        if !state.burst.is_empty() {
            return;
        }
        let freed = std::mem::take(&mut state.burst);
        drop(state);
        drop(freed);
    }
}

impl<T> Drop for RetainedReceiver<T> {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        state.receiver_alive = false;
        // 積み残しの中の送り口は落ちる時に同じ錠を取るので、錠の外で捨てる。
        let stale = (
            std::mem::take(&mut state.steady),
            std::mem::take(&mut state.burst),
        );
        drop(state);
        drop(stale);
    }
}

#[cfg(test)]
#[path = "retained_tests.rs"]
mod tests;
