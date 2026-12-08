//! 台本の控え（閉じるきっかけになった台本・起動の台詞の見張り）。

use super::change::is_change_phase;
use super::{Action, Input, Phase, State, TermCause};
use crate::change::KanadeNotice;
use crate::msg::ShioriOutcome;
use crate::talk::TalkId;

/// 台本の控え（[`State`] の 1 欄）。
#[derive(Default)]
pub(crate) struct TalkRecord {
    /// 閉じるきっかけになった台本（`OnClose` の返した台本か `\-` を含む台本）。
    pub closing: Option<String>,
    /// 起動の台詞の見張り（起動の終わりで立ち、`BootTalkEnded` を送るか終わりの系列・切替の相へ入ると外れる）。
    pub boot: Option<BootWatch>,
}

/// 起動の台詞の見張り。
pub(crate) struct BootWatch {
    /// 起動の台詞のトーク（起動の根がどれも台本を返さず台詞を始めなかったときは `None`）。
    talk_id: Option<TalkId>,
    /// 起動の台本（無ければ `None`）。
    script: Option<String>,
    /// 起動の記録を書かせる起動か（見張りを立てた時に書き手が在ったか）。
    record: bool,
}

/// 起動の終わり（`basewareversion` へ進むとき）に起動の台詞を控える。
pub(super) fn begin_boot(state: &mut State, talk: Option<(TalkId, String)>, record: bool) {
    let (talk_id, script) = match talk {
        Some((id, script)) => (Some(id), Some(script).filter(|s| !s.is_empty())),
        None => (None, None),
    };
    state.talk_record.boot = Some(BootWatch {
        talk_id,
        script,
        record,
    });
}

/// 定常に入り、終了・切替の保留が無く、今のトークが起動の台詞でなくなったら、起動の台詞を終えた知らせを 1 回だけ返す。
///
/// 書き手の在る起動では、知らせの前に起動の記録の指示を 1 つ置く。
///
/// 終わりの系列・切替の相へ入ったら送らずに見張りを外す（切替が中止されて定常へ戻っても送らない）。
pub(super) fn observe_boot_talk(state: &mut State) -> Vec<Action> {
    let Some(watch) = state.talk_record.boot.as_ref() else {
        return Vec::new();
    };
    let now = match &state.phase {
        Phase::Steady { talk } => talk.as_ref().map(|t| t.talk_id),
        Phase::ClosePending { .. }
        | Phase::CloseTalkWait { .. }
        | Phase::Unloading { .. }
        | Phase::Stopped => {
            tracing::debug!(target: "kanade", event = "boot_talk_watch_dropped", reason = "closing", "起動の台詞を終える前に終わりの系列へ入った——起動の台詞の終わりは送らない");
            state.talk_record.boot = None;
            return Vec::new();
        }
        phase if is_change_phase(phase) => {
            tracing::debug!(target: "kanade", event = "boot_talk_watch_dropped", reason = "changing", "起動の台詞を終える前に切替の相へ入った——起動の台詞の終わりは送らない");
            state.talk_record.boot = None;
            return Vec::new();
        }
        _ => return Vec::new(),
    };
    let held = state.pending_close.is_some() || state.pending_change.is_some();
    if held || (now.is_some() && now == watch.talk_id) {
        return Vec::new();
    }
    let Some(BootWatch { script, record, .. }) = state.talk_record.boot.take() else {
        return Vec::new();
    };
    tracing::info!(target: "kanade", event = "boot_talk_ended", has_script = script.is_some(), record, "起動の台詞を終えた——知らせを送る");
    let notice = Action::Notice(KanadeNotice::BootTalkEnded { script });
    if record {
        vec![Action::RecordBoot, notice]
    } else {
        vec![notice]
    }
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
