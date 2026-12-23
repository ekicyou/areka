//! `script:` の選択肢を受け付けた後の結末（台本を新しいトークとして始める／空なので何もしない）。
//!
//! 呼び手は [`super::on_choice`] の `script:` の腕だけである。ここでは解決（選択肢の待ちを
//! 閉じる指示）も選択肢の帳簿も扱わない——解決は `on_choice` が [`super::resolve_choice`] で
//! 出し、帳簿は `on_choice` が取り出し済みである。SHIORI への往復も翻訳の依頼も作らない。

use super::super::choice::script_body;
use super::super::parallel::{start_if, start_of_mut};
use super::super::talk_origin::of_shown;
use super::super::{Action, State, start_talk};
use crate::msg::ChoiceInput;
use crate::talk::TalkId;

/// `script:` の選択肢を受け付けた後の結末を決める。
///
/// 台本が 1 文字以上なら新しいトークを始めて `Some(再生開始の行動)` を返し、空なら何も始めず
/// （状態を変えず）`None` を返す。どちらの結末でも記録を 1 件以上出す。
///
/// - 第 3 引数以降（`input.references`）は台本に含めず、どこへも渡さない（記録も出さない）。
/// - 台本がパラレルの 1 本なら、枠も控えも変えずに [`Action::StartParallel`] を返す。
/// - 新しいトークを始めたら、元のトークの番号が `prev_talk` に 1 世代だけ控えられる（`start_talk` が入れる）
///   （元のトークの遅れた完了の知らせをエラーにしないため。選択肢のイベントが台本を返した
///   ときと同じ）。
pub(in crate::schedule) fn begin(
    state: &mut State,
    prev_talk_id: TalkId,
    input: &ChoiceInput,
) -> Option<Action> {
    // 判定は `on_choice` が済ませているので `None` は起きないが、起きても空と同じに扱う。
    let script = script_body(&input.id).unwrap_or("");
    if script.is_empty() {
        tracing::info!(
            target: "kanade",
            event = "choice_script_empty",
            choice_id = %input.id,
            talk_id = prev_talk_id.0,
            "script: の後ろが空——トークを始めず選択肢の待ちだけを閉じる"
        );
        return None;
    }
    let (origin, sender) = of_shown(state, prev_talk_id);
    let (talk_id, mut action) = start_if(state, script.to_string(), origin)
        .unwrap_or_else(|script| start_talk(state, "choice_script", script, origin));
    if let Some(start) = start_of_mut(&mut action) {
        start.meta.sender = sender;
    }
    tracing::info!(
        target: "kanade",
        event = "choice_script_started",
        choice_id = %input.id,
        talk_id = talk_id.0,
        prev_talk_id = prev_talk_id.0,
        parallel = matches!(action, Action::StartParallel(_)).then_some(true),
        "script: の後ろを新しいトークとして始める"
    );
    Some(action)
}

#[cfg(test)]
#[path = "steady_choice_script_tests.rs"]
mod tests;
