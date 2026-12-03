//! post と log を親の受信窓へ送る列と送りのスレッド S（SHIORI のスレッドを待たせない）。

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use areka_shiori_host_ipc::{IpcError, MsgTag, frames, hwnd_from_u32};

use crate::log::helper_log;

const DROP_WAIT: Duration = Duration::from_secs(1);

/// 送りの列に積む 1 通。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outbound {
    Post(String),
    Log(i32, String),
}

/// 流し切りが上限に間に合わず、送らずに捨てた数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dropped {
    pub count: usize,
}

#[derive(Default)]
struct State {
    queue: VecDeque<Outbound>,
    pushed: u64,
    finished: u64,
    posts_closed: bool,
    closed: bool,
    exited: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 列を閉じ、まだ取られていないものを捨てて、その数を返す。
    fn close(&self) -> usize {
        let mut st = self.lock();
        st.closed = true;
        let count = st.queue.len();
        st.queue.clear();
        self.changed.notify_all();
        count
    }
}

/// 送りの列と送りのスレッド S の持ち主。
pub struct Uplink {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

/// 送りの列へ積む口。積むだけで待たない。
#[derive(Clone)]
pub struct UplinkSender {
    shared: Arc<Shared>,
}

impl Uplink {
    /// S を起こす。`send_timeout` は 1 通の送りの上限（問い合わせの上限＋5s）。
    pub fn start(self_hwnd: u32, inbox_hwnd: u32, send_timeout: Duration) -> Self {
        let shared = Arc::new(Shared::default());
        let for_s = Arc::clone(&shared);
        let thread = std::thread::spawn(move || {
            run_sender(&for_s, self_hwnd, inbox_hwnd, send_timeout);
            for_s.lock().exited = true;
            for_s.changed.notify_all();
        });
        Self {
            shared,
            thread: Some(thread),
        }
    }

    pub fn sender(&self) -> UplinkSender {
        UplinkSender {
            shared: Arc::clone(&self.shared),
        }
    }

    /// これより後、まだ送っていない post を捨てる（log は送る）。
    pub fn close_posts(&self) {
        self.shared.lock().posts_closed = true;
    }

    /// 今の時点で列に在るものを送り切るまで待つ（上限つき）。
    /// 間に合わなければ列を閉じ（以後は積んでも送らない）、送らずに捨てた数を返す。
    pub fn flush(&self, timeout: Duration) -> Result<(), Dropped> {
        let st = self.shared.lock();
        let target = st.pushed;
        let (st, _) = self
            .shared
            .changed
            .wait_timeout_while(st, timeout, |st| st.finished < target && !st.closed)
            .unwrap_or_else(|e| e.into_inner());
        if st.finished >= target {
            return Ok(());
        }
        drop(st);
        Err(Dropped {
            count: self.shared.close(),
        })
    }
}

impl Drop for Uplink {
    fn drop(&mut self) {
        let discarded = self.shared.close();
        if discarded > 0 {
            helper_log(&format!(
                "[helper] 送りの列を閉じ、送っていない {discarded} 通を捨てた"
            ));
        }
        let st = self.shared.lock();
        let (st, _) = self
            .shared
            .changed
            .wait_timeout_while(st, DROP_WAIT, |st| !st.exited)
            .unwrap_or_else(|e| e.into_inner());
        let exited = st.exited;
        drop(st);
        let Some(thread) = self.thread.take() else {
            return;
        };
        if exited {
            if thread.join().is_err() {
                helper_log("[helper] 送りのスレッドが panic した");
            }
        } else {
            helper_log("[helper] 送りのスレッドが 1s で終わらない（送りの待ちの中）。置いていく");
        }
    }
}

impl UplinkSender {
    pub fn send(&self, item: Outbound) {
        let mut st = self.shared.lock();
        if st.closed {
            drop(st);
            helper_log(&format!(
                "[helper] 送りの列が閉じた後の{}を捨てた",
                kind(&item)
            ));
            return;
        }
        st.queue.push_back(item);
        st.pushed += 1;
        self.shared.changed.notify_all();
    }
}

fn kind(item: &Outbound) -> &'static str {
    match item {
        Outbound::Post(_) => "post",
        Outbound::Log(..) => "log",
    }
}

fn run_sender(shared: &Shared, self_hwnd: u32, inbox_hwnd: u32, send_timeout: Duration) {
    let target = hwnd_from_u32(inbox_hwnd);
    let me = hwnd_from_u32(self_hwnd);
    loop {
        let (item, posts_closed) = {
            let st = shared.lock();
            let mut st = shared
                .changed
                .wait_while(st, |st| st.queue.is_empty() && !st.closed)
                .unwrap_or_else(|e| e.into_inner());
            let Some(item) = st.queue.pop_front() else {
                return;
            };
            (item, st.posts_closed)
        };
        let frame = match item {
            Outbound::Post(_) if posts_closed => None,
            Outbound::Post(text) => Some((MsgTag::HostPost, text.into_bytes())),
            Outbound::Log(level, text) => {
                Some((MsgTag::HostLog, frames::encode_host_log(level, &text)))
            }
        };
        if let Some((tag, payload)) = frame {
            match frames::send_copydata_detached(target, me, tag, payload, send_timeout) {
                Ok(()) => {}
                Err(IpcError::Timeout) => helper_log(&format!(
                    "[helper] {tag:?} の送りが上限 {send_timeout:?} で戻った: 届いたか分からない（後で配られることがある）"
                )),
                Err(e) => helper_log(&format!("[helper] {tag:?} を送れなかった: {e}")),
            }
        }
        let mut st = shared.lock();
        st.finished += 1;
        shared.changed.notify_all();
    }
}

#[cfg(test)]
#[path = "uplink_tests.rs"]
mod tests;
