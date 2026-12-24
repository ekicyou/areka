//! 押しっぱなしの 1 続きと、繰り返しを送るかの判断。

use areka_actor::{ReplyError, ReplyReceiver};
use areka_kanade::RaiseOutcome;
use bevy_ecs::prelude::Entity;
use wintf::ecs::window::KeyRun;

/// 同じ 1 続きかを決める 3 つの値。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct HoldKey {
    pub window: Entity,
    pub vk: u16,
    pub run: KeyRun,
}

/// 送った押下の 1 続き。
pub(super) struct Hold {
    pub key: HoldKey,
    /// 送った回数。
    pub count: u32,
    /// 最後に送った分の返事の受け口。
    pub reply: ReplyReceiver<RaiseOutcome>,
}

/// 最後に送った分の返事の様子。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ReplyState {
    Waiting,
    Accepted,
    Refused,
    /// 返事が来ないまま返信端が落ちた。
    Gone,
}

/// 繰り返しをどう扱うか。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RepeatStep {
    /// 捨てる。1 続きは変えない。
    Ignore,
    /// この回数で送る。
    Send(u32),
    /// 送らずに 1 続きを終える。`gone` は返信端が落ちていたか。
    End { gone: bool },
}

/// 受け口を覗いた結果を返事の様子に写す。
pub(super) fn reply_state(got: Result<Option<RaiseOutcome>, ReplyError>) -> ReplyState {
    match got {
        Ok(None) => ReplyState::Waiting,
        Ok(Some(RaiseOutcome::Script | RaiseOutcome::NoReply)) => ReplyState::Accepted,
        Ok(Some(RaiseOutcome::NotSteady | RaiseOutcome::NotAllowed | RaiseOutcome::Failed)) => {
            ReplyState::Refused
        }
        Err(_) => ReplyState::Gone,
    }
}

/// 繰り返しの扱いを決める。`held` は今の 1 続きと回数。`reply` は同じ 1 続きのときだけ呼ぶ。
pub(super) fn repeat_step(
    held: Option<(HoldKey, u32)>,
    now: HoldKey,
    reply: impl FnOnce() -> ReplyState,
) -> RepeatStep {
    let Some((_, count)) = held.filter(|(key, _)| *key == now) else {
        return RepeatStep::Ignore;
    };
    match reply() {
        ReplyState::Waiting => RepeatStep::Ignore,
        ReplyState::Accepted => RepeatStep::Send(count.saturating_add(1)),
        ReplyState::Refused => RepeatStep::End { gone: false },
        ReplyState::Gone => RepeatStep::End { gone: true },
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
