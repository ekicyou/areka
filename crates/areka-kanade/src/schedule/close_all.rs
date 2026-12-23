//! `OnCloseAll` の返事待ちの捌きと、強制終了で送る通知の列。

use super::{Action, Input, Phase, State, events, events_close_all};
use crate::msg::{CloseReason, KanadeConfig, ShioriCall, ShioriOutcome};
use crate::talk::is_parallel_script;

/// `ClosePending { then: Some(one) }`（`OnCloseAll` の GET の返事待ち）の遷移。
///
/// - パラレルの 1 本 → それを始めて挨拶なしで降ろす（`OnClose` は送らない）。
/// - 台本 → 別れの台詞の待ちへ（`OnClose` は送らない）。
/// - 204 → `one` で `OnClose` の GET を送り `ClosePending { then: None }` へ。
/// - Tick → `last_now` を進めるだけ。
/// - そのほか（重なった終了の指示を含む）→ 記録して捨てる。
pub(super) fn step(
    mut state: State,
    input: Input,
    config: &KanadeConfig,
    one: CloseReason,
) -> (State, Vec<Action>) {
    match input {
        Input::ShioriReply {
            outcome: ShioriOutcome::Value(script, _),
            ..
        } if is_parallel_script(&script) => super::parallel::start_and_unload(state, script),
        Input::ShioriReply {
            outcome: ShioriOutcome::Value(script, _),
            ..
        } => super::close::start_close_talk(state, script, config),
        Input::ShioriReply {
            outcome: ShioriOutcome::NoContent,
            ..
        } => {
            tracing::info!(target: "kanade", event = "close_all_no_content", reason = one.as_ref_str(), "OnCloseAll 応答なし（204）——OnClose GET を送る");
            state.phase = Phase::ClosePending { then: None };
            let call = events::on_close(one, &state.snapshot_without_talk());
            (state, vec![Action::ShioriRequest(call)])
        }
        Input::Tick { now } => {
            state.last_now = Some(now);
            (state, Vec::new())
        }
        _ => {
            tracing::warn!(target: "kanade", event = "close_all_pending_input_ignored", "OnCloseAll の応答待ちに無関係な入力——現 Phase 維持で継続");
            (state, Vec::new())
        }
    }
}

/// 強制終了で送る通知の列。「すべて」の値で、まだ `OnClose` も `OnCloseAll` も送っていない段の
/// ときだけ `OnCloseAll` の NOTIFY を `OnClose` の NOTIFY の前に置く。
pub(super) fn force_quit_calls(state: &State, reason: CloseReason) -> Vec<ShioriCall> {
    let snapshot = state.snapshot_without_talk();
    let sent = matches!(
        state.phase,
        Phase::ClosePending { .. }
            | Phase::CloseTalkWait { .. }
            | Phase::ChangeClosePending
            | Phase::ChangeCloseTalkWait { .. }
    );
    let mut calls = Vec::with_capacity(2);
    if reason.is_all() && !sent {
        calls.push(events_close_all::on_close_all_notify(reason, &snapshot));
    }
    calls.push(events::on_close_notify(reason.one(), &snapshot));
    calls
}

#[cfg(test)]
#[path = "close_all_tests.rs"]
mod tests;
