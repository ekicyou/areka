//! 運行表の SSTP の入口（外からの台本・外から頼まれたイベント）。
//!
//! 受け付けの判定（[`accepts`]）と外からの台本の腕（[`on_send`]）、外から頼まれたイベントの腕
//! （[`on_notify`]）とその応答の腕（[`on_notify_reply`]）を置く。

use super::host_complete::PostResult;
use super::parallel::{start_if, start_of_mut};
use super::translate::{self, ScriptSource};
use super::wait_queue::Waiting;
use super::{Action, Phase, State, events};
use crate::host_post::{PostOptions, PostTicket};
use crate::msg::{EventId, KanadeConfig, ShioriCall, ShioriOutcome};
use crate::pass_thru::{PassThru, PassThruId};
use crate::request_origin::{RequestOrigin, SenderName};
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use areka_talk::{ScriptOrigin, TalkSender, is_parallel_script};
use events::SourceEvent;

/// SSTP SEND のトークの `ActiveTalk::origin`（記録用）。
pub(crate) const SEND_ORIGIN: &str = "SstpSend";
/// SSTP NOTIFY の応答の `origin`（殻が `EventId::Sstp`・`EventId::PassThru` の往復に載せる固定のラベル）。
pub(crate) const NOTIFY_ORIGIN: &str = "SstpNotify";
/// 起動の挨拶のトークの `ActiveTalk::origin`（`schedule/boot.rs` の `to_baseware_version` もこの定数を置く）。
pub(super) const BOOT_GREETING_ORIGIN: &str = "boot";
/// MCP の `sakurascript` が送る台本の送り手の名。
pub(crate) const SAKURASCRIPT_TOOL: &str = "sakurascript";
/// MCP の `raise_event` が頼むイベントの応答の送り手の名。
pub(crate) const RAISE_EVENT_TOOL: &str = "raise_event";
/// MCP の `query_shiori` が頼むイベントの応答の送り手の名。
pub(crate) const QUERY_SHIORI_TOOL: &str = "query_shiori";

/// 外からの台本・イベントを頼んだ者。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SstpAsk {
    /// 要求と台本の出どころ。
    pub origin: RequestOrigin,
    /// 始めるトークの送り手の名札。
    pub sender: TalkSender,
    pub strict: Option<bool>,
    /// 真なら今のトークを切らずに列へ入れる。
    pub nobreak: bool,
    /// 真なら翻訳に通さない。
    pub notranslate: bool,
    /// 結果の知らせの宛て（`Tag` 付きの post だけ）。
    pub ticket: Option<PostTicket>,
    /// 要求に付ける組。`Some` なら応答の事実も読む（空の組でも `Some`）。
    pub pass_thru: Option<PassThru>,
}

impl SstpAsk {
    /// MCP の `sakurascript` の頼み。
    pub(crate) fn mcp_send(strict: Option<bool>) -> Self {
        Self {
            origin: RequestOrigin::MCP_SEND_TRANSLATE,
            sender: TalkSender::Tool(SAKURASCRIPT_TOOL.into()),
            strict,
            nobreak: false,
            notranslate: false,
            ticket: None,
            pass_thru: None,
        }
    }

    /// MCP の `raise_event` の頼み。
    pub(crate) fn mcp_notify(strict: Option<bool>) -> Self {
        Self {
            origin: RequestOrigin::MCP_NOTIFY,
            sender: TalkSender::Tool(RAISE_EVENT_TOOL.into()),
            strict,
            nobreak: false,
            notranslate: false,
            ticket: None,
            pass_thru: None,
        }
    }

    /// MCP の `query_shiori` の頼み（送り手の名と組のほかは、strict を省いた `raise_event` と同じ）。
    pub(crate) fn mcp_query(pass_thru: PassThru) -> Self {
        Self {
            sender: TalkSender::Tool(QUERY_SHIORI_TOOL.into()),
            pass_thru: Some(pass_thru),
            ..Self::mcp_notify(None)
        }
    }

    /// SHIORI の post の頼み（`Tag` があれば控えを持つ）。
    pub(crate) fn post(options: PostOptions, tag: Option<String>, command: &str) -> Self {
        Self {
            origin: RequestOrigin {
                sender: SenderName::Areka,
                origin: ScriptOrigin::HOST_POST,
            },
            sender: TalkSender::Runner,
            strict: options.strict.then_some(true),
            nobreak: options.nobreak,
            notranslate: options.notranslate,
            ticket: tag.map(|tag| PostTicket {
                command: command.into(),
                tag,
            }),
            pass_thru: None,
        }
    }

    /// 記録に載せる道具の名前（post では空）。
    fn tool(&self) -> &str {
        match &self.sender {
            TalkSender::Tool(name) => name,
            TalkSender::Runner | TalkSender::Ghost(_) => "",
        }
    }
}

/// 受け付けた台本の再生の開始に strict の印を立てる（真のときだけ・翻訳は台本と出どころだけを替える）。
fn mark_strict(start: &mut Action, strict: Option<bool>) {
    if let Some(start) = start_of_mut(start) {
        start.strict = strict == Some(true);
    }
}

/// 受け付けた台本の再生の開始に送り手（MCP の道具・post なら `Runner`）を書く。
fn mark_sender(start: &mut Action, sender: &TalkSender) {
    if let Some(start) = start_of_mut(start) {
        start.meta.sender = sender.clone();
    }
}

/// 普段の状態か: 相が `Steady`・流れているトークが起動の挨拶でない・保留の終了も保留の切替も無い。
///
/// 殻（受け付けの控え）と運行表の腕の両方から呼ぶ純粋な関数で、2 か所の判断が食い違わない。
/// 中断の無効化モード（`no_user_break`）と選択肢の最中は見ない（受け付けた後、主のトークなら置き換える）。
pub(crate) fn accepts(state: &State) -> bool {
    let steady = match &state.phase {
        Phase::Steady { talk } => talk
            .as_ref()
            .is_none_or(|talk| talk.origin != BOOT_GREETING_ORIGIN),
        _ => false,
    };
    steady && state.pending_close.is_none() && state.pending_change.is_none()
}

/// `Input::SstpSend` の腕（MCP の `sakurascript` と SHIORI の post の SEND）。
///
/// パラレルの 1 本でない `nobreak` なら [`queue_send`] へ。受け付けないなら状態を変えず `debug!`（`sstp_not_accepted`）を残し、
/// post なら捨てる（[`drop_post`]）。受け付けたら台本から CR・LF・NUL を取り除き、パラレルの 1 本なら
/// 枠・帳簿・列に触らず、翻訳もせずに strict の印と送り手を書いた開始だけを返す
/// （控えが在れば番号で覚え、結果は流れの終わりで決める）。そうでなければ共通の手で
/// 採番・枠の差し替え（古い番号と選択肢の帳簿を控えへ）をし、再生の開始に strict の印と送り手を書き、
/// 控えが在れば再生中の控えに置き、翻訳へ預ける（0 文字か `notranslate` なら預けずに再生の開始を
/// そのまま返す）。旧トークの後始末は定常の置き換えと同じく dispatcher と
/// [`super::balloon_events::settle`] に任せる。
pub(super) fn on_send(mut state: State, script: String, ask: SstpAsk) -> (State, Vec<Action>) {
    // 改行を取り除いた後の台本で決める（再生の側が読む綴りと同じ）。
    if ask.nobreak && !is_parallel_script(&script.replace(crate::sstp::LINE_BREAKERS, "")) {
        return queue_send(state, script, ask);
    }
    if !accepts(&state) {
        tracing::debug!(target: "kanade", event = "sstp_not_accepted", kind = "send", phase = super::phase_label(&state.phase), "普段の状態でない——外からの台本を受け付けない");
        drop_post(&mut state, ask, "SEND", "not_accepted");
        return (state, Vec::new());
    }
    let script = strip_line_breaks(script);
    let origin = ask.origin.origin;
    let (talk_id, mut start) = start_if(&mut state, script.clone(), origin)
        .unwrap_or_else(|script| super::start_talk(&mut state, SEND_ORIGIN, script, origin));
    let parallel = matches!(start, Action::StartParallel(_));
    mark_strict(&mut start, ask.strict);
    mark_sender(&mut start, &ask.sender);
    tracing::info!(target: "kanade", event = "sstp_send_started", command = "SEND", tagged = ask.ticket.is_some(), talk_id = talk_id.0, strict = ?ask.strict, parallel = parallel.then_some(true), "外からの台本を新しいトークとして始める");
    if parallel {
        if let Some(ticket) = ask.ticket {
            state.completes.parallel.insert(talk_id, ticket);
        }
        return (state, vec![start]);
    }
    if let Some(ticket) = ask.ticket {
        state.completes.playing = Some((talk_id, ticket));
    }
    if ask.notranslate {
        super::talk_spoken::mark_notranslate(&mut start);
    }
    if script.is_empty() || ask.notranslate {
        return (state, vec![start]);
    }
    let actions = translate::defer(
        &mut state,
        talk_id,
        ScriptSource::SstpSend(ask.origin),
        script,
        vec![start],
    );
    (state, actions)
}

/// `nobreak` の台本（パラレルの 1 本は来ない）。生きている相なら受け付けの判定に依らず列の最後へ入れ、そうでなければ捨てる。
fn queue_send(mut state: State, script: String, ask: SstpAsk) -> (State, Vec<Action>) {
    if !super::is_live_phase(&state.phase) {
        drop_post(&mut state, ask, "SEND", "not_live");
        return (state, Vec::new());
    }
    state.waits.push(Waiting {
        script: strip_line_breaks(script),
        label: SEND_ORIGIN,
        origin: ask.origin.origin,
        sender: ask.sender,
        strict: ask.strict == Some(true),
        source: ScriptSource::SstpSend(ask.origin),
        translate: !ask.notranslate,
        command: "SEND",
        tagged: ask.ticket.is_some(),
        ticket: ask.ticket,
    });
    (state, Vec::new())
}

/// 外からの台本の改行が SHIORI への頭書きの行を切らないよう取り除く（SSP と同じ見え方）。
fn strip_line_breaks(script: String) -> String {
    let before = script.chars().count();
    let script = script.replace(crate::sstp::LINE_BREAKERS, "");
    let removed = before - script.chars().count();
    if removed > 0 {
        tracing::info!(target: "kanade", event = "sstp_send_line_breaks_removed", removed, "外からの台本の CR・LF・NUL を取り除いた");
    }
    script
}

/// 再生も送出もせずに捨てた post を記録し、控えが在れば 204 を完了の控えへ入れる（MCP の頼みは何もしない）。
fn drop_post(state: &mut State, ask: SstpAsk, command: &'static str, reason: &'static str) {
    if ask.origin.sender != SenderName::Areka {
        return;
    }
    tracing::info!(target: "kanade", event = "host_post_dropped", reason, command, tagged = ask.ticket.is_some(), phase = super::phase_label(&state.phase), "SHIORI の post を再生も送出もせずに捨てた");
    if let Some(ticket) = ask.ticket {
        state.completes.decide(ticket, PostResult::Dropped);
    }
}

/// `Input::PostInvalid` の腕。400 を完了の控えへ入れるだけ。
pub(super) fn on_post_invalid(mut state: State, ticket: PostTicket) -> (State, Vec<Action>) {
    state.completes.decide(ticket, PostResult::Invalid);
    (state, Vec::new())
}

/// 任意の名前の GET の応答待ちの控え（[`State::sstp_notify`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotifyStage {
    pub ask: SstpAsk,
    /// 送った GET（`nobreak` の応答の台本を列から始める時の翻訳の出どころ）。
    pub source: SourceEvent,
}

/// `Input::SstpNotify` の腕。受け付けないなら `debug!`（`sstp_not_accepted`）を残して空の一括
/// （post なら捨てたことを記録し、控えが在れば 204）。
///
/// 名前か Reference が [`crate::sstp::validate_notify`] を破っていれば（呼び手の不具合）送らずに
/// `warn!`（`sstp_notify_invalid`）を 1 件残して空の一括を返す（送出の檻で `Failed(Internal)` に
/// なりゴーストが倒れる道へ入れない・控えが在れば 400）。受け付けたら応答待ちの控えを置いて任意の名前の
/// GET を 1 つ返す（`nobreak` でも送出は待たせない）。組は頼みから取り出して GET へ移す。
pub(super) fn on_notify(
    mut state: State,
    event: String,
    references: Vec<String>,
    mut ask: SstpAsk,
) -> (State, Vec<Action>) {
    if !accepts(&state) {
        tracing::debug!(target: "kanade", event = "sstp_not_accepted", kind = "notify", phase = super::phase_label(&state.phase), "普段の状態でない——外から頼まれたイベントを受け付けない");
        drop_post(&mut state, ask, "NOTIFY", "not_accepted");
        return (state, Vec::new());
    }
    if let Err(error) = crate::sstp::validate_notify(&event, &references) {
        tracing::warn!(target: "kanade", event = "sstp_notify_invalid", command = "NOTIFY", tagged = ask.ticket.is_some(), error = ?error, name = ?event, reference_count = references.len(), "外から頼まれたイベントの名前か Reference が検査を破っている——送らない");
        if let Some(ticket) = ask.ticket {
            state.completes.decide(ticket, PostResult::Invalid);
        }
        return (state, Vec::new());
    }
    let pass_thru = ask.pass_thru.take();
    let pair_count = pass_thru.as_ref().map_or(0, |p| p.headers().len());
    tracing::debug!(target: "kanade", event = "sstp_notify_sent", command = "NOTIFY", tool = ask.tool(), pass_thru = pair_count, tagged = ask.ticket.is_some(), name = %event, reference_count = references.len(), "外から頼まれたイベントを送る");
    let origin = ask.origin.clone();
    let snapshot = state.snapshot();
    let call = match pass_thru {
        None => events::sstp_notify(event, references, origin, &snapshot),
        Some(pass_thru) => carrying_get(event, references, origin, pass_thru, &snapshot),
    };
    let ShioriCall::Get { id, references, .. } = &call else {
        unreachable!("外から頼まれたイベントは GET で組む")
    };
    let source = SourceEvent {
        id: id.clone(),
        references: references.clone(),
    };
    state.sstp_notify = Some(NotifyStage { ask, source });
    (state, vec![Action::ShioriRequest(call)])
}

/// 組つきの GET（`EventId::PassThru`・組のほかは [`events::sstp_notify`] と同じ）。
fn carrying_get(
    name: String,
    references: Vec<String>,
    origin: RequestOrigin,
    pass_thru: PassThru,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::PassThru(PassThruId {
            name,
            origin,
            pass_thru,
        }),
        references,
        status: ExecutionStatus::derive(snapshot),
    }
}

/// 応答待ちの控えが在るときの `Input::ShioriReply` の腕（`route` が `on_shiori_reply` より先に呼ぶ）。
///
/// 控えを必ず取り出し、控えが在れば結果を決める（輸送路の失敗は 500・ほかは答えたとして 200）。
/// 相が `Steady` で空でない（空白だけも含む・[`super::has_script`]）台本なら、`nobreak` は出どころを応答の
/// レベルで下げて列の最後へ入れ、そうでなければ [`on_send`] と同じ採番と枠の差し替えで新しいトークを始め
/// （`origin = NOTIFY_ORIGIN`）、再生の開始に strict の印と送り手を書く。翻訳は `step` の出口の規則が
/// 元のイベント（`EventId::Sstp`・`EventId::PassThru`）の出どころで預ける（`notranslate` なら翻訳しない印を置く）。
/// パラレルの 1 本は `nobreak` でも列へ入れず、枠・帳簿に触らない開始にする（翻訳もしない）。空・204
/// （エラー応答は殻が 204 に写す）は何もせず今のトークを残す。それ以外（失敗など）は
/// `on_shiori_reply` へ渡す。
pub(super) fn on_notify_reply(
    mut state: State,
    outcome: ShioriOutcome,
    origin: &'static str,
    config: &KanadeConfig,
) -> (State, Vec<Action>) {
    let Some(NotifyStage { ask, source }) = state.sstp_notify.take() else {
        return super::on_shiori_reply(state, outcome, origin, config);
    };
    if let Some(ticket) = ask.ticket.clone() {
        let result = match outcome {
            ShioriOutcome::Failed(_) => PostResult::Failed,
            _ => PostResult::Answered,
        };
        state.completes.decide(ticket, result);
    }
    if !matches!(state.phase, Phase::Steady { .. }) {
        return super::on_shiori_reply(state, outcome, origin, config);
    }
    match outcome {
        ShioriOutcome::Value(script, level)
            if super::has_script(&script) && ask.nobreak && !is_parallel_script(&script) =>
        {
            state.waits.push(Waiting {
                script,
                label: NOTIFY_ORIGIN,
                origin: super::talk_origin::lowered_for_queue(ask.origin.origin, level),
                sender: ask.sender,
                strict: ask.strict == Some(true),
                source: ScriptSource::Event(source),
                translate: !ask.notranslate,
                command: "NOTIFY",
                tagged: ask.ticket.is_some(),
                ticket: None,
            });
            (state, Vec::new())
        }
        ShioriOutcome::Value(script, _) if super::has_script(&script) => {
            let origin = ask.origin.origin;
            let (talk_id, mut start) =
                start_if(&mut state, script, origin).unwrap_or_else(|script| {
                    super::start_talk(&mut state, NOTIFY_ORIGIN, script, origin)
                });
            let parallel = matches!(start, Action::StartParallel(_));
            mark_strict(&mut start, ask.strict);
            mark_sender(&mut start, &ask.sender);
            tracing::info!(target: "kanade", event = "sstp_notify_talk", command = "NOTIFY", tool = ask.tool(), tagged = ask.ticket.is_some(), talk_id = talk_id.0, strict = ?ask.strict, parallel = parallel.then_some(true), "外から頼まれたイベントの台本を新しいトークとして始める");
            if ask.notranslate {
                state.completes.no_translate = Some(talk_id);
            }
            (state, vec![start])
        }
        ShioriOutcome::Value(_, _) | ShioriOutcome::NoContent => {
            tracing::debug!(target: "kanade", event = "sstp_notify_no_script", "外から頼まれたイベントは台本を返さなかった——今のトークを続ける");
            (state, Vec::new())
        }
        outcome => super::on_shiori_reply(state, outcome, origin, config),
    }
}

#[cfg(test)]
#[path = "sstp_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sstp_notify_tests.rs"]
mod notify_tests;

#[cfg(test)]
#[path = "sstp_post_tests.rs"]
mod post_tests;

#[cfg(test)]
#[path = "sstp_notify_post_tests.rs"]
mod notify_post_tests;

#[cfg(test)]
#[path = "sstp_origin_invariant_tests.rs"]
mod origin_invariant_tests;

#[cfg(test)]
#[path = "sstp_parallel_tests.rs"]
mod parallel_tests;
