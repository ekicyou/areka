//! 運行表の完了の帳簿（`Tag` 付きの post の結果と、`OnHostComplete` の要求の組み立て）。

use super::events::SourceEvent;
use crate::host_post::{
    HEADER_STATUS, HEADER_TAG, OUTCOME_COMPLETED, OUTCOME_INTERRUPTED, PostTicket,
};
use crate::msg::{EventId, ShioriCall};
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use crate::talk::TalkId;
use std::collections::VecDeque;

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
    /// 送った `OnHostComplete` の応答待ち（送る直前に置き、応答で必ず取り出す）。
    pub awaiting: Option<SourceEvent>,
    /// 翻訳に通さないと決めたトーク。
    pub no_translate: Option<TalkId>,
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

#[cfg(test)]
#[path = "host_complete_tests.rs"]
mod tests;
