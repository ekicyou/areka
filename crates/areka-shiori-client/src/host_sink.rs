//! 本体の受け側の口（`HostRequestSink`）と、受け側が着くまでの既定（`RejectingHostSink`）。

use shiori4_host::protocol::{self, REASON_FORBIDDEN};
use shiori4_host::{SHIORI_LOG_DEBUG, SHIORI_LOG_ERROR, SHIORI_LOG_WARN, ShioriResponse};

/// 同期の問い合わせの答え（状態は SHIORI/3.0 の状態コード・本文はヘッダ部分の UTF-8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAnswer {
    pub status: i32,
    pub body: String,
}

impl From<ShioriResponse> for HostAnswer {
    fn from(response: ShioriResponse) -> Self {
        Self {
            status: response.status,
            body: response.body.to_str_lossy().into_owned(),
        }
    }
}

/// SHIORI の log の段階を本体の記録（tracing）へ写して 1 行出す。
pub fn log_to_tracing(level: i32, message: &str) {
    match level {
        SHIORI_LOG_ERROR => tracing::error!(target: "shiori4-host", "{message}"),
        SHIORI_LOG_WARN => tracing::warn!(target: "shiori4-host", "{message}"),
        SHIORI_LOG_DEBUG => tracing::debug!(target: "shiori4-host", "{message}"),
        _ => tracing::info!(target: "shiori4-host", "{message}"),
    }
}

/// 本体の受け側の口（SHIORI からの問い合わせ・post・log の行き先）。
///
/// 全メソッドは受信スレッド 1 本から呼ばれ、2 つが同時に動くことは無い。ただし
/// `request` の答えを送っている間に post・log（と、上限で戻った前の問い合わせの次）が
/// 入れ子で呼ばれうるので、メソッドの中で取った錠や借りは戻った後まで持たないこと。
/// どのメソッドも shiori アクターとそれを同期で待つ者を同期で待ってはならない。
/// `request` は問い合わせの上限より十分短く戻り、`post`・`log` はすぐ戻ること。
pub trait HostRequestSink: Send + Sync + 'static {
    /// 同期の問い合わせ（`request` は原文のヘッダ部分）。
    fn request(&self, request: &str) -> HostAnswer;
    /// 受け付け済みの post（`message` は原文）。
    fn post(&self, message: String);
    /// SHIORI の log（`level` は shiori4 の段階の値）。
    fn log(&self, level: i32, message: &str);
}

/// 受け側が着くまでの既定（問い合わせは拒み、post と log は記録に残す）。
#[derive(Debug, Clone, Copy, Default)]
pub struct RejectingHostSink;

impl HostRequestSink for RejectingHostSink {
    fn request(&self, request: &str) -> HostAnswer {
        let response = protocol::rejection_response(Some(REASON_FORBIDDEN));
        tracing::debug!(
            target: "areka-shiori-host",
            event = "host_request_rejected",
            request,
            "no receiver for the host request"
        );
        response.into()
    }

    fn post(&self, message: String) {
        tracing::warn!(
            target: "shiori4-host",
            event = "host_post_unhandled",
            post = message.as_str(),
            "no receiver for the host post"
        );
    }

    fn log(&self, level: i32, message: &str) {
        log_to_tracing(level, message);
    }
}

#[cfg(test)]
#[path = "host_sink_tests.rs"]
mod tests;
