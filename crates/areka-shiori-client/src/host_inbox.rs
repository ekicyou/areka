//! SHIORI からの札の受信窓（`HostInbox`）。往復と切り離して専用のスレッドで受ける。

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use areka_shiori_host_ipc::frames::{self, FrameError};
use areka_shiori_host_ipc::{
    FramingError, IpcError, MsgTag, copydata_payload, encode_hwnd_le, hwnd_from_u32, read_copydata,
};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_COPYDATA, WM_NULL};
use wintf_winmsg_executor::util::{Window, WindowMessage, WindowType};
use wintf_winmsg_executor::{FilterResult, MessageLoop};

use crate::host_sink::{HostAnswer, HostRequestSink};
use crate::parent_window::WindowCreationError;

/// 落とすときに受信スレッドを待つ上限の製品の値。
pub const INBOX_STOP_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
enum InboxAction {
    Query {
        seq: u32,
        deadline: u64,
        text: String,
    },
    Expired {
        seq: u32,
        overdue_ms: u64,
    },
    Post(String),
    Log {
        level: i32,
        text: String,
    },
    Ignore(&'static str),
}

fn frame_reason(err: FrameError) -> &'static str {
    match err {
        FrameError::InvalidUtf8 => "invalid_utf8",
        FrameError::TooShort { .. } | FrameError::UnknownValue(_) => "broken_frame",
    }
}

/// 受けた WM_COPYDATA の生値と今の時刻（`GetTickCount64`）から、受信窓の取るべき動作を決める。
fn classify_inbox(dw_data: usize, declared_len: usize, data: &[u8], now_tick: u64) -> InboxAction {
    let decoded = match copydata_payload(dw_data, declared_len, data) {
        Err(FramingError::UnknownTag(_)) => return InboxAction::Ignore("unknown_tag"),
        Err(FramingError::LengthMismatch { .. }) => return InboxAction::Ignore("length_mismatch"),
        Ok((MsgTag::HostRequest, payload)) => frames::decode_host_query(payload).map(
            |(seq, deadline, text)| match frames::remaining(now_tick, deadline) {
                Some(_) => InboxAction::Query {
                    seq,
                    deadline,
                    text: text.to_owned(),
                },
                None => InboxAction::Expired {
                    seq,
                    overdue_ms: now_tick - deadline,
                },
            },
        ),
        Ok((MsgTag::HostPost, payload)) => core::str::from_utf8(payload)
            .map(|text| InboxAction::Post(text.to_owned()))
            .map_err(|_| FrameError::InvalidUtf8),
        Ok((MsgTag::HostLog, payload)) => {
            frames::decode_host_log(payload).map(|(level, text)| InboxAction::Log {
                level,
                text: text.to_owned(),
            })
        }
        Ok(_) => return InboxAction::Ignore("not_for_inbox"),
    };
    decoded.unwrap_or_else(|e| InboxAction::Ignore(frame_reason(e)))
}

struct Shared {
    helper: AtomicU32,
    stop: AtomicBool,
}

struct InboxState {
    shared: Arc<Shared>,
    sink: Arc<dyn HostRequestSink>,
}

fn now_tick() -> u64 {
    // SAFETY: 引数を取らず失敗しない。
    unsafe { GetTickCount64() }
}

fn handle_message(s: &InboxState, msg: &WindowMessage) -> Option<LRESULT> {
    if msg.msg != WM_COPYDATA {
        return None;
    }
    // SAFETY: WM_COPYDATA を配っている窓の手続きの中で、OS が渡した lparam を読む。
    let Some((dw_data, declared_len, payload)) = (unsafe { read_copydata(msg.lparam) }) else {
        tracing::warn!(
            target: "areka-shiori-host",
            event = "inbox_frame_ignored",
            reason = "null_lparam",
            "ignored a WM_COPYDATA without data"
        );
        return Some(LRESULT(0));
    };
    let sender = msg.wparam.0 as u32;
    if s.shared.stop.load(Ordering::SeqCst) {
        tracing::debug!(
            target: "areka-shiori-host",
            event = "inbox_frame_ignored",
            reason = "stopping",
            tag = dw_data,
            "dropped a frame after the inbox was told to stop"
        );
        return Some(LRESULT(0));
    }
    let helper = s.shared.helper.load(Ordering::SeqCst);
    if helper == 0 || sender != helper {
        tracing::warn!(
            target: "areka-shiori-host",
            event = "inbox_frame_ignored",
            reason = "not_from_helper",
            sender,
            helper,
            "ignored a frame from a sender other than the bound helper"
        );
        return Some(LRESULT(0));
    }
    match classify_inbox(dw_data, declared_len, &payload, now_tick()) {
        InboxAction::Query {
            seq,
            deadline,
            text,
        } => answer_query(s, msg, helper, seq, deadline, &text),
        InboxAction::Expired { seq, overdue_ms } => tracing::warn!(
            target: "areka-shiori-host",
            event = "host_query_expired",
            seq,
            overdue_ms,
            "dropped a host query that arrived after its deadline"
        ),
        InboxAction::Post(text) => {
            if catch_unwind(AssertUnwindSafe(|| s.sink.post(text))).is_err() {
                sink_panicked("post");
            }
        }
        InboxAction::Log { level, text } => {
            if catch_unwind(AssertUnwindSafe(|| s.sink.log(level, &text))).is_err() {
                sink_panicked("log");
            }
        }
        InboxAction::Ignore(reason) => tracing::warn!(
            target: "areka-shiori-host",
            event = "inbox_frame_ignored",
            reason,
            tag = dw_data,
            "ignored a broken or unexpected frame"
        ),
    }
    Some(LRESULT(0))
}

fn sink_panicked(call: &'static str) {
    tracing::error!(
        target: "areka-shiori-host",
        event = "host_sink_panicked",
        call,
        "the host request sink panicked"
    );
}

fn call_sink_request(sink: &dyn HostRequestSink, seq: u32, text: &str) -> HostAnswer {
    catch_unwind(AssertUnwindSafe(|| sink.request(text))).unwrap_or_else(|_| {
        tracing::error!(
            target: "areka-shiori-host",
            event = "host_query_failed",
            reason = "panic",
            seq,
            "the host request sink panicked; answering 500"
        );
        HostAnswer {
            status: 500,
            body: String::new(),
        }
    })
}

fn answer_query(
    s: &InboxState,
    msg: &WindowMessage,
    helper: u32,
    seq: u32,
    deadline: u64,
    text: &str,
) {
    let answer = call_sink_request(s.sink.as_ref(), seq, text);
    let now = now_tick();
    let Some(left) = frames::remaining(now, deadline) else {
        tracing::error!(
            target: "areka-shiori-host",
            event = "host_query_failed",
            reason = "overrun",
            seq,
            overdue_ms = now.saturating_sub(deadline),
            "the host request sink returned after the deadline; the answer is not sent"
        );
        return;
    };
    let reply = frames::encode_host_reply(seq, answer.status, &answer.body);
    let sent = frames::send_copydata_detached(
        hwnd_from_u32(helper),
        msg.hwnd,
        MsgTag::HostResponse,
        reply,
        left,
    );
    if let Err(e) = sent {
        let reason = match e {
            IpcError::Timeout => "send_timeout",
            _ => "send_failed",
        };
        tracing::error!(
            target: "areka-shiori-host",
            event = "host_query_failed",
            reason,
            seq,
            error = %e,
            "could not send the answer to the host query"
        );
    }
}

/// SHIORI からの札（問い合わせ・post・log）を受ける受信窓と、その窓を回す専用のスレッド。
pub struct HostInbox {
    shared: Arc<Shared>,
    hwnd: u32,
    stop_timeout: Duration,
    done: mpsc::Receiver<()>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl HostInbox {
    /// 受信スレッドを起こし、窓ができるまで待つ。
    ///
    /// # Errors
    /// 窓を作れなかったとき（スレッドは終わっている）。
    pub fn start(sink: Arc<dyn HostRequestSink>) -> Result<Self, WindowCreationError> {
        Self::start_with(sink, INBOX_STOP_TIMEOUT)
    }

    pub(crate) fn start_with(
        sink: Arc<dyn HostRequestSink>,
        stop_timeout: Duration,
    ) -> Result<Self, WindowCreationError> {
        let shared = Arc::new(Shared {
            helper: AtomicU32::new(0),
            stop: AtomicBool::new(false),
        });
        let (ready_tx, ready_rx) = mpsc::channel();
        let (done_tx, done) = mpsc::channel::<()>();
        let state = InboxState {
            shared: shared.clone(),
            sink,
        };
        let thread = std::thread::Builder::new()
            .name("shiori-host-inbox".into())
            .spawn(move || {
                let _done = done_tx;
                let stop = state.shared.clone();
                let window = Window::new(
                    WindowType::MessageOnly,
                    state,
                    |state: Pin<&InboxState>, msg: WindowMessage| {
                        handle_message(state.get_ref(), &msg)
                    },
                );
                let window = match window {
                    Ok(w) => w,
                    Err(e) => {
                        let _ = ready_tx.send(Err(WindowCreationError(format!("{e:?}"))));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(u32::from_le_bytes(encode_hwnd_le(window.hwnd()))));
                MessageLoop::run(|msg_loop, _| {
                    if stop.stop.load(Ordering::SeqCst) {
                        msg_loop.quit();
                    }
                    FilterResult::Forward
                });
                drop(window);
            })
            .map_err(|e| WindowCreationError(e.to_string()))?;
        let hwnd = match ready_rx.recv() {
            Ok(Ok(hwnd)) => hwnd,
            Ok(Err(e)) => {
                let _ = thread.join();
                return Err(e);
            }
            Err(_) => {
                let _ = thread.join();
                return Err(WindowCreationError(
                    "inbox thread ended before creating its window".into(),
                ));
            }
        };
        Ok(Self {
            shared,
            hwnd,
            stop_timeout,
            done,
            thread: Some(thread),
        })
    }

    /// LOAD の中身に載せる受信窓の HWND。
    #[must_use]
    pub fn hwnd_u32(&self) -> u32 {
        self.hwnd
    }

    /// 札を受けてよい送り手（HELLO で確かめた helper の窓）を伝える。LOAD の前に呼ぶ。
    pub fn bind_helper(&self, helper_hwnd: u32) {
        self.shared.helper.store(helper_hwnd, Ordering::SeqCst);
    }
}

impl Drop for HostInbox {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        // SAFETY: 自窓への WM_NULL は無害な起こし。窓が既に無ければ失敗するだけ。
        let _ = unsafe {
            PostMessageW(
                Some(hwnd_from_u32(self.hwnd)),
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
            )
        };
        match self.done.recv_timeout(self.stop_timeout) {
            Err(mpsc::RecvTimeoutError::Timeout) => tracing::error!(
                target: "areka-shiori-host",
                event = "host_inbox_stop_timeout",
                limit_ms = self.stop_timeout.as_millis() as u64,
                "the inbox thread did not stop in time; leaving it behind"
            ),
            _ => {
                if let Some(thread) = self.thread.take() {
                    let _ = thread.join();
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "host_inbox_tests.rs"]
mod tests;
