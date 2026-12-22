//! user_break — 利用者の中断（バルーンの左ダブルクリック）の受理規則。
//!
//! [`super::step`] の横断の腕 `Input::UserBreak` から、場面を問わず呼ばれる。規則は 1 つ
//! ——「再生中なら止める／同じ相手へ二重に止めない／再生中でなければ何も止めない」である。
//! 押されたバルーンのトークの番号が分かり、今のトークと違えば止めない（再生中でないのと同じ扱い）。
//! ただし引き継いだ選択肢の待ちの間は、待ちが始まったトーク以後の番号も今のトークを指すものとする。
//! 再生中でないときの合図は、読み終えたバルーンを閉じた知らせとして
//! [`super::balloon_events::on_idle_double_click`]（表 C）へ渡す。
//! 場面（起動の挨拶・定常のトーク・別れの台詞）でもスコープ番号でも結論を変えない。
//!
//! 止めるのは既存の単一の閉じ口（[`Action::CancelChoice`]）であり、第 2 の停止経路は作らない。
//! 受理そのものは SHIORI への要求を 1 件も積まない。止めたトークの
//! 完了の後に `OnBalloonBreak`（行き違いでは `OnBalloonClose`）を送るかは
//! [`super::balloon_events::after_talk_done`] が決める。

use super::balloon_events::{self, BreakNote};
use super::{Action, State, clear_choice_ledger, current_talk_id, phase_label};
use crate::talk::{TalkDone, TalkEndReason, TalkId};

/// 利用者の中断の要求を受ける。再生中なら停止の指示を 1 件返し、相手と scope を帳簿に控える。
///
/// `scope`（どのバルーンで起きたか）は記録と控え（`OnBalloonBreak` の Reference1 の源）へ載せる
/// だけで、受理の判断には使わない。
/// `pending_close` の有無でも断らない——受理は SHIORI へ何も出さないため、マウス入力の
/// 「close 保留中は GET を出さない」規則の対象外である（完了の後のイベントは終了の保留を見て送らない）。
pub(super) fn on_user_break(
    mut state: State,
    scope: u32,
    pressed: Option<TalkId>,
) -> (State, Vec<Action>) {
    let Some(talk_id) = current_talk_id(&state.phase) else {
        tracing::debug!(
            target: "kanade",
            event = "balloon_break_no_talk",
            scope,
            reason = "not_playing",
            phase = phase_label(&state.phase),
            "中断の要求を受けたが再生中のトークが無い——何も止めない（要件 2.2）"
        );
        return balloon_events::on_idle_double_click(state, None);
    };

    // 押されたバルーンの台詞が今のトークでなければ（読み終えた X を押した瞬間に Y が始まった）、
    // 利用者が見ていない Y は止めず、読み終えたバルーンを閉じた知らせ（表 C）へ渡す。
    // `None`（表示の側が番号を知らない）は今のトークを止める。
    // 引き継いだ待ちの間は、画面がまだ前のトークの番号を返すので、待ちが始まったトーク以後の番号も
    // 今のトークを指すものとする。
    let names_current = |p: TalkId| {
        p == talk_id
            || state
                .choice
                .as_ref()
                .is_some_and(|ledger| (ledger.since.0..talk_id.0).contains(&p.0))
    };
    if let Some(pressed) = pressed.filter(|&p| !names_current(p)) {
        tracing::debug!(
            target: "kanade",
            event = "balloon_break_no_talk",
            scope,
            reason = "other_talk",
            pressed_talk_id = pressed.0,
            current_talk_id = talk_id.0,
            "押されたバルーンのトークは今のトークでない——何も止めない（表 C へ）"
        );
        return balloon_events::on_idle_double_click(state, Some(pressed));
    }

    if state
        .user_break_talk
        .is_some_and(|note| note.talk_id == talk_id)
    {
        tracing::debug!(
            target: "kanade",
            event = "balloon_break_no_talk",
            scope,
            reason = "already_breaking",
            "同じトークへの 2 件目の中断——二重に止めない（要件 2.4）"
        );
        return (state, Vec::new());
    }

    tracing::info!(
        target: "kanade",
        event = "balloon_break_accepted",
        scope,
        talk_id = talk_id.0,
        phase = phase_label(&state.phase),
        "利用者の中断を受け入れた——現行のトークを止める（要件 2.1・6.1）"
    );
    state.user_break_talk = Some(BreakNote { talk_id, scope });
    // 選択の帳簿は**受理のこの時点で**消す。完了通知を待って消す形だと、
    // 受理から `TalkDone` が戻るまでの間に期限を過ぎた `Tick` が届いたとき、
    // `steady::fire_choice_timeout_if_due`（中断の有無を見ない）が `OnChoiceTimeout` を
    // SHIORI へ送ってしまう。利用者は選ばずに終わらせると決めたのだから、帳簿はここで役目を終える。
    clear_choice_ledger(&mut state, "user_break");
    super::talk_spoken::mark_broken(&state, talk_id);
    (state, vec![Action::CancelChoice { talk_id }])
}

/// 現行トークの完了を受けた時点で中断の帳簿を空にし、相手がこのトークなら控えを返す。
///
/// 帳簿を空にするのは終わり方に依らない——呼び手（[`super::on_talk_done`]）が現行トークの完了と
/// 突合した後に 1 度だけ呼ぶので、ここが不変条件「帳簿は現行トークの完了で必ず空になる」の
/// 単一の履行点であり、1 つの中断の控えを取り出すのも 1 回だけになる。
pub(super) fn take_break(state: &mut State, done: &TalkDone) -> Option<BreakNote> {
    state
        .user_break_talk
        .take()
        .filter(|note| note.talk_id == done.talk_id)
}

/// 取り出した控え（[`take_break`]）から、終了へ進むべきかを返す。
///
/// 真になるのは「利用者の中断で終わり（控えた相手と一致する `Interrupted`）、かつ止めた時点で
/// 台本が終了を予約していた（`quit_reserved`）」ときだけである。
///
/// 新しいトークによる差し替えと選択肢の時間切れの解除は、控えが無いので偽になる——終了の予約は
/// 利用者の中断のときだけ効く。
pub(super) fn is_break_quit(broke: Option<BreakNote>, done: &TalkDone) -> bool {
    broke.is_some() && done.reason == TalkEndReason::Interrupted && done.quit_reserved
}

#[cfg(test)]
#[path = "user_break_tests.rs"]
mod tests;
