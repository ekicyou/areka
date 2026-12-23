//! 移動の終わりの知らせ（`OnMoveComplete`・`On` で始まる ID）を送るかの判断と、その中身。
//!
//! 判断は「相と終了・切替の保留 → 主のトークの同期の移動なら今のトークの番号 → 名前と Reference の検査」の順に止める。
//! 区切りを解くのは殻（`actor.rs`）で、ここは送るかと何を送るかだけを決める。
//! [`EventId::MoveComplete`] を組むのはこの module だけである。

use super::change::drop_reason;
use super::{Action, State, current_talk_id, phase_label};
use crate::msg::{EventId, MoveCompleteNotice, MoveResult, ShioriCall};
use crate::status::ExecutionStatus;
use crate::talk::FlowId;

/// 移動の終わりの知らせの往復に殻が載せる返事の名札。
pub(crate) const MOVE_COMPLETE_ORIGIN: &str = "MoveComplete";

/// 知らせの References（ID・スコープ・結果・位置の x と y・残りの x と y・経過ミリ秒）。空の欄は空の文字列。
pub(super) fn references_of(notice: &MoveCompleteNotice) -> Vec<String> {
    let pair = |p: Option<(i32, i32)>| match p {
        Some((x, y)) => [x.to_string(), y.to_string()],
        None => [String::new(), String::new()],
    };
    let [x, y] = pair(notice.position);
    let [rx, ry] = pair(notice.remaining);
    let result = match notice.result {
        MoveResult::Complete => "complete",
        MoveResult::Canceled => "canceled",
    };
    vec![
        notice.id.clone(),
        notice.scope.to_string(),
        result.to_string(),
        x,
        y,
        rx,
        ry,
        notice.elapsed_ms.to_string(),
    ]
}

/// 移動の終わりの知らせを送るか決め、送るなら同期の移動（`notify`）は NOTIFY、ほかは GET を 1 つ返す。
///
/// 主のトークの同期の移動の知らせは、区切りで待っているトークが今のトークでなければ送らない（続きを待つトークが無い）。
/// パラレルの流れは今のトークが替わっても区切りで待ち続けるので、同期の移動でも送る。
/// 非同期の移動の知らせはふだんのイベントなので、どのトークから動かしたかを問わない。
pub(super) fn on_move_complete(
    state: State,
    flow: Option<FlowId>,
    notice: MoveCompleteNotice,
    notify: bool,
) -> (State, Vec<Action>) {
    let name = notice.event_name().to_string();
    if let Some(reason) = drop_reason(&state) {
        tracing::warn!(target: "kanade", event = "move_complete_not_steady", name = %name, notify, reason, phase = phase_label(&state.phase), "定常以外か終了・切替の保留中に移動が終わった——知らせを送らない");
        return (state, Vec::new());
    }
    if notify
        && flow.and_then(FlowId::parallel).is_none()
        && flow != current_talk_id(&state.phase).map(FlowId::Main)
    {
        tracing::info!(target: "kanade", event = "move_complete_replaced", name = %name, talk_id = ?flow.and_then(FlowId::main_talk).map(|t| t.0), current_talk_id = ?current_talk_id(&state.phase).map(|t| t.0), "移動を待っていたトークはもう今のトークでない——知らせを送らない");
        return (state, Vec::new());
    }
    let references = references_of(&notice);
    if let Err(error) = crate::sstp::validate_notify(&name, &references) {
        tracing::warn!(target: "kanade", event = "move_complete_invalid", name = ?name, error = ?error, "移動の終わりの知らせの名前か Reference が検査を破っている——送らない");
        return (state, Vec::new());
    }
    tracing::debug!(target: "kanade", event = "move_complete_sent", name = %name, notify, talk_id = ?flow.and_then(FlowId::main_talk).map(|t| t.0), flow = flow.and_then(FlowId::parallel).map(tracing::field::debug), "移動の終わりの知らせを送る");
    let id = EventId::MoveComplete(name);
    let status = ExecutionStatus::derive(&state.snapshot());
    let call = if notify {
        ShioriCall::Notify {
            id,
            references,
            status,
        }
    } else {
        ShioriCall::Get {
            id,
            references,
            status,
        }
    };
    (state, vec![Action::ShioriRequest(call)])
}

#[cfg(test)]
#[path = "move_complete_tests.rs"]
mod tests;
