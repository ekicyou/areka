//! 運行表の待ちの列（再生を待つ台本と、その並び・取り出し・捨て）。

use super::translate::{self, ScriptSource};
use super::{Action, State};
use crate::host_post::PostTicket;
use crate::talk::{ScriptOrigin, StartKind, TalkSender};
use std::collections::VecDeque;

/// 待つ台本 1 つ（入れる側が、始めるのに要る物を全部そろえて渡す）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Waiting {
    pub script: String,
    /// `ActiveTalk::origin`（記録用の綴り）。
    pub label: &'static str,
    /// 再生の開始に付ける出どころ（応答のレベルで下げた後）。
    pub origin: ScriptOrigin,
    pub sender: TalkSender,
    pub strict: bool,
    /// 出どころ（翻訳の要求と、始めたトークの記録の表示の語の元）。
    pub source: ScriptSource,
    /// 取り出した時に翻訳へ通すか。
    pub translate: bool,
    /// post の `Command`（記録用・post でない台本は空）。
    pub command: &'static str,
    /// post に `Tag` が在ったか（記録用・答えを決めた NOTIFY の応答でも元の post のまま）。
    pub tagged: bool,
    pub ticket: Option<PostTicket>,
}

/// 待つ台本の列（入れた順・上限なし・誰が入れたかを見ない）。
#[derive(Debug, Default)]
pub(crate) struct WaitQueue {
    entries: VecDeque<Waiting>,
}

impl WaitQueue {
    /// 列の最後へ入れる。
    pub(crate) fn push(&mut self, waiting: Waiting) {
        let (command, tagged) = (waiting.command, waiting.tagged);
        self.entries.push_back(waiting);
        tracing::info!(target: "kanade", event = "wait_queue_pushed", command, tagged, len = self.entries.len(), "待つ台本を列に置いた");
    }

    /// 全部捨て、捨てた台本の控えを入れた順に返す。
    pub(crate) fn purge(&mut self, reason: &'static str) -> Vec<PostTicket> {
        if self.entries.is_empty() {
            return Vec::new();
        }
        let count = self.entries.len();
        let tickets = self.entries.drain(..).filter_map(|w| w.ticket).collect();
        tracing::info!(target: "kanade", event = "wait_queue_purged", reason, count, "待つ台本の列を捨てた");
        tickets
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn entries(&self) -> impl Iterator<Item = &Waiting> {
        self.entries.iter()
    }
}

/// 列の先頭を取り出して新しいトークとして始める。返すのは一括と、始めたトークの出どころ。
pub(super) fn start_next(state: &mut State) -> Option<(Vec<Action>, ScriptSource)> {
    let waiting = state.waits.entries.pop_front()?;
    let (talk_id, mut start) =
        super::start_talk(state, waiting.label, waiting.script.clone(), waiting.origin);
    if let Action::StartTalk(start) = &mut start {
        start.strict = waiting.strict;
        start.meta.sender = waiting.sender;
        start.meta.heard = super::talk_spoken::heard_of(&waiting.source);
        start.kind = StartKind::WhenIdle;
    }
    if let Some(ticket) = waiting.ticket {
        state.completes.playing = Some((talk_id, ticket));
    }
    tracing::info!(target: "kanade", event = "wait_queue_started", command = waiting.command, tagged = waiting.tagged, talk_id = talk_id.0, remaining = state.waits.entries.len(), "列の先頭を新しいトークとして始める");
    let actions = if waiting.translate && !waiting.script.is_empty() {
        translate::defer(
            state,
            talk_id,
            waiting.source.clone(),
            waiting.script,
            vec![start],
        )
    } else {
        if !waiting.translate {
            super::talk_spoken::mark_notranslate(&mut start);
        }
        vec![start]
    };
    Some((actions, waiting.source))
}

#[cfg(test)]
#[path = "wait_queue_tests.rs"]
mod tests;
