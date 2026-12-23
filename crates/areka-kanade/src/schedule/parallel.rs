//! 運行表のパラレルの 1 本（入口の分け・相と帳簿に触らない開始・開始の中身の取り出し）。

use super::{Action, State, take_talk_id};
use crate::talk::{ScriptOrigin, StartTalk, TalkId, is_parallel_script};

/// 台本がパラレルの 1 本なら [`start`] の結果、そうでなければ台本をそのまま返す。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "台本の入口がこの分けを呼ぶまでは試験だけが使う")
)]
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
