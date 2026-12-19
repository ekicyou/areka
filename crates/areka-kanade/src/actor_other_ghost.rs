//! 殻の他のゴーストから届いたイベントの口（入力への写し・最初の往復から結果を決めて 1 回返す）。

use areka_actor::ReplySender;

use crate::actor_sstp::{FirstReply, Folded};
use crate::change::ShioriMethod;
use crate::other_ghost::{OtherGhostEvent, OtherGhostId, OtherGhostOutcome};
use crate::schedule::Input;

/// 結果の返信端と、結果を決めるための GET／NOTIFY の控え。
pub(crate) struct OtherGhostReply {
    reply: ReplySender<OtherGhostOutcome>,
    method: ShioriMethod,
}

/// メッセージを運行表の入力へ写し、返信端があれば控えを返す（Reference はここで `String` へ写す）。
pub(crate) fn input_of(event: OtherGhostEvent) -> (Input, Option<OtherGhostReply>) {
    let OtherGhostEvent {
        id,
        references,
        method,
        from,
        level,
        reply,
    } = event;
    let pending = reply.map(|reply| OtherGhostReply { reply, method });
    let input = Input::OtherGhostEvent {
        id: OtherGhostId {
            name: id,
            from,
            level,
        },
        references: references.iter().map(|r| r.to_string()).collect(),
        method,
    };
    (input, pending)
}

/// 最初の往復の結果から受け手での結果を決める。往復が無いのは運行表が受けなかったとき。
pub(crate) fn outcome_of(method: ShioriMethod, first: Option<&FirstReply>) -> OtherGhostOutcome {
    match first {
        None => OtherGhostOutcome::NotAccepted,
        Some(FirstReply::Script(_)) => OtherGhostOutcome::Delivered,
        Some(FirstReply::Failed) => OtherGhostOutcome::Failed,
        Some(FirstReply::NoReply { folded: None }) => match method {
            ShioriMethod::Get => OtherGhostOutcome::Declined { status: 204 },
            ShioriMethod::Notify => OtherGhostOutcome::Delivered,
        },
        Some(FirstReply::NoReply {
            folded: Some(Folded {
                status: Some(status),
            }),
        }) => OtherGhostOutcome::Declined { status: *status },
        Some(FirstReply::NoReply {
            folded: Some(Folded { status: None }),
        }) => {
            tracing::warn!(target: "kanade", event = "other_ghost_reply_unreadable", method = ?method, "他のゴーストから届いたイベントへのエラー応答に状態の番号が無い——断られた（204）と答える");
            OtherGhostOutcome::Declined { status: 204 }
        }
    }
}

/// 結果を返信端へ 1 回送る。受け手が居なくても運行は続ける（`debug!` を 1 件）。
pub(crate) fn answer(pending: OtherGhostReply, first: Option<&FirstReply>) {
    let outcome = outcome_of(pending.method, first);
    if pending.reply.send(outcome).is_err() {
        tracing::debug!(target: "kanade", event = "other_ghost_reply_dropped", outcome = ?outcome, "他のゴーストへの結果の受け手が居ない——結果は捨てて運行を続ける");
    }
}
