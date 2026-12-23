//! 他のゴーストから届いたイベントの運行表の側（受けの判断・要求の組み立て・空の返事・送り手の印）。

use super::change::drop_reason;
use super::events::SourceEvent;
use super::parallel::start_of_mut;
use super::translate::ScriptSource;
use super::wait_queue::Waiting;
use super::{Action, Input, State, phase_label};
use crate::change::ShioriMethod;
use crate::msg::{EventId, ShioriCall, ShioriOutcome};
use crate::other_ghost::OtherGhostId;
use crate::status::ExecutionStatus;
use crate::talk::TalkSender;
use areka_talk::{ScriptOrigin, SecurityLevel};

/// 他のゴーストから届いたイベントの要求の名札。
pub(crate) const OTHER_GHOST_ORIGIN: &str = "OtherGhost";

/// 他のゴーストから届いたイベントを受けるか決め、受けるなら GET か NOTIFY を 1 つ返す（状態は変えない）。
///
/// 送り手の台本が先へ進んでいても捨てないので、トークの番号は見ない。送れない名前は `warn!` の上で
/// 捨てる（受け手を故障にしない）。Reference の改行と NUL は殻の送出の口が取り除く。
pub(super) fn on_event(
    state: State,
    id: OtherGhostId,
    references: Vec<String>,
    method: ShioriMethod,
) -> (State, Vec<Action>) {
    if let Some(reason) = drop_reason(&state) {
        tracing::info!(target: "kanade", event = "other_ghost_event_not_accepted", id = ?id.name, method = ?method, reason, phase = phase_label(&state.phase), "定常以外か終了・切替の保留中に他のゴーストからイベントが届いた——受けない");
        return (state, Vec::new());
    }
    if crate::other_ghost::is_invalid_name(&id.name) {
        tracing::warn!(target: "kanade", event = "other_ghost_event_invalid", id = ?id.name, "他のゴーストからのイベントの名前が空・空白・制御文字だけか改行を含む——送らない");
        return (state, Vec::new());
    }
    let id = EventId::OtherGhost(id);
    let status = ExecutionStatus::derive(&state.snapshot());
    let call = match method {
        ShioriMethod::Get => ShioriCall::Get {
            id,
            references,
            status,
        },
        ShioriMethod::Notify => ShioriCall::Notify {
            id,
            references,
            status,
        },
    };
    (state, vec![Action::ShioriRequest(call)])
}

/// 他のゴーストから届いたイベントの返事が 200 で値が空: 何もしない（今のトークはそのまま続く）。
pub(super) fn on_empty_reply(state: State) -> (State, Vec<Action>) {
    tracing::debug!(target: "kanade", event = "other_ghost_empty_reply", "他のゴーストから届いたイベントの返事が空——何もしない");
    (state, Vec::new())
}

/// 入力が送り手の名前つきのイベントへの台本の返事なら、その送り手（`route` の前、控えが取り出される前に呼ぶ）。
pub(super) fn reply_sender(state: &State, input: &Input) -> Option<TalkSender> {
    let Input::ShioriReply {
        outcome: ShioriOutcome::Value(..),
        ..
    } = input
    else {
        return None;
    };
    match &state.reply_source.as_ref()?.id {
        EventId::OtherGhost(OtherGhostId {
            from: Some(from), ..
        }) => Some(TalkSender::Ghost(from.to_string())),
        _ => None,
    }
}

/// 一括の再生の開始の送り手を `sender` にする（`None` なら腕の値のまま）。
pub(super) fn stamp_sender(sender: Option<TalkSender>, actions: &mut [Action]) {
    let Some(sender) = sender else {
        return;
    };
    for action in actions {
        if let Some(start) = start_of_mut(action) {
            start.meta.sender = sender.clone();
        }
    }
}

/// 失敗のイベントの返事の台本を、今のトークが終わった後に始める列の最後へ入れる。
///
/// 出どころは送った GET の ID と Reference のまま（話していないときの返事と同じ翻訳の Reference にする）。
pub(super) fn wait_reply(
    state: &mut State,
    origin: &'static str,
    script: String,
    level: SecurityLevel,
) {
    state.waits.push(Waiting {
        script,
        label: origin,
        origin: super::talk_origin::lowered_for_queue(ScriptOrigin::GHOST, level),
        sender: TalkSender::Runner,
        strict: false,
        source: state.replied_source.take().unwrap_or_else(|| {
            tracing::warn!(target: "kanade", event = "other_ghost_failure_source_missing", origin, "失敗のイベントの返事の元の GET が分からない——Reference を空にして列へ入れる");
            ScriptSource::Event(SourceEvent {
                id: EventId::Static(origin),
                references: Vec::new(),
            })
        }),
        translate: true,
        command: "",
        tagged: false,
        ticket: None,
    });
}

#[cfg(test)]
#[path = "other_ghost_tests.rs"]
mod tests;
