//! SHIORI からの問い合わせ・post・log を親の受信窓へ運ぶ Host の実装。

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use areka_shiori_host_ipc::{IpcError, MsgTag, frames, hwnd_from_u32};
use shiori4_host::{Host, Post, ShioriResponse};
use windows::Win32::System::SystemInformation::GetTickCount64;

use crate::log::helper_log;
use crate::uplink::{Outbound, UplinkSender};
use crate::window::wake_self;

#[derive(Default)]
struct SlotState {
    waiting: Option<u32>,
    answer: Option<(u32, i32, String)>,
}

/// 待っている問い合わせの番号と、届いた答えの受け皿（窓の手続きと `RelayHost` が共に持つ）。
#[derive(Default)]
pub struct QuerySlot {
    state: Mutex<SlotState>,
}

impl QuerySlot {
    fn lock(&self) -> MutexGuard<'_, SlotState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wait_for(&self, seq: u32) {
        *self.lock() = SlotState {
            waiting: Some(seq),
            answer: None,
        };
    }

    /// 待っている番号の答えなら受け皿へ入れて真。番号が違う・もう答えがあるなら偽（呼び手が記録して捨てる）。
    pub fn deliver(&self, seq: u32, status: i32, body: &str) -> bool {
        let mut st = self.lock();
        if st.waiting != Some(seq) {
            return false;
        }
        st.waiting = None;
        st.answer = Some((seq, status, body.to_string()));
        true
    }

    fn take(&self, seq: u32) -> Option<(i32, String)> {
        let mut st = self.lock();
        st.waiting = None;
        st.answer
            .take()
            .filter(|(got, ..)| *got == seq)
            .map(|(_, status, body)| (status, body))
    }
}

/// SHIORI からの札を受けて親へ運ぶだけの `shiori4_host::Host`。
pub struct RelayHost {
    self_hwnd: u32,
    inbox: Option<u32>,
    query: Arc<QuerySlot>,
    uplink: Option<UplinkSender>,
    query_timeout: Duration,
    seq: AtomicU32,
}

impl RelayHost {
    pub fn new(
        self_hwnd: u32,
        inbox: Option<u32>,
        query: Arc<QuerySlot>,
        uplink: Option<UplinkSender>,
        query_timeout: Duration,
    ) -> Self {
        Self {
            self_hwnd,
            inbox,
            query,
            uplink,
            query_timeout,
            seq: AtomicU32::new(0),
        }
    }

    fn enqueue(&self, item: Outbound) {
        match &self.uplink {
            Some(sender) => sender.send(item),
            None => helper_log(&match item {
                Outbound::Post(text) => {
                    format!("[helper] 受信窓が無いので post を送らずここに残す: {text}")
                }
                Outbound::Log(level, text) => {
                    format!(
                        "[helper] 受信窓が無いので log を送らずここに残す: level={level} {text}"
                    )
                }
            }),
        }
    }
}

impl Host for RelayHost {
    fn name(&self) -> &str {
        "areka"
    }

    fn request(&self, req: &str) -> ShioriResponse {
        let Some(inbox) = self.inbox else {
            helper_log("[helper] 受信窓が無いので問い合わせに 500 を返す");
            return ShioriResponse::error();
        };
        let seq = self.seq.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        self.query.wait_for(seq);
        // SAFETY: Win32 境界。時刻を読むだけ。
        let deadline = frames::query_deadline(unsafe { GetTickCount64() }, self.query_timeout);
        let sent = frames::send_copydata_detached(
            hwnd_from_u32(inbox),
            hwnd_from_u32(self.self_hwnd),
            MsgTag::HostRequest,
            frames::encode_host_query(seq, deadline, req),
            self.query_timeout,
        );
        if let Some((status, body)) = self.query.take(seq) {
            return ShioriResponse::with_status(status, body);
        }
        helper_log(&match sent {
            Ok(()) => format!("[helper] 問い合わせ {seq} に答えが無い: 500 を返す"),
            Err(IpcError::Timeout) => format!(
                "[helper] 問い合わせ {seq} の送りが上限 {:?} で戻った: 500 を返す",
                self.query_timeout
            ),
            Err(e) => format!("[helper] 問い合わせ {seq} を送れなかった: {e}: 500 を返す"),
        });
        ShioriResponse::error()
    }

    fn on_post(&self, post: Post) {
        let (text, _completer) = post.into_parts();
        self.enqueue(Outbound::Post(text));
    }

    fn log(&self, level: i32, msg: &str) {
        self.enqueue(Outbound::Log(level, msg.to_string()));
    }

    fn wake(&self) {
        wake_self(hwnd_from_u32(self.self_hwnd));
    }
}

#[cfg(test)]
#[path = "relay_host_tests.rs"]
mod tests;
