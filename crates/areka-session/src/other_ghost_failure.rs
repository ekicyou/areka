//! 他のゴーストへ送れなかった理由と、失敗のイベントの Reference の組み立て。

use areka_actor::ReplyError;
use areka_kanade::OtherGhostOutcome;
use std::sync::Arc;

/// 送れなかった理由（見つからない・受け手が返した状態の番号）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureReason {
    NotFound,
    Status(u16),
}

impl FailureReason {
    /// 失敗のイベントの Reference に書く字面（`notfound`・状態の番号の 10 進）。
    pub(crate) fn wire(self) -> String {
        match self {
            Self::NotFound => "notfound".to_owned(),
            Self::Status(n) => n.to_string(),
        }
    }
}

/// 失敗した宛先 1 つ（理由と、Reference1 に書く名前）。
pub(crate) struct Failure {
    pub reason: FailureReason,
    pub name: String,
}

/// 受け手の結果から失敗かを決める唯一の所。
pub(crate) fn reason_of(outcome: Result<OtherGhostOutcome, ReplyError>) -> Option<FailureReason> {
    match outcome {
        Ok(OtherGhostOutcome::Delivered) => None,
        Ok(OtherGhostOutcome::Declined { status }) => Some(FailureReason::Status(status)),
        Ok(OtherGhostOutcome::NotAccepted | OtherGhostOutcome::Failed) | Err(_) => {
            Some(FailureReason::NotFound)
        }
    }
}

/// 失敗のイベントの Reference（0 理由・1 名前・2 イベント名・3 以降は送ろうとした Reference）。
pub(crate) fn failure_references(
    event: &str,
    references: &[Arc<str>],
    failures: &[Failure],
) -> Vec<String> {
    let reasons: Vec<String> = failures.iter().map(|f| f.reason.wire()).collect();
    let names: Vec<&str> = failures.iter().map(|f| f.name.as_str()).collect();
    let mut out = vec![reasons.join("\u{1}"), names.join("\u{1}"), event.to_owned()];
    out.extend(references.iter().map(|r| r.to_string()));
    out
}

#[cfg(test)]
#[path = "other_ghost_failure_tests.rs"]
mod tests;
