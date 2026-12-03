//! 運行表の post の出口の規則（`step` の入口の控えと、出口で通す規則の順の正本）。

use super::host_complete::{Completion, PostResult, complete_call};
use super::{Action, Input, Phase, State, TermCause, current_talk_id, is_live_phase, phase_label};
use crate::host_post::PostTicket;
use crate::talk::{TalkEndReason, TalkId};

/// `route` の前に取る控え。
pub(super) struct Before {
    /// 状態から取り出した再生中の控え（腕が新しい控えを置けるように）。
    playing: Option<(TalkId, PostTicket)>,
    /// 入口で生きている相だったか。
    live: bool,
    /// 入力がトークの終わり（最後まで・`\-`）ならその番号。
    ended: Option<TalkId>,
}

/// `route` の前に呼び、再生中の控えを状態から取り出す。
pub(super) fn before(state: &mut State, input: &Input) -> Before {
    let ended = match input {
        Input::TalkDone(done)
            if matches!(done.reason, TalkEndReason::Ended | TalkEndReason::Quit) =>
        {
            Some(done.talk_id)
        }
        _ => None,
    };
    Before {
        playing: state.completes.playing.take(),
        live: is_live_phase(&state.phase),
        ended,
    }
}

/// 翻訳の出口の規則の後に呼び、出口の規則を順に通す。
pub(super) fn settle(state: &mut State, before: Before, mut actions: Vec<Action>) -> Vec<Action> {
    settle_playing(state, before.playing, before.ended);
    if before.live && !is_live_phase(&state.phase) {
        settle_shutdown(state, &mut actions);
    }
    drop_undeliverable(state);
    actions
}

/// この先 SHIORI へ何も送れない相（故障で降ろす・停止後）。
fn never_sends(phase: &Phase) -> bool {
    matches!(
        phase,
        Phase::Unloading {
            cause: TermCause::Fault(_)
        } | Phase::Stopped
    )
}

fn is_round_trip(action: &Action) -> bool {
    matches!(
        action,
        Action::ShioriRequest(_) | Action::ShioriUnload | Action::Translate(_)
    )
}

/// 完了 1 つの `OnHostComplete` を送る行動にし、送ったことを記録する。
fn send_completion(completion: &Completion) -> Action {
    tracing::debug!(target: "kanade", event = "host_complete_sent", command = %completion.ticket.command, tagged = true, "OnHostComplete を送る");
    Action::ShioriRequest(complete_call(completion))
}

/// 終了・切り替えの始まり: 列を全部捨て（控えつきは 204）、送れる相なら完了の控えを全部、一括の
/// 最初の往復の直前へ並べる。殻は最後の往復の答えしか入れ直さないので、並べた完了の答えは捨てられる。
fn settle_shutdown(state: &mut State, actions: &mut Vec<Action>) {
    for ticket in state.waits.purge(phase_label(&state.phase)) {
        state.completes.decide(ticket, PostResult::Dropped);
    }
    if never_sends(&state.phase) {
        return;
    }
    let at = actions
        .iter()
        .position(is_round_trip)
        .unwrap_or(actions.len());
    let calls: Vec<Action> = state
        .completes
        .pending
        .drain(..)
        .map(|completion| send_completion(&completion))
        .collect();
    actions.splice(at..at, calls);
}

/// 送れない相に残った完了の控え・再生中の控え・列を全部捨て、送れなかった `Tag` の件数を残す。
fn drop_undeliverable(state: &mut State) {
    if !never_sends(&state.phase)
        || (state.completes.pending.is_empty()
            && state.completes.playing.is_none()
            && state.waits.is_empty())
    {
        return;
    }
    let queued = state.waits.purge(phase_label(&state.phase)).len();
    let count = state.completes.pending.drain(..).count()
        + usize::from(state.completes.playing.take().is_some())
        + queued;
    tracing::warn!(target: "kanade", event = "host_complete_undelivered", count, phase = phase_label(&state.phase), "SHIORI へ送れない相に残った完了を捨てた——送れなかった Tag の件数");
}

/// 再生中の控えの決着: 入力がそのトークの終わりなら `completed`、今の枠がそのトークでなければ
/// `interrupted`、どちらでもなければ戻す。
fn settle_playing(state: &mut State, playing: Option<(TalkId, PostTicket)>, ended: Option<TalkId>) {
    let Some((talk_id, ticket)) = playing else {
        return;
    };
    if ended == Some(talk_id) {
        state.completes.decide(ticket, PostResult::Completed);
    } else if current_talk_id(&state.phase) != Some(talk_id) {
        state.completes.decide(ticket, PostResult::Interrupted);
    } else {
        state.completes.playing = Some((talk_id, ticket));
    }
}

#[cfg(test)]
#[path = "post_settle_idle_tests.rs"]
mod idle_tests;

#[cfg(test)]
#[path = "post_settle_order_tests.rs"]
mod order_tests;

#[cfg(test)]
#[path = "post_settle_shutdown_tests.rs"]
mod shutdown_tests;
