//! 運行表の post の出口の規則（`step` の入口の控えと、出口で通す規則の順の正本）。

use super::host_complete::PostResult;
use super::{Action, Input, State, current_talk_id, is_live_phase};
use crate::host_post::PostTicket;
use crate::talk::{TalkEndReason, TalkId};

/// `route` の前に取る控え。
pub(super) struct Before {
    /// 状態から取り出した再生中の控え（腕が新しい控えを置けるように）。
    playing: Option<(TalkId, PostTicket)>,
    /// 入口で生きている相だったか。
    #[allow(dead_code)]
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
pub(super) fn settle(state: &mut State, before: Before, actions: Vec<Action>) -> Vec<Action> {
    settle_playing(state, before.playing, before.ended);
    actions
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
