//! 運行表の翻訳（`OnTranslate`）——帳簿の型・元のイベントの控え・応答の読み（純粋）。
//!
//! SHIORI が返した台詞は、再生の前に `OnTranslate` で 1 回だけ翻訳にかける。そのための
//! 運行表の側の部品をここに置く。外から渡す口の型（展開と MAKOTO の口）は別のモジュール
//! [`crate::translate`] で、`crate::change` と `schedule::change` と同じ分け方をとる。

use super::events::SourceEvent;
use super::{Action, Input, Phase, State};
use crate::msg::{ShioriCall, ShioriFailure, ShioriFault, ShioriOutcome};
use crate::request_origin::RequestOrigin;
use crate::status::ExecutionStatus;
use crate::talk::{ScriptOrigin, TalkId};
use areka_talk::SecurityLevel;

/// 台本の出どころ（翻訳の組み立てと script 種別の記録の表示の語の素）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScriptSource {
    /// SHIORI のイベントへの応答（元の GET の ID と Reference）。
    Event(SourceEvent),
    /// 外からの台本（Owned SSTP の SEND 相当）と、`OnTranslate` の要求の出どころ（頼んだ者のもの）。
    SstpSend(RequestOrigin),
}

impl ScriptSource {
    /// MAKOTO の口の 2 つ目（元のイベントの ID）。SSTP SEND は元のイベントが無いので空文字。
    pub(crate) fn makoto_id(&self) -> &str {
        match self {
            Self::Event(source) => source.id.as_str(),
            Self::SstpSend(_) => "",
        }
    }
}

/// 記録の欄の表示: イベントはその ID、SSTP SEND は `sstp-send`。
impl std::fmt::Display for ScriptSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Event(source) => f.write_str(source.id.as_str()),
            Self::SstpSend(_) => f.write_str("sstp-send"),
        }
    }
}

/// 翻訳の待ちの帳簿（[`State::translate`](super::State)）。高々 1 つ。
pub(crate) struct TranslateWait {
    /// 預けた一括の再生の開始の `talk_id`。
    pub talk_id: TalkId,
    /// 台本の出どころ（記録用）。
    pub source: ScriptSource,
    /// 腕が返した一括をそのまま（順序を保つ）。
    pub deferred: Vec<Action>,
}

/// 殻へ渡す翻訳の依頼（`Action::Translate` の中身）。
pub(crate) struct TranslateRequest {
    /// SHIORI が返したままの台詞（展開の前）。
    pub script: String,
    /// 台本の出どころ（`OnTranslate` の組み立ての選び・Reference2・3 の源）。
    pub source: ScriptSource,
    /// 捕まえた時点の状態から導いた Status。
    pub status: ExecutionStatus,
}

/// 殻が運行表へ戻す翻訳の結果（`Input::TranslateDone` の中身）。`Err` は輸送路の失敗だけ。
pub(crate) type TranslateResult = Result<Translated, ShioriFailure>;

/// 翻訳の結果の中身: MAKOTO の口を通した最終の台詞と、`OnTranslate` の応答のレベル
/// （204・エラー応答・起きない結果では `Local`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Translated {
    /// 最終の台詞。
    pub script: String,
    /// 翻訳の応答のレベル（預けたトークの出どころを下げる材料）。
    pub level: SecurityLevel,
}

#[cfg(test)]
impl Translated {
    /// テスト用: 応答のレベルが `Local` の翻訳の結果。
    pub(crate) fn local(script: impl Into<String>) -> Self {
        Self {
            script: script.into(),
            level: SecurityLevel::Local,
        }
    }
}

/// `OnTranslate` の応答の読み（[`read_reply`] の返り値）。
#[derive(Debug)]
pub(crate) enum ReplyReading {
    /// MAKOTO の口へ渡す台詞と、翻訳の応答のレベル（応答の台詞でなければ `Local`）。
    Proceed(String, SecurityLevel),
    /// 輸送路の失敗（記録は運行表が結果を受けたときに残す）。
    Failed(ShioriFailure),
}

/// [`before`] が入力から取り出した、出口の規則（[`after`]）の材料。
pub(super) struct Replied {
    /// 入力が SHIORI の応答で結果が台詞（`Value`）のときの、その台詞（それ以外は `None`）。
    script: Option<String>,
    /// 応答を待っていた GET の元のイベント（控えから取り出したもの）。
    source: Option<SourceEvent>,
    /// 台詞の応答の `SecurityLevel`（台詞の応答でなければ `Local`）。
    level: SecurityLevel,
}

impl Replied {
    /// 入力が台詞の応答で元のイベントが分かるときの出どころ（script 種別の記録の材料）。
    pub(super) fn talk_source(&self) -> Option<ScriptSource> {
        self.script.as_ref()?;
        self.source.clone().map(ScriptSource::Event)
    }

    /// 台詞の応答で元のイベントが分かるときだけ、元のイベントの基本の出どころを応答のレベルで
    /// 下げた値。
    pub(super) fn reply_origin(&self) -> Option<ScriptOrigin> {
        self.script.as_ref()?;
        let source = self.source.as_ref()?;
        Some(RequestOrigin::base_of(&source.id).lowered_by(self.level))
    }
}

/// [`step`](super::step) が `route` の前に呼ぶ。入力が SHIORI の応答なら、応答を待っていた GET の
/// 元のイベントの控えを取り出し（控えは 1 回だけ使う）、台詞の応答ならその台詞と一緒に返す。
/// 他の入力では控えに触れない。
pub(super) fn before(state: &mut State, input: &Input) -> Replied {
    match input {
        Input::ShioriReply { outcome, .. } => {
            let (script, level) = match outcome {
                ShioriOutcome::Value(script, level) => (Some(script.clone()), *level),
                _ => (None, SecurityLevel::Local),
            };
            Replied {
                script,
                source: state.reply_source.take(),
                level,
            }
        }
        _ => Replied {
            script: None,
            source: None,
            level: SecurityLevel::Local,
        },
    }
}

/// [`step`](super::step) が `route` の後に呼ぶ出口の規則（[`capture`]）。SHIORI の台詞の再生開始を
/// 捕まえ、一括を帳簿へ預けて `[Action::Translate]` に替える。
pub(super) fn after(state: &mut State, replied: Replied, actions: Vec<Action>) -> Vec<Action> {
    capture(state, replied, actions)
}

/// [`after`] の後に呼ぶ。返す一括の最後の往復が GET ならその ID と Reference の写しを控え、
/// NOTIFY・降ろす往復・翻訳の依頼なら控えを空にする。往復の無い一括では変えない。
///
/// 殻は一括の最後の往復の結果だけを入れ直すので、次の応答の入力はここで控えた往復のものになる。
pub(super) fn note_last_round_trip(state: &mut State, actions: &[Action]) {
    let last_round_trip = actions.iter().rev().find_map(|action| match action {
        Action::ShioriRequest(ShioriCall::Get { id, references, .. }) => Some(Some(SourceEvent {
            id: id.clone(),
            references: references.clone(),
        })),
        Action::ShioriRequest(ShioriCall::Notify { .. })
        | Action::ShioriUnload
        | Action::Translate(_) => Some(None),
        _ => None,
    });
    if let Some(source) = last_round_trip {
        state.reply_source = source;
    }
}

/// 出口の規則。次の 4 つをすべて満たす一括を、順序を保って帳簿へ預け、翻訳の行動 1 つに替える。
///
/// ⑴ 入力が SHIORI の応答で結果が台詞 ⑵ その台詞が 1 文字以上 ⑶ 一括に再生の開始がある
/// ⑷ 元のイベントが `OnTranslate` でない（外から頼まれた `OnTranslate` の応答を再び翻訳しない）
/// ⑸ 再生の開始が翻訳しない印のトークでない（印は毎回取り出し、1 回だけ読む）。
///
/// ⑴⑶ を満たして ⑵ か ⑷ を満たさないとき、または元のイベントが分からないとき（構造上は
/// 起きない）は、記録を 1 件残して翻訳せずに再生する。相・採番・期限・控えは腕が決めたまま
/// 触らない。Status は捕まえた時点（腕が相を決めた後＝再生を始める時点）の状態から導く。
fn capture(state: &mut State, replied: Replied, mut actions: Vec<Action>) -> Vec<Action> {
    let no_translate = state.completes.no_translate.take();
    let Some(script) = replied.script else {
        return actions;
    };
    let Some(talk_id) = actions.iter().find_map(|action| match action {
        Action::StartTalk(start) => Some(start.talk_id),
        _ => None,
    }) else {
        return actions;
    };
    if no_translate == Some(talk_id) {
        tracing::debug!(target: "kanade", event = "translate_skipped_notranslate", talk_id = talk_id.0, "翻訳しない印のトーク——翻訳せずに再生する");
        actions
            .iter_mut()
            .for_each(super::talk_spoken::mark_notranslate);
        return actions;
    }
    if script.is_empty() {
        tracing::trace!(target: "kanade", event = "translate_skipped_empty", talk_id = talk_id.0, "0 文字の台詞——翻訳せずに再生する");
        return actions;
    }
    let Some(source) = replied.source else {
        tracing::error!(target: "kanade", event = "translate_source_missing", talk_id = talk_id.0, "台詞を返した応答の元のイベントが分からない——翻訳せずに再生する");
        return actions;
    };
    if source.id.as_str() == "OnTranslate" {
        tracing::debug!(target: "kanade", event = "translate_skipped_self", talk_id = talk_id.0, "OnTranslate の応答の台詞——再び翻訳せずに再生する");
        return actions;
    }
    tracing::debug!(target: "kanade", event = "translate_begin", talk_id = talk_id.0, source = %source.id, "台詞の再生開始を預けて OnTranslate へ");
    defer(state, talk_id, ScriptSource::Event(source), script, actions)
}

/// 一括を帳簿へ預け、翻訳の行動 1 つに替える（[`capture`] と外からの台本の腕が使う）。
/// Status は預ける時点の状態から導く。
pub(super) fn defer(
    state: &mut State,
    talk_id: TalkId,
    source: ScriptSource,
    script: String,
    actions: Vec<Action>,
) -> Vec<Action> {
    let status = ExecutionStatus::derive(&state.snapshot());
    state.translate = Some(TranslateWait {
        talk_id,
        source: source.clone(),
        deferred: actions,
    });
    vec![Action::Translate(TranslateRequest {
        script,
        source,
        status,
    })]
}

/// `OnTranslate` の生の結果を読む（殻が呼ぶ純粋な関数）。
///
/// `expanded` は展開済みの元の台詞（204・エラー応答・GET では起きない結果で使う）。輸送路の
/// 失敗以外は、出どころの表示（`source`＝イベントの ID か `sstp-send`）つきの `translate_reply` を 1 件残す。輸送路の
/// 失敗の記録は、運行表が結果を受けたときの `translate_failed` が受け持つ（重ねて出さない）。
pub(crate) fn read_reply(
    source: &ScriptSource,
    expanded: String,
    outcome: ShioriOutcome,
) -> ReplyReading {
    match outcome {
        ShioriOutcome::Value(script, level) => {
            let kind = if script.is_empty() {
                "empty"
            } else {
                "replaced"
            };
            tracing::info!(target: "kanade", event = "translate_reply", source = %source, kind, "OnTranslate の台詞を採る");
            ReplyReading::Proceed(script, level)
        }
        ShioriOutcome::NoContent => {
            tracing::info!(target: "kanade", event = "translate_reply", source = %source, kind = "no_content", "OnTranslate は 204——展開済みの元の台詞で進む");
            ReplyReading::Proceed(expanded, SecurityLevel::Local)
        }
        ShioriOutcome::Failed(
            ShioriFailure::Shiori(error) | ShioriFailure::Status { detail: error, .. },
        ) => {
            tracing::warn!(target: "kanade", event = "translate_reply", source = %source, kind = "error_response", error = %error, "OnTranslate がエラー応答——展開済みの元の台詞で進む");
            ReplyReading::Proceed(expanded, SecurityLevel::Local)
        }
        ShioriOutcome::Failed(failure) => ReplyReading::Failed(failure),
        ShioriOutcome::Notified | ShioriOutcome::Unloaded => {
            tracing::warn!(target: "kanade", event = "translate_reply", source = %source, kind = "unexpected", "GET では起きない結果——204 と同じに展開済みの元の台詞で進む");
            ReplyReading::Proceed(expanded, SecurityLevel::Local)
        }
    }
}

/// `route` の `Input::TranslateDone` の腕。
///
/// - `Ok(Translated { script, level })`: 預けた一括の再生の開始の台詞だけを `script` に差し替えて
///   返す。同じ所で出どころを `level` で下げる
///   （上げない）。控え（再生中の台詞・切替の台詞）も書き換える
///   （[`rewrite_notes`]）。
/// - `Err`（輸送路の失敗）: `translate_failed` を残して預けた一括を捨て、既存の故障の遷移へ。
///   切替の送り出しの台詞なら、表示しなかった台詞を次のゴーストへ渡さないよう切替の台詞を空にする。
/// - 帳簿が無い: `translate_done_unexpected` を残して捨てる（構造上は起きない）。
pub(super) fn on_done(
    mut state: State,
    result: TranslateResult,
    config: &crate::msg::KanadeConfig,
) -> (State, Vec<Action>) {
    let Some(TranslateWait {
        talk_id,
        source,
        mut deferred,
    }) = state.translate.take()
    else {
        tracing::warn!(target: "kanade", event = "translate_done_unexpected", ok = result.is_ok(), "帳簿が無いのに翻訳の結果が届いた——捨てる");
        return (state, Vec::new());
    };
    let Translated { script, level } = match result {
        Ok(translated) => translated,
        Err(failure) => {
            tracing::error!(target: "kanade", event = "translate_failed", source = %source, talk_id = talk_id.0, error = %failure, "OnTranslate の輸送路が失敗——預けた一括を捨てて終了系列（Fault）へ");
            if matches!(state.phase, Phase::ChangeTalkWait { talk_id: t, .. } if t == talk_id)
                && let Some(change) = state.change.as_mut()
            {
                change.script = None;
            }
            return super::to_unloading_fault(state, ShioriFault::from_failure(&failure), config);
        }
    };
    let mut changed = false;
    for action in &mut deferred {
        if let Action::StartTalk(start) = action
            && start.talk_id == talk_id
        {
            changed = start.script != script;
            start.script.clone_from(&script);
            let lowered = start.origin.lowered_by(level);
            if lowered.level != start.origin.level {
                tracing::info!(target: "kanade", event = "script_security_lowered", talk_id = talk_id.0, by = "translate", "翻訳の応答の SecurityLevel で台本を外部扱いへ下げる");
            }
            start.origin = lowered;
        }
    }
    rewrite_notes(&mut state, talk_id, script);
    tracing::debug!(target: "kanade", event = "translate_resume", talk_id = talk_id.0, changed, "預けた一括を最終の台詞で返す");
    (state, deferred)
}

/// 控えを `talk_id` の一致で最終の台詞に書き換える（相は腕が決めたまま）。
///
/// - `Steady{talk: Some}`・`BootVersion{talk: Some}` → 再生中の台詞（`OnChoiceTimeout` の Reference0 の源）。
/// - `ChangeTalkWait` → 切替の台詞（停止通知の切替の中身の源）。この相は `OnGhostChanging` の台詞の
///   再生だけを表すので、切替の `OnClose` の台詞（`ChangeCloseTalkWait`）では書き換えない。
fn rewrite_notes(state: &mut State, talk_id: TalkId, script: String) {
    match &mut state.phase {
        Phase::Steady { talk: Some(active) } | Phase::BootVersion { talk: Some(active) }
            if active.talk_id == talk_id =>
        {
            active.script = script;
        }
        Phase::ChangeTalkWait { talk_id: t, .. } if *t == talk_id => {
            if let Some(change) = state.change.as_mut() {
                change.script = Some(script);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "translate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "translate_level_tests.rs"]
mod level_tests;
