//! 選択肢の待ちの帳簿の引き継ぎ（前のトークの帳簿を、追記の台本のトークへ移すか捨てるか）と、
//! 終了・切り替えの控えによる待ちの解除。

use super::{Action, ChoicePhase, ChoiceState, State};
use crate::msg::KanadeConfig;
use areka_talk::ChoiceCarry;

/// 出口で 1 回呼ぶ。最終の台本の再生の開始が一括に在れば、控えを新しいトークへ移すか捨てる。
///
/// 移した帳簿は期限を持たない（期限は区切りに着いた時に、追記の台本の終わりから数え直す）。
/// 翻訳を預けている間は、最終の台本がまだ決まらないので控えを残す。
pub(super) fn settle(state: &mut State, actions: &mut [Action], config: &KanadeConfig) {
    if state.translate.is_some() {
        return;
    }
    let Some(left) = state.choice_left.take() else {
        return;
    };
    let next = actions.iter_mut().find_map(|action| match action {
        Action::StartTalk(start) => (config.read_append)(&start.script).map(|head| (start, head)),
        _ => None,
    });
    let Some((start, head)) = next else {
        super::trace_ledger_cleared(&left, "not_carried");
        return;
    };
    start.meta.choice_carry = Some(Box::new(ChoiceCarry {
        choices: Vec::new(),
        timeout_directive: left.timeout_directive,
    }));
    let mut candidates = left.candidates;
    candidates.extend(head.choice_ids);
    let timeout_directive = head.choice_timeout.unwrap_or(left.timeout_directive);
    tracing::info!(
        target: "kanade",
        event = "choice_wait_carried",
        prev_talk_id = left.talk_id.0,
        talk_id = start.talk_id.0,
        choice_count = candidates.len(),
        timeout_directive = ?timeout_directive.map(tracing::field::display),
        "選択肢の待ちを追記の台本のトークへ引き継ぐ"
    );
    state.choice = Some(ChoiceState {
        talk_id: start.talk_id,
        since: left.since,
        candidates,
        deadline: None,
        timeout_directive,
        reached: false,
        phase: ChoicePhase::Waiting,
    });
}

/// 終了か切り替えの控えが在り、今のトークが選択肢の区切りに着いていれば、帳簿を消して
/// [`Action::CancelChoice`] を 1 つ返す。どちらかが欠ければ何もしない。
///
/// 待ちのままではトークが終わらず、控えを消化する `TalkDone` が来ない。選択か時間切れの返事を
/// 待っている段は、その返事がトークを終わらせるか次のトークへ替えるので解かない。
pub(super) fn release_for_pending(state: &mut State) -> Vec<Action> {
    let reason = if state.pending_close.is_some() {
        "close_pending"
    } else if state.pending_change.is_some() {
        "change_pending"
    } else {
        return Vec::new();
    };
    let Some(talk_id) = state
        .choice
        .as_ref()
        .filter(|ledger| ledger.reached && matches!(ledger.phase, ChoicePhase::Waiting))
        .map(|ledger| ledger.talk_id)
    else {
        return Vec::new();
    };
    tracing::info!(
        target: "kanade",
        event = "choice_wait_released",
        reason,
        talk_id = talk_id.0,
        "終了か切り替えの控えがある——選択肢の待ちを解いてトークを終わらせる"
    );
    super::clear_choice_ledger(state, "choice_wait_released");
    vec![Action::CancelChoice { talk_id }]
}

#[cfg(test)]
#[path = "choice_carry_tests.rs"]
mod tests;
