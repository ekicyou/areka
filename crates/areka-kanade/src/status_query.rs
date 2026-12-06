//! 状態の問い合わせの返事（`get_status` の旗と、台本が忙しいかの判定）。

use areka_actor::ReplySender;

use crate::schedule::State;
use crate::status::{ExecutionSnapshot, ExecutionStatus};

/// `get_status`（と SSTP の GetStatus）だけが出す旗の綴り。SHIORI の `Status` には出さない。
pub const SCRIPT_BUSY: &str = "scriptbusy";

/// 状態の問い合わせの返事（同じ時点の値の組）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusQueryReply {
    /// SHIORI へ送る `Status` と同じ集合。
    pub status: ExecutionStatus,
    /// 再生待ちまたは再生中の台本があるか。
    pub script_busy: bool,
}

impl StatusQueryReply {
    /// 語をカンマでつないだ本文。`scriptbusy` は末尾。何も無ければ空の文字列。
    pub fn render(&self) -> String {
        let words = self.status.render();
        match (words, self.script_busy) {
            (Some(words), true) => format!("{words},{SCRIPT_BUSY}"),
            (Some(words), false) => words,
            (None, true) => SCRIPT_BUSY.to_string(),
            (None, false) => String::new(),
        }
    }
}

/// 台本が忙しいかの判定（純粋）。選択肢の待ちに入った台本は再生の終わった後として扱う。
pub(crate) fn script_busy(snapshot: &ExecutionSnapshot, queued: bool) -> bool {
    (snapshot.talk_active && !snapshot.choice_active) || queued
}

/// `KanadeMsg::StatusQuery` に答える（読むだけ）。
///
/// SHIORI への要求に載せる `Status` と同じ素（`State::snapshot`）・同じ導き方で作り、返信端へ 1 回送る。
/// 受け手がもう居ない（上限で待つのをやめた）のは異常ではないので `debug!` だけ。
pub(crate) fn answer(state: &State, reply: ReplySender<StatusQueryReply>) {
    if reply.send(reply_of(state)).is_err() {
        tracing::debug!(
            target: "kanade",
            event = "status_query_reply_dropped",
            "状態の問い合わせの受け手は既に待ちを諦めている——答えを捨てる"
        );
    }
}

fn reply_of(state: &State) -> StatusQueryReply {
    let snapshot = state.snapshot();
    let queued = !state.waits.is_empty() || state.translate.is_some();
    StatusQueryReply {
        script_busy: script_busy(&snapshot, queued),
        status: ExecutionStatus::derive(&snapshot),
    }
}

#[cfg(test)]
#[path = "status_query_tests.rs"]
mod status_query_tests;
