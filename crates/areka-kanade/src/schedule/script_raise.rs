//! 台本が名前を書いたイベント（`\![raise]`・`\![notify]`）を送るかの判断と、その空の返事（`src/schedule/script_raise.rs`）。
//!
//! 判断は「相と終了・切替の保留 → 今のトークの番号 → 名前と Reference の検査」の順に止める。
//! [`EventId::ScriptRaise`] を組むのはこの module だけである。

use super::change::drop_reason;
use super::{Action, State, current_talk_id, phase_label};
use crate::change::ShioriMethod;
use crate::msg::{EventId, ScriptRaise, ShioriCall};
use crate::request_origin::RequestOrigin;
use crate::status::ExecutionStatus;

/// `\![raise]`・`\![notify]` の往復に殻が載せる返事の名札。
pub(crate) const SCRIPT_RAISE_ORIGIN: &str = "ScriptRaise";

/// 台本が名前を書いたイベントを送るか決め、送るなら GET か NOTIFY を 1 つ返す（状態は変えない）。
pub(super) fn on_script_raise(state: State, raise: ScriptRaise) -> (State, Vec<Action>) {
    let ScriptRaise {
        id,
        references,
        method,
        talk_id,
        level,
    } = raise;
    if let Some(reason) = drop_reason(&state) {
        tracing::warn!(target: "kanade", event = "script_raise_not_steady", id = ?id, method = ?method, reason, phase = phase_label(&state.phase), "定常以外か終了・切替の保留中に台本がイベントを書いた——送らない");
        return (state, Vec::new());
    }
    if let Some(current) = current_talk_id(&state.phase)
        && current != talk_id
    {
        tracing::info!(target: "kanade", event = "script_raise_replaced", id = ?id, method = ?method, talk_id = talk_id.0, current_talk_id = current.0, "イベントを書いた台本はもう置き換えられている——送らない");
        return (state, Vec::new());
    }
    if let Err(error) = crate::sstp::validate_notify(&id, &references) {
        tracing::warn!(target: "kanade", event = "script_raise_invalid", id = ?id, method = ?method, error = ?error, reference_count = references.len(), "台本が書いたイベントの名前か Reference が検査を破っている——送らない");
        return (state, Vec::new());
    }
    let event_id = EventId::ScriptRaise(id, level);
    let wire = RequestOrigin::of_event(&event_id).wire();
    tracing::debug!(target: "kanade", event = "script_raise_sent", id = %event_id.as_str(), method = ?method, reference_count = references.len(), sender_type = %wire.sender_type, security_level = wire.security_level, talk_id = talk_id.0, "台本が書いたイベントを送る");
    let status = ExecutionStatus::derive(&state.snapshot());
    let call = match method {
        ShioriMethod::Get => ShioriCall::Get {
            id: event_id,
            references,
            status,
        },
        ShioriMethod::Notify => ShioriCall::Notify {
            id: event_id,
            references,
            status,
        },
    };
    (state, vec![Action::ShioriRequest(call)])
}

/// `\![raise]` の返事が 200 で値が空: 何もしない（今のトークはそのまま続く）。
pub(super) fn on_empty_reply(state: State) -> (State, Vec<Action>) {
    tracing::debug!(target: "kanade", event = "script_raise_empty_reply", "台本が書いたイベントの返事が空——何もしない");
    (state, Vec::new())
}

#[cfg(test)]
#[path = "script_raise_tests.rs"]
mod tests;
