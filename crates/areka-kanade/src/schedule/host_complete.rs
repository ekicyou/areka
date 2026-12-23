//! 運行表の完了の帳簿（`Tag` 付きの post の結果と、`OnHostComplete` の要求の組み立て）。

use super::events::SourceEvent;
use super::translate::ScriptSource;
use super::wait_queue::Waiting;
use super::{Action, State};
use crate::host_post::{
    HEADER_STATUS, HEADER_TAG, OUTCOME_COMPLETED, OUTCOME_INTERRUPTED, PostTicket,
};
use crate::msg::{EventId, KanadeConfig, ShioriCall, ShioriFault, ShioriOutcome};
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use crate::talk::{
    ParallelDone, ParallelEndReason, ScriptOrigin, TalkId, TalkSender, is_parallel_script,
};
use std::collections::{BTreeMap, VecDeque};

/// `Tag` 付きの post の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PostResult {
    Completed,
    Interrupted,
    Answered,
    Dropped,
    Invalid,
    Failed,
}

impl PostResult {
    fn status_code(self) -> &'static str {
        match self {
            PostResult::Completed | PostResult::Interrupted | PostResult::Answered => "200",
            PostResult::Dropped => "204",
            PostResult::Invalid => "400",
            PostResult::Failed => "500",
        }
    }

    fn outcome_word(self) -> Option<&'static str> {
        match self {
            PostResult::Completed => Some(OUTCOME_COMPLETED),
            PostResult::Interrupted => Some(OUTCOME_INTERRUPTED),
            _ => None,
        }
    }
}

/// 結果が決まった post 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Completion {
    pub ticket: PostTicket,
    pub result: PostResult,
}

/// 完了の帳簿（ゴーストの実行系ごとに新品・保存しない）。
#[derive(Debug, Default)]
pub(crate) struct CompleteState {
    /// 結果が決まって、まだ送っていない完了（決まった順）。
    pub pending: VecDeque<Completion>,
    /// 再生中のトークが `Tag` 付きの SEND のものなら、その番号と控え。
    pub playing: Option<(TalkId, PostTicket)>,
    /// `Tag` 付きの SEND のパラレルの 1 本の控え（流れの終わりか、生きている相を出る時に取り出す）。
    pub parallel: BTreeMap<TalkId, PostTicket>,
    /// 送った `OnHostComplete` の応答待ち（送る直前に置き、応答で必ず取り出す）。
    pub awaiting: Option<SourceEvent>,
    /// 翻訳に通さないと決めたトーク（翻訳の出口の規則が 1 回だけ読む）。
    pub no_translate: Option<TalkId>,
}

impl CompleteState {
    /// 結果が決まった post を記録し、完了の控えの最後へ入れる。
    pub(super) fn decide(&mut self, ticket: PostTicket, result: PostResult) {
        tracing::info!(target: "kanade", event = "host_complete_decided", command = %ticket.command, tagged = true, status = result.status_code(), outcome = result.outcome_word().unwrap_or(""), "post の結果が決まった");
        self.pending.push_back(Completion { ticket, result });
    }
}

/// 完了 1 つの `OnHostComplete`（GET）。状態の `Status` 行は出さない。
pub(super) fn complete_call(completion: &Completion) -> ShioriCall {
    let mut references = vec![completion.ticket.command.clone()];
    references.extend(completion.result.outcome_word().map(str::to_string));
    ShioriCall::Get {
        id: EventId::HostComplete(vec![
            (HEADER_TAG.to_string(), completion.ticket.tag.clone()),
            (
                HEADER_STATUS.to_string(),
                completion.result.status_code().to_string(),
            ),
        ]),
        references,
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
    }
}

/// パラレルの 1 本の終わりの腕。札が在れば取り出して結果を決め、無ければ記録だけを残す（相と主のトークの
/// 控えは変えない）。
pub(super) fn on_parallel_done(mut state: State, done: ParallelDone) -> (State, Vec<Action>) {
    if let Some(ticket) = state.completes.parallel.remove(&done.talk_id) {
        let result = match done.reason {
            ParallelEndReason::Ended => PostResult::Completed,
            ParallelEndReason::Stopped => PostResult::Interrupted,
        };
        state.completes.decide(ticket, result);
        return (state, Vec::new());
    }
    tracing::trace!(target: "kanade", event = "parallel_done_without_ticket", talk_id = done.talk_id.0, reason = ?done.reason, "札の無いパラレルの 1 本が終わった");
    (state, Vec::new())
}

/// `OnHostComplete` の応答の腕。応答待ちの控えを必ず取り出す。台本は今のトークを切らずに列の最後へ
/// （パラレルの 1 本なら列へ入れずに始める）。
pub(super) fn on_complete_reply(
    mut state: State,
    outcome: ShioriOutcome,
    origin: &'static str,
    config: &KanadeConfig,
) -> (State, Vec<Action>) {
    let Some(source) = state.completes.awaiting.take() else {
        return super::on_shiori_reply(state, outcome, origin, config);
    };
    match outcome {
        ShioriOutcome::Value(script, _)
            if super::is_live_phase(&state.phase) && is_parallel_script(&script) =>
        {
            let (_, start) = super::parallel::start(&mut state, script, ScriptOrigin::GHOST);
            (state, vec![start])
        }
        ShioriOutcome::Value(script, level) if super::has_script(&script) => {
            if super::is_live_phase(&state.phase) {
                state.waits.push(Waiting {
                    script,
                    label: "HostComplete",
                    origin: super::talk_origin::lowered_for_queue(ScriptOrigin::GHOST, level),
                    sender: TalkSender::Runner,
                    strict: false,
                    source: ScriptSource::Event(source),
                    translate: true,
                    command: "",
                    tagged: false,
                    ticket: None,
                });
            } else {
                tracing::info!(target: "kanade", event = "host_complete_reply_dropped", phase = super::phase_label(&state.phase), "終了・切り替えの途中の OnHostComplete の台本を再生せずに捨てた");
            }
            (state, Vec::new())
        }
        ShioriOutcome::Value(..) | ShioriOutcome::NoContent => (state, Vec::new()),
        // 送り出しの台詞を待つ相は応答を待たない相なので、横断の腕に任せると故障へ進まない。
        ShioriOutcome::Failed(failure) => {
            tracing::warn!(target: "kanade", event = "host_complete_failed", count = 1, "OnHostComplete の往復が失敗した——送れなかった完了の件数");
            tracing::error!(target: "kanade", event = "shiori_failed", error = %failure, "SHIORI 呼出失敗——終了系列（Fault）へ");
            super::to_unloading_fault(state, ShioriFault::from_failure(&failure), config)
        }
        outcome => super::on_shiori_reply(state, outcome, origin, config),
    }
}

#[cfg(test)]
#[path = "host_complete_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "host_complete_reply_tests.rs"]
mod reply_tests;

#[cfg(test)]
#[path = "host_complete_parallel_tests.rs"]
mod parallel_tests;
