//! 台本の控え（閉じるきっかけになった台本）。

use super::{Input, Phase, State, TermCause};
use crate::msg::ShioriOutcome;

/// 台本の控え（[`State`] の 1 欄）。
#[derive(Default)]
pub(crate) struct TalkRecord {
    /// 閉じるきっかけになった台本（`OnClose` の返した台本か `\-` を含む台本）。
    pub closing: Option<String>,
}

/// 遷移の前に、この入力で終わりの系列へ入るならきっかけになる台本を拾う（[`super::step`] が `route` の前に呼ぶ）。
pub(super) fn closing_candidate(state: &State, input: &Input) -> Option<String> {
    match (&state.phase, input) {
        (
            Phase::ClosePending { .. },
            Input::ShioriReply {
                outcome: ShioriOutcome::Value(script, _),
                ..
            },
        ) => Some(script.clone()),
        (
            Phase::Steady { talk: Some(talk) } | Phase::BootVersion { talk: Some(talk) },
            Input::TalkDone(done),
        ) if done.talk_id == talk.talk_id => Some(talk.script.clone()),
        _ => None,
    }
}

/// 遷移の後に、別れの台詞の待ちか `\-` の終了へ入っていれば拾った台本を控える。
///
/// `OnClose` の 204・強制・SHIORI の失敗はこの 2 つの相へ入らないので控えない。
pub(super) fn note_closing(state: &mut State, script: Option<String>) {
    let entered = matches!(
        state.phase,
        Phase::CloseTalkWait { .. }
            | Phase::Unloading {
                cause: TermCause::Quit
            }
    );
    if entered && let Some(script) = script {
        tracing::debug!(target: "kanade", event = "closing_script_noted", "閉じるきっかけの台本を控えた");
        state.talk_record.closing = Some(script);
    }
}

#[cfg(test)]
#[path = "talk_record_tests.rs"]
mod tests;
