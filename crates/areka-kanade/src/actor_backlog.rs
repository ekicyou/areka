//! 殻が片付けのときに溜まった通知を捨てる（捨てる種類の判定と、捨てた数の記録）。

use crate::msg::KanadeMsg;
use crate::translate::TranslateSeams;

/// 捨てた通知の数。落ちるとき（＝殻がどの道で止まっても 1 回だけ）に記録する。
pub(crate) struct Backlog {
    ghost: String,
    discarded: u64,
}

impl Backlog {
    pub(crate) fn new(ghost: String) -> Self {
        Self {
            ghost,
            discarded: 0,
        }
    }

    /// 届いた伝言を処理せずに捨てるか。捨てるなら数える。
    pub(crate) fn discards(&mut self, seams: &TranslateSeams, msg: &KanadeMsg) -> bool {
        let discard = (seams.discard_backlog)() && is_discardable(msg);
        self.discarded += u64::from(discard);
        discard
    }
}

impl Drop for Backlog {
    fn drop(&mut self) {
        if self.discarded > 0 {
            tracing::debug!(
                target: "kanade",
                event = "backlog_discarded",
                ghost = %self.ghost,
                count = self.discarded,
                "片付けの間に溜まっていた通知を処理せずに捨てた"
            );
        }
    }
}

/// 失っても誰も待たず、終わりの手順も変わらない通知か。
///
/// wildcard を置かないので、伝言の種類が増えたときはここでの判断がコンパイル時に要求される。
fn is_discardable(msg: &KanadeMsg) -> bool {
    match msg {
        KanadeMsg::Tick { .. } | KanadeMsg::Mouse(_) | KanadeMsg::ChoiceTimeoutDue { .. } => true,
        KanadeMsg::Boot
        | KanadeMsg::TalkDone(_)
        | KanadeMsg::ParallelDone(_)
        | KanadeMsg::CloseRequest { .. }
        | KanadeMsg::ForceQuit { .. }
        | KanadeMsg::ShioriDown { .. }
        | KanadeMsg::Close
        | KanadeMsg::Choice(_)
        | KanadeMsg::Anchor(_)
        | KanadeMsg::ChoiceWaiting { .. }
        | KanadeMsg::UserBreak { .. }
        | KanadeMsg::ResourceQuery { .. }
        | KanadeMsg::ReferencedResourceQuery(_)
        | KanadeMsg::ChangeGhost(_)
        | KanadeMsg::RaiseEvent { .. }
        | KanadeMsg::AwaitTalkGap { .. }
        | KanadeMsg::ExecutionState(_)
        | KanadeMsg::StatusQuery { .. }
        | KanadeMsg::BalloonTimeout { .. }
        | KanadeMsg::SstpSend { .. }
        | KanadeMsg::SstpNotify { .. }
        | KanadeMsg::SstpQuery(_)
        | KanadeMsg::HostPost(_)
        | KanadeMsg::PropertyEvent { .. }
        | KanadeMsg::ScriptRaise(_)
        | KanadeMsg::OtherGhostEvent(_)
        | KanadeMsg::MoveFinished(_) => false,
    }
}

#[cfg(test)]
#[path = "actor_backlog_tests.rs"]
mod tests;
