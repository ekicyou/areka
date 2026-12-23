//! 運行表のパラレルの 1 本（入口の分け・相と帳簿に触らない開始・開始の中身の取り出し）。

use super::{Action, Phase, State, TermCause, phase_label, take_talk_id};
use crate::msg::ShioriOutcome;
use crate::talk::{ScriptOrigin, StartTalk, TalkId, is_parallel_script};

/// 台本がパラレルの 1 本なら [`start`] の結果、そうでなければ台本をそのまま返す。
pub(super) fn start_if(
    state: &mut State,
    script: String,
    origin: ScriptOrigin,
) -> Result<(TalkId, Action), String> {
    if is_parallel_script(&script) {
        Ok(start(state, script, origin))
    } else {
        Err(script)
    }
}

/// 返事の台本がパラレルの 1 本なら「台本の無い返事」とその開始に分け、ほかの返事はそのまま返す。
///
/// 呼び手は主のトークの側を台本の無い返事のまま進め、続きの段のイベントだけは自分で止める。
pub(super) fn split_reply(
    state: &mut State,
    outcome: ShioriOutcome,
) -> (ShioriOutcome, Option<Action>) {
    match outcome {
        ShioriOutcome::Value(script, level) => match start_if(state, script, ScriptOrigin::GHOST) {
            Ok((_, start)) => (ShioriOutcome::NoContent, Some(start)),
            Err(script) => (ShioriOutcome::Value(script, level), None),
        },
        other => (other, None),
    }
}

/// 終了・切り替えの挨拶の返事がパラレルの 1 本: それを始め、続きの段を送らずに挨拶なしで降ろす相へ進む。
pub(super) fn start_and_unload(mut state: State, script: String) -> (State, Vec<Action>) {
    let (talk_id, start) = start(&mut state, script, ScriptOrigin::GHOST);
    tracing::info!(target: "kanade", event = "parallel_greeting_unload", talk_id = talk_id.0, phase = phase_label(&state.phase), "終了・切り替えの挨拶の返事がパラレルの 1 本——流れを始め、挨拶なしで降ろす");
    state.phase = Phase::Unloading {
        cause: TermCause::CloseSilent,
    };
    (state, vec![start, Action::ShioriUnload])
}

/// 番号だけを取り、相・選択肢の帳簿・`prev_talk` に触らずに [`Action::StartParallel`] を作る。
pub(super) fn start(state: &mut State, script: String, origin: ScriptOrigin) -> (TalkId, Action) {
    let talk_id = take_talk_id(state);
    let mut start = StartTalk::new(talk_id, script);
    start.origin = origin;
    (talk_id, Action::StartParallel(start))
}

/// 再生の開始（主のトークかパラレルの 1 本）の中身。両方に当てる出口の決まりが使う。
pub(super) fn start_of(action: &Action) -> Option<&StartTalk> {
    match action {
        Action::StartTalk(start) | Action::StartParallel(start) => Some(start),
        _ => None,
    }
}

/// [`start_of`] の書き換える側。
pub(super) fn start_of_mut(action: &mut Action) -> Option<&mut StartTalk> {
    match action {
        Action::StartTalk(start) | Action::StartParallel(start) => Some(start),
        _ => None,
    }
}

#[cfg(test)]
#[path = "parallel_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "parallel_greeting_tests.rs"]
mod greeting_tests;
