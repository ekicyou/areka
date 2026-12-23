//! ランタイム層: kanade アクターシェル（`src/actor.rs`）。
//!
//! [`spawn_kanade`] は運行状態機械（[`crate::schedule`]）を独立スレッドで駆動する
//! アクターシェルである。受領した [`KanadeMsg`] を [`Input`](crate::schedule::Input) へ
//! 写像して [`step`](crate::schedule::step) を呼び、返った [`Action`](crate::schedule::Action)
//! を実行する（SHIORI 往復・再生起動要求送出・停止）。SHIORI 呼出は handler 内で
//! oneshot 往復（`reply_channel`）を閉じ、結果を `Input::ShioriReply` として即座に状態機械へ
//! 再投入する（同時進行 ≤ 1）。
//!
//! # 駆動モデル（同期往復ループ・execute-batch/reinject-last）
//! `step` が返す Action バッチを**先頭から順に全て実行**し、その中で発生した SHIORI 往復の
//! **最後の応答**のみを `Input::ShioriReply` として再投入して `step` を再度呼ぶ（Actions が
//! 尽きるまで反復）。通常バッチは shiori Action を高々 1 本しか含まないため in-flight ≤ 1 が
//! 保たれる。唯一の例外は `ForceQuit` の `[OnClose NOTIFY, Unload]`（best-effort）で、
//! 「バッチ全実行→最後（Unload）の応答のみ再投入」により OnClose 一報→Unload→StopSelf の
//! 正しい順序が成立する（先頭 NOTIFY の応答を即再投入すると Unloading{Forced} が unload 完了と
//! 誤認し実 Unload を飛ばす）。
//!
//! # 停止・切断
//! `KanadeMsg::Close` は step を経ず即時 Break（停止規約）。`Action::StopSelf` は shiori へ
//! `ShioriMsg::Close` を送り Break。全 `Sender<KanadeMsg>` drop（結線側・sakura の切断）で inbox が
//! 切断され受信ループが正常終了する——本体は自身の inbox Sender を保持しない構造でこれを担保する。
//!
//! # 失敗経路のログ規律
//! SHIORI 送出失敗・応答 oneshot 切断は `error!` の上で `ShioriOutcome::Failed(Ipc)` へ写像し
//! 再投入する（→ Unloading{Fault}・宙吊りなし）。talk 指示（[`TalkCommand`]）の送出失敗は
//! `error!` の上で運行を継続する（当該指示は不成立・TalkDone は来ない）。
//! 沈黙の失敗経路は存在しない。

use std::convert::Infallible;
use std::ops::ControlFlow;
use std::sync::mpsc::Sender;

use areka_actor::{ActorHandle, ReplySender, reply_channel, run_inbox, spawn_actor};

use crate::actor_sstp::{FirstReply, Folded, SstpReply, first_reply_of};
use crate::actor_stop::{StopTerm, notify_stop, send_notice, stop_term};
use crate::change::{KanadeNotice, RaiseOutcome, TalkGap};
use crate::msg::{
    EventId, KanadeConfig, KanadeMsg, ShioriCall, ShioriFailure, ShioriMsg, ShioriOutcome,
};
use crate::online::OnlineCounter;
use crate::schedule::resources::ResourceSink;
use crate::schedule::translate::TranslateResult;
use crate::schedule::{Action, Input, State, step};
use crate::shiori::ShioriProbe;
use crate::shiori::real::ABSENT_REFERENCE;
use crate::talk::TalkCommand;
use crate::translate::TranslateSeams;

/// kanade アクターを起動する（areka-actor 規約: スレッド名 "kanade"）。
///
/// inbox の送信端（[`Sender<KanadeMsg>`]）と [`ActorHandle`] を返す。body は独立スレッド上で
/// [`State::initial`] から運行状態機械を駆動する。`shiori`／`sakura` は**送出先**の送信端であり
/// （body が保持するのは outbound のみ・自身の inbox Sender は保持しない）、これらと結線側が
/// 全て drop されると inbox が切断され body は正常終了する。
///
/// # talk 再生系への送出口
/// `sakura` は [`TalkCommand`]（`Start` / `ResolveChoice` / `CancelChoice`）の単一チャンネルである。
/// 起動系と選択解決系を別チャンネルへ分けないことが順序保存の契約であり（`areka-talk` の
/// [`TalkCommand`] doc の前提）、kanade が投函した順序が relay ＋ dispatcher 単一 inbox を
/// 経て FIFO で下流へ届く。選択待ちの解決を再生層の正規入力経路で行う（kanade 側にバリア状態・
/// 再生状態を持たない）という性質は、この単一送出口によって構造的に成立する。
///
/// # 運用規約（デッドロック注意）
/// 停止は `KanadeMsg::Close` 送信・`Action::StopSelf`（終了系列完了）・全 `Sender<KanadeMsg>` drop の
/// いずれかで駆動する。`Sender<KanadeMsg>` を握ったまま停止も送らずに [`ActorHandle::join`] すると
/// body は受信待ちのままデッドロックし得る（結線側は drop→join 順を厳守すること）。
///
/// # リソース照会シンク
/// `resource_sink` は boot 系列の username prefetch（OnInitialize 後・OnFirstBoot 前）が受け取る
/// [`ResourceOutcome`](crate::schedule::resources::ResourceOutcome) を**同期的に**受ける注入クロージャ
/// （kanade は sylphya へ依存しない疎結合シーム）。sink が返るまで boot は次段へ進まない。結果を使わない
/// 構成（既存テスト等）では no-op sink（`Box::new(|_, _| {})`）を渡す。
pub fn spawn_kanade(
    config: KanadeConfig,
    shiori: Sender<ShioriMsg>,
    sakura: Sender<TalkCommand>,
    resource_sink: ResourceSink,
) -> (Sender<KanadeMsg>, ActorHandle) {
    spawn_kanade_with_stop_sink(config, shiori, sakura, resource_sink, None)
}

/// 停止通知の投函端つきで kanade アクターを起動する。
///
/// 引数は [`spawn_kanade`] と同一で、末尾に `stop_sink` が 1 つ増えるだけの派生である
/// （[`spawn_kanade`] は `None` を渡す薄い包み）。
///
/// `stop_sink` は運行の通知（[`KanadeNotice`]）の送出端である。`Some` なら、[`Action::StopSelf`]
/// の実行点で [`KanadeNotice::Stopped`]`(`[`KanadeStopped`](crate::msg::KanadeStopped)`{ cause, handoff })` を**ちょうど 1 度**
/// 送る。受信端が既に落ちていても `warn!`（`event="stop_notify_failed"`）を残して停止は完走する
/// （panic しない・log-first）。運行表の「通知を送る」（[`Action::Notice`]）もこの送出端へ流す。
/// `None` なら通知は一切出ない（従来どおり）。
///
/// # 誰が受けるのか
///
/// 本番は UI スレッドの毎フレーム結線（`areka_runtime::frame`）が受信端を持ち、通知 1 件で
/// 全ゴースト窓を閉じる。ゴーストの終了挨拶が終わってから窓が消えるという順序は、この通知が
/// **終了系列の完了後**に出ることで成立する。
///
/// 翻訳の口は素通し（[`TranslateSeams::passthrough`]）を渡す（[`spawn_kanade_translating`] の薄い包み）。
pub fn spawn_kanade_with_stop_sink(
    config: KanadeConfig,
    shiori: Sender<ShioriMsg>,
    sakura: Sender<TalkCommand>,
    resource_sink: ResourceSink,
    stop_sink: Option<Sender<KanadeNotice>>,
) -> (Sender<KanadeMsg>, ActorHandle) {
    spawn_kanade_translating(
        config,
        shiori,
        sakura,
        resource_sink,
        stop_sink,
        TranslateSeams::passthrough(),
        ShioriProbe::default(),
    )
}

/// 翻訳の口つきで kanade アクターを起動する（[`spawn_kanade_with_stop_sink`] の引数に `seams` を
/// 足した派生）。`seams` の展開と MAKOTO の口は、翻訳の依頼（`OnTranslate`）を実行するたびに
/// kanade のスレッドで同期に呼ぶ（返るまで運行は進まない）。
///
/// `liveness` は shiori のアクターが手伝いの死を書く置き場。失敗の返事を運行表へ入れ直す直前にだけ読む。
pub fn spawn_kanade_translating(
    config: KanadeConfig,
    shiori: Sender<ShioriMsg>,
    sakura: Sender<TalkCommand>,
    resource_sink: ResourceSink,
    stop_sink: Option<Sender<KanadeNotice>>,
    seams: TranslateSeams,
    liveness: ShioriProbe,
) -> (Sender<KanadeMsg>, ActorHandle) {
    spawn_actor("kanade", move |rx| {
        let mut state = State::initial();
        // 台詞の切れ目の口の返信端。結果が出るまでメッセージをまたいで 1 本だけ持つ。
        let mut gap_reply: Option<ReplySender<TalkGap>> = None;
        run_inbox::<KanadeMsg, Infallible>(rx, move |msg| {
            let mut raise_reply: Option<(ReplySender<RaiseOutcome>, String, bool)> = None;
            let mut sstp_reply: Option<SstpReply> = None;
            let mut other_reply = None;
            let mut move_done = None;
            // 通信中の数はどのメッセージの処理よりも先に写す（新しい kanade も Boot の前に読む）。
            sync_online(config.online, &mut state);
            let input = match msg {
                KanadeMsg::Close => {
                    tracing::info!(target: "kanade", event = "close", "停止指示（Close）を受領——即時停止");
                    return Ok(ControlFlow::Break(()));
                }
                // リソース照会は step を経ずその場で答える（`drive_translating` の「最後の応答だけ再投入」に
                // 乗らない・運行状態は読むだけ）。
                KanadeMsg::ResourceQuery { ids, reply } => {
                    crate::actor_resources::answer(&state, &shiori, ids, reply);
                    return Ok(ControlFlow::Continue(()));
                }
                KanadeMsg::StatusQuery { reply } => {
                    crate::status_query::answer(&state, reply);
                    return Ok(ControlFlow::Continue(()));
                }
                KanadeMsg::Boot => Input::Boot,
                KanadeMsg::Tick { now } => Input::Tick { now },
                KanadeMsg::ChoiceTimeoutDue { now } => Input::ChoiceTimeoutDue { now },
                KanadeMsg::TalkDone(td) => Input::TalkDone(td),
                KanadeMsg::ParallelDone(done) => Input::ParallelDone(done),
                KanadeMsg::CloseRequest { reason } => Input::CloseRequest { reason },
                KanadeMsg::ForceQuit { reason } => Input::ForceQuit { reason },
                KanadeMsg::ShioriDown { kind, reason } => Input::ShioriDown { kind, reason },
                KanadeMsg::Mouse(m) => Input::Mouse(m),
                // 選択系 2 入力（additive）。境界型をそのまま状態機械の入力へ写す
                // （シェルは判断しない——受領検証・帳簿確立は schedule 層の責務）。
                KanadeMsg::Choice(c) => Input::Choice(c),
                KanadeMsg::Anchor(a) => Input::Anchor(a),
                KanadeMsg::ChoiceWaiting {
                    talk_id,
                    choice_ids,
                    display_end,
                    timeout_directive,
                } => Input::ChoiceWaiting {
                    talk_id,
                    choice_ids,
                    display_end,
                    timeout_directive,
                },
                KanadeMsg::UserBreak { scope, talk_id } => Input::UserBreak { scope, talk_id },
                KanadeMsg::ChangeGhost(req) => Input::ChangeGhost(req),
                KanadeMsg::RaiseEvent {
                    id,
                    references,
                    method,
                    reply,
                } => {
                    raise_reply = reply.map(|tx| {
                        let allowed = crate::schedule::events::allowed_static(&id).is_some();
                        (tx, id.clone(), allowed)
                    });
                    Input::RaiseEvent {
                        id,
                        references,
                        method,
                    }
                }
                KanadeMsg::AwaitTalkGap { raise, reply } => {
                    hold_gap_reply(&mut gap_reply, reply);
                    Input::AwaitTalkGap { raise }
                }
                KanadeMsg::ExecutionState(update) => Input::ExecutionState(update),
                KanadeMsg::BalloonTimeout { talk_id } => Input::BalloonTimeout { talk_id },
                KanadeMsg::SstpSend {
                    script,
                    strict,
                    reply,
                } => {
                    let accepted = crate::schedule::sstp::accepts(&state);
                    sstp_reply = Some(SstpReply::Send { reply, accepted });
                    Input::SstpSend {
                        script,
                        ask: crate::schedule::sstp::SstpAsk::mcp_send(strict),
                    }
                }
                KanadeMsg::SstpNotify {
                    event,
                    references,
                    strict,
                    reply,
                } => {
                    let accepted = crate::actor_sstp::notify_accepted(&state, &event, &references);
                    sstp_reply = Some(SstpReply::Notify { reply, accepted });
                    Input::SstpNotify {
                        event,
                        references,
                        ask: crate::schedule::sstp::SstpAsk::mcp_notify(strict),
                    }
                }
                KanadeMsg::HostPost(post) => crate::actor_host_post::input_of(post),
                KanadeMsg::PropertyEvent { id, references } => {
                    Input::PropertyEvent { id, references }
                }
                KanadeMsg::ScriptRaise(raise) => Input::ScriptRaise(raise),
                KanadeMsg::OtherGhostEvent(event) => {
                    let (input, pending) = crate::actor_other_ghost::input_of(event);
                    other_reply = pending;
                    input
                }
                KanadeMsg::MoveFinished(finished) => {
                    let (input, done) = crate::actor_move_complete::input_of(finished);
                    move_done = Some(done);
                    input
                }
            };
            let wants_first = raise_reply.is_some()
                || sstp_reply.is_some()
                || other_reply.is_some()
                || move_done.is_some();
            let (flow, first_reply) = drive_translating(
                &mut state,
                input,
                &config,
                &shiori,
                &sakura,
                &resource_sink,
                stop_sink.as_ref(),
                &seams,
                &liveness,
                wants_first,
            );
            // 返事はこの依頼の処理（応答を入れ直して動作を実行し終えるまで）が済んだ後に 1 回だけ送る。
            // 往復が無かったのは、許可表に無い名前か、定常以外・終了や切替の保留中の依頼（どれも運行表が捨てた）。
            if let Some((tx, id, allowed)) = raise_reply {
                let outcome = match (allowed, &first_reply) {
                    (false, _) => RaiseOutcome::NotAllowed,
                    (true, None) => RaiseOutcome::NotSteady,
                    (true, Some(first)) => first.raise_outcome(),
                };
                send_raise_reply(tx, &id, outcome);
            }
            if let Some(done) = move_done {
                crate::actor_move_complete::finish(done, first_reply.as_ref());
            }
            if let Some(pending) = other_reply {
                crate::actor_other_ghost::answer(pending, first_reply.as_ref());
            }
            if let Some(pending) = sstp_reply {
                crate::actor_sstp::answer(pending, matches!(flow, Drive::Stop), first_reply);
            }
            // 台詞の切れ目の結果は、決まった依頼の処理の後に 1 回だけ送る（停止の直前でも送る）。
            if let Some(outcome) = crate::schedule::talk_gap::take_outcome(&mut state) {
                send_gap_reply(gap_reply.take(), outcome);
            }
            match flow {
                Drive::Continue => Ok(ControlFlow::Continue(())),
                Drive::Stop => Ok(ControlFlow::Break(())),
            }
        });
    })
}

/// 1 メッセージ分の駆動結果（継続 or 停止）。
enum Drive {
    Continue,
    Stop,
}

/// 翻訳の口を素通しにした [`drive_translating`]（既存の殻のテストの入口）。
#[cfg(test)]
fn drive(
    state: &mut State,
    input: Input,
    config: &KanadeConfig,
    shiori: &Sender<ShioriMsg>,
    sakura: &Sender<TalkCommand>,
    resource_sink: &ResourceSink,
    stop_sink: Option<&Sender<KanadeNotice>>,
) -> (Drive, Option<RaiseOutcome>) {
    let seams = TranslateSeams::passthrough();
    let (flow, first) = drive_translating(
        state,
        input,
        config,
        shiori,
        sakura,
        resource_sink,
        stop_sink,
        &seams,
        &ShioriProbe::default(),
        true,
    );
    (flow, first.map(|f| f.raise_outcome()))
}

/// 同期往復ループ: `step` の Action バッチを全実行し、最後の往復の結果のみを再投入して
/// Actions が尽きるまで反復する（execute-batch/reinject-last）。入れ直すものが SHIORI の応答なら
/// `Input::ShioriReply`、翻訳の結果なら `Input::TranslateDone` を入れる。
///
/// 戻り値の 2 つ目は、最初の一括の往復の結果を [`FirstReply`] へ写したもの（往復が無いか
/// `wants_first` が偽なら `None`）。汎用の通知の入口と SSTP の入口の返事の材料。
#[allow(clippy::too_many_arguments)]
fn drive_translating(
    state: &mut State,
    input: Input,
    config: &KanadeConfig,
    shiori: &Sender<ShioriMsg>,
    sakura: &Sender<TalkCommand>,
    resource_sink: &ResourceSink,
    stop_sink: Option<&Sender<KanadeNotice>>,
    seams: &TranslateSeams,
    liveness: &ShioriProbe,
    wants_first: bool,
) -> (Drive, Option<FirstReply>) {
    // 終了原因の受け渡し: [`Action::StopSelf`] は必ず `Unloading{cause}` からの遷移で
    // 生まれる（発行点は `schedule::unloading_reply` の 1 箇所だけで、そこへ入れるのは
    // `Phase::Unloading` の先行アームだけ）。その遷移で `Phase` は `Stopped` へ書き換わり原因が
    // 消えるため、**step へ渡す直前**の運行状態から原因を控えておき、StopSelf の実行点で通知へ載せる。
    // 切替の中身（帳簿の `change`）も同じ時点で控える（原因と中身が別の時点の状態を指さない）。
    let mut term = stop_term(state);
    let (mut st, mut actions) = step(std::mem::replace(state, State::initial()), input, config);
    let mut first_batch = true;
    let mut first_reply = None;
    loop {
        let BatchResult {
            last_reply,
            folded,
            translated,
            stop,
        } = execute_batch(
            &st,
            actions,
            shiori,
            sakura,
            resource_sink,
            stop_sink,
            term,
            seams,
            config.choice_wake.as_ref(),
            config.boot_record.as_ref(),
            &config.ghost_name,
        );
        // `ShioriOutcome` は複製できないので、入れ直す前に参照から写す。
        if std::mem::take(&mut first_batch) && wants_first {
            first_reply = last_reply
                .as_ref()
                .map(|(outcome, _)| first_reply_of(outcome, folded));
        }
        if stop {
            *state = st;
            return (Drive::Stop, first_reply);
        }
        let input = match (last_reply, translated) {
            (Some((outcome, origin)), _) => Input::ShioriReply { outcome, origin },
            (None, Some(result)) => Input::TranslateDone(result),
            (None, None) => {
                *state = st;
                return (Drive::Continue, first_reply);
            }
        };
        // 受信箱の初めに写すと、まだ読まれていない ShioriDown より先に死を知り、後から読む終了の要求を閉鎖に数えてしまう。
        if matches!(
            input,
            Input::ShioriReply {
                outcome: ShioriOutcome::Failed(_),
                ..
            } | Input::TranslateDone(Err(_))
        ) {
            st.helper_gone |= liveness.helper_exited();
        }
        term = stop_term(&st);
        let (s, a) = step(st, input, config);
        st = s;
        actions = a;
    }
}

/// 通信中の数を読み、運行状態の写しと違えば写す（運行表はグローバルを読まない・殻の 1 か所）。
fn sync_online(online: &OnlineCounter, state: &mut State) {
    let online = online.is_online();
    if state.external.online != online {
        tracing::debug!(target: "kanade", event = "online_changed", online, "通信中の写しを更新");
        state.external.online = online;
    }
}

/// 汎用の通知の入口の返事を返信端へ送る。受け手が居なくても運行は続ける（`debug!` を 1 件）。
fn send_raise_reply(reply: ReplySender<RaiseOutcome>, id: &str, outcome: RaiseOutcome) {
    if reply.send(outcome).is_err() {
        tracing::debug!(
            target: "kanade",
            event = "raise_reply_dropped",
            id,
            outcome = ?outcome,
            "イベントの結果の受け手が居ない——返事は捨てて運行を続ける"
        );
    }
}

/// 台詞の切れ目の口の返信端を控える。見張りは高々 1 つなので、控えが在れば古い方を捨て
/// （受け手には `ReplyError::Dropped` が見える）、`warn!` を 1 件残す。
fn hold_gap_reply(slot: &mut Option<ReplySender<TalkGap>>, reply: ReplySender<TalkGap>) {
    if slot.replace(reply).is_some() {
        tracing::warn!(
            target: "kanade",
            event = "talk_gap_replaced",
            "見張りの最中に次の切れ目の依頼を受けた——古い返信端を捨てて新しい依頼を見張る"
        );
    }
}

/// 台詞の切れ目の結果を返信端へ送る。受け手が居なくても運行は続ける（`debug!` を 1 件）。
///
/// 返信端が無いのは、見張りを始めるのが返信端つきの依頼だけなので起きない想定である
/// （起きたら `warn!` を残して結果を捨てる）。
fn send_gap_reply(reply: Option<ReplySender<TalkGap>>, outcome: TalkGap) {
    let Some(reply) = reply else {
        tracing::warn!(
            target: "kanade",
            event = "talk_gap_no_reply",
            outcome = ?outcome,
            "切れ目の結果が出たが返信端が無い——結果を捨てる"
        );
        return;
    };
    if let Err(unsent) = reply.send(outcome) {
        tracing::debug!(
            target: "kanade",
            event = "talk_gap_reply_dropped",
            outcome = ?unsent,
            "切れ目の結果の受け手が居ない——結果は捨てて運行を続ける"
        );
    }
}

/// Action バッチ 1 回分の実行結果（[`drive_translating`] の反復条件）。
struct BatchResult {
    /// バッチ中で最後に発生した SHIORI 往復の応答と、その応答が由来する呼出イベント ID
    /// （origin）。`None` はバッチに SHIORI 往復が無かったこと（＝再投入しない）を表す。
    last_reply: Option<(ShioriOutcome, &'static str)>,
    /// `last_reply` の往復で送出点がエラー応答を畳んだ印（[`round_trip_folding`]）。
    folded: Option<Folded>,
    /// バッチの最後の往復が翻訳の依頼（[`Action::Translate`]）だったときの結果。`last_reply` とは
    /// 同時に `Some` にならない（後に実行した往復の方だけを残す）。
    translated: Option<TranslateResult>,
    /// [`Action::StopSelf`] を実行した（以降の Action は実行しない・呼び手は停止する）。
    stop: bool,
}

/// Action バッチを**先頭から順に全て実行**する（execute-batch/reinject-last の execute 側）。
///
/// [`drive_translating`] の反復本体から切り出してあるのは、[`Action`] → [`TalkCommand`] 写像を発行点
/// （選択調停・タイムアウト解除）と切り離して実行で檻に入れられるようにするためである。
///
/// # talk 指示 3 形の写像
/// [`Action::StartTalk`]／[`Action::ResolveChoice`]／[`Action::CancelChoice`] はそれぞれ
/// [`TalkCommand::Start`]／[`TalkCommand::ResolveChoice`]／[`TalkCommand::CancelChoice`] へ
/// **そのまま包んで**同一チャンネルへ送出する（値の解釈・書き換えをしない）。起動系と解決系を
/// 別チャンネルへ分けないことが順序保存の契約であり、状態機械が 1 バッチで並べた順序が
/// そのまま下流で観測される。送出失敗は [`send_talk_command`] が `error!` を残し**運行は継続**
/// する——バッチも中断しない（選択・再生の失敗でゴーストを終了させない）。
///
/// # 停止通知
/// `stop_sink` が `Some` のとき、[`Action::StopSelf`] の実行点で [`KanadeNotice::Stopped`] を
/// 1 度だけ送る。[`Action::Notice`] はそのままの値で同じ送出端へ流す（[`send_notice`]）。
/// `term` は呼び手（[`drive_translating`]）が step へ渡す直前の運行状態から控えた（原因, 切替の中身, 閉じるきっかけの台本）である。
///
/// [`Action::Translate`] は `actor_translate::run_translate` で実行し、その結果をこのバッチの
/// 「入れ直すもの」にする。
#[allow(clippy::too_many_arguments)]
fn execute_batch(
    state: &State,
    actions: Vec<Action>,
    shiori: &Sender<ShioriMsg>,
    sakura: &Sender<TalkCommand>,
    resource_sink: &ResourceSink,
    stop_sink: Option<&Sender<KanadeNotice>>,
    term: StopTerm,
    seams: &TranslateSeams,
    choice_wake: Option<&Sender<dola::TimePoint>>,
    boot_record: Option<&crate::msg::BootRecordSink>,
    ghost: &str,
) -> BatchResult {
    let mut last_reply: Option<(ShioriOutcome, &'static str)> = None;
    let mut folded: Option<Folded> = None;
    let mut translated: Option<TranslateResult> = None;
    for action in actions {
        match action {
            Action::StartTalk(start) => {
                send_talk_command(sakura, TalkCommand::Start(start));
            }
            Action::ResolveChoice { talk_id, id } => {
                send_talk_command(sakura, TalkCommand::ResolveChoice { talk_id, id });
            }
            Action::CancelChoice { talk_id } => {
                send_talk_command(sakura, TalkCommand::CancelChoice { talk_id });
            }
            // 起こしの線が無い構成・送れなかったときは毎秒の Tick が期限を拾う（失敗ではない）。
            Action::ArmChoiceWake(at) => {
                if let Some(wake) = choice_wake
                    && wake.send(at).is_err()
                {
                    tracing::warn!(target: "kanade", event = "choice_wake_send_failed", at = %at, "起こしの頼みを送れない——期限は毎秒の Tick が拾う");
                }
            }
            Action::ShioriRequest(call) => {
                // 送出前に call のイベント ID を控える（round_trip_request が call を消費するため）。
                // origin は `&'static str` 契約を維持する: スケジューラ起源は固定 ID を
                // そのまま転記し、選択起源（任意名・`&'static` にできない）は固定ラベル
                // `"OnChoiceEvent"` を載せる（ログ／防御用。選択応答のルーティングは帳簿照合が正）。
                let origin = match &call {
                    ShioriCall::Get { id, .. } | ShioriCall::Notify { id, .. } => match id {
                        EventId::Static(s) => *s,
                        EventId::Choice(_) => "OnChoiceEvent",
                        EventId::Sstp(..) => crate::schedule::sstp::NOTIFY_ORIGIN,
                        EventId::Translate(_) => "OnTranslate",
                        EventId::Property(_) => crate::schedule::events::PROPERTY_EVENT_ORIGIN,
                        EventId::ScriptRaise(..) => {
                            crate::schedule::script_raise::SCRIPT_RAISE_ORIGIN
                        }
                        EventId::HostComplete(_) => crate::host_post::COMPLETE_EVENT,
                        EventId::NumberedResource(numbered) => numbered.origin(),
                        EventId::OtherGhost(_) => crate::schedule::other_ghost::OTHER_GHOST_ORIGIN,
                        EventId::MoveComplete(_) => {
                            crate::schedule::move_complete::MOVE_COMPLETE_ORIGIN
                        }
                    },
                };
                let (outcome, fold) = round_trip_folding(shiori, call);
                last_reply = Some((outcome, origin));
                folded = fold;
                translated = None;
            }
            Action::Translate(request) => {
                translated = Some(crate::actor_translate::run_translate(
                    request, shiori, seams,
                ));
                last_reply = None;
                folded = None;
            }
            Action::ResourceOutcome { id, outcome } => {
                // リソース照会結果を注入クロージャへ**同期的に**渡す（返るまで次段へ進まない）。
                // 副作用は sink 内部（ghost の publish＋barrier）——talk は生成しない（Invariant）。
                // last_reply は変えない（SHIORI 往復ではないため再投入対象にならない）。
                resource_sink(id, outcome);
            }
            Action::BootDefaultPositions => {
                let values = crate::actor_resources::boot_default_positions(
                    shiori,
                    &state.snapshot_without_talk(),
                );
                send_notice(stop_sink, KanadeNotice::DefaultPositions { values });
            }
            Action::ShioriUnload => {
                // unload には出所イベントが無いため "Unload" を転記する（Unloading 応答は
                // origin を参照しないが、契約上必ず値を持たせる）。
                last_reply = Some((round_trip_unload(shiori), "Unload"));
                folded = None;
                translated = None;
            }
            Action::Notice(notice) => send_notice(stop_sink, notice),
            Action::RecordBoot => match boot_record {
                Some(record) => record(),
                None => {
                    tracing::warn!(target: "kanade", event = "boot_record_no_sink", "起動の記録の書き手が無い——記録を書かずに続ける");
                }
            },
            Action::Answered(answer) => crate::answer::publish(ghost, answer),
            Action::StopSelf => {
                let _ = shiori.send(ShioriMsg::Close);
                // 終了系列の完了を UI へ 1 度だけ知らせる。shiori を畳んだ**後**に置く
                // ——受け手はこの通知で窓を閉じるので、通知が先に出ると解放より先に窓が消え得る。
                notify_stop(stop_sink, term.0, term.1, term.2);
                return BatchResult {
                    last_reply,
                    folded,
                    translated,
                    stop: true,
                };
            }
        }
    }
    BatchResult {
        last_reply,
        folded,
        translated,
        stop: false,
    }
}

/// 翻訳の口を素通しにした [`execute_batch`]（既存の殻のテストの入口）。
#[cfg(test)]
fn execute_actions(
    actions: Vec<Action>,
    shiori: &Sender<ShioriMsg>,
    sakura: &Sender<TalkCommand>,
    resource_sink: &ResourceSink,
    stop_sink: Option<&Sender<KanadeNotice>>,
    term: StopTerm,
) -> BatchResult {
    let seams = TranslateSeams::passthrough();
    execute_batch(
        &State::initial(),
        actions,
        shiori,
        sakura,
        resource_sink,
        stop_sink,
        term,
        &seams,
        None,
        None,
        "",
    )
}

/// GET／NOTIFY の同期往復。SHIORI へ出る**唯一の実行点**であり（本番・mock 双方が必ず通る）。
/// 送出前に送出イベント ID が**出所カテゴリごとの受理規則**を満たすことを検証する
/// egress チョークポイントである。
///
/// - 受理されない ID（スケジューラ起源の `OnTalk`／`OnHour` 等、選択起源の `On` 非接頭）:
///   SHIORI へ**送出せず** `error!`（event=`event_id_not_allowed`）を残し、内部規律違反の
///   失敗語彙 `ShioriOutcome::Failed(ShioriFailure::Internal(..))` を返す（状態機械は
///   既存の fault 経路で処理＝檻専用の応答を発明しない・panic しない・宙吊りにしない）。
/// - 許可集合内: 送出前に Method・イベント ID・参照値・実行状態の wire 証跡を `trace!`（event=
///   `shiori_request`）で残して送出する。往復失敗は error!＋`Failed(Ipc)` へ写像（宙吊りなし）。
/// - SHIORI のエラー応答（`Failed(ShioriFailure::Shiori | Status)`）は、GET なら `NoContent`、NOTIFY なら
///   `Notified` に写して返し、`warn!`（event=`shiori_error_response`）を 1 件残す（会話を続ける）。
///
/// 検査と送出は [`round_trip_raw`] が受け持ち、写しは [`round_trip_folding`] が行う。
pub(crate) fn round_trip_request(shiori: &Sender<ShioriMsg>, call: ShioriCall) -> ShioriOutcome {
    round_trip_folding(shiori, call).0
}

/// [`round_trip_request`] と同じ往復で、エラー応答を畳んだときはその印（[`Folded`]）を添える。
pub(crate) fn round_trip_folding(
    shiori: &Sender<ShioriMsg>,
    call: ShioriCall,
) -> (ShioriOutcome, Option<Folded>) {
    let (method, event_id) = match &call {
        ShioriCall::Get { id, .. } => ("GET", id.clone()),
        ShioriCall::Notify { id, .. } => ("NOTIFY", id.clone()),
    };
    let outcome = round_trip_raw(shiori, call);

    // エラー応答（400・500 など）は致命の失敗にせず「返事なし」に写す。
    // GET は 204 相当の NoContent、NOTIFY は Notified として再投入する。
    // 運行表は応答が GET か NOTIFY かを知らないので、種別を知るここで写す。回数の閾値は置かない。
    // 他の 4 種（接続・期限切れ・通信・内部）は Failed のまま（Fault の判断は運行表のまま）。
    let (e, status) = match outcome {
        ShioriOutcome::Failed(ShioriFailure::Shiori(e)) => (e, None),
        ShioriOutcome::Failed(ShioriFailure::Status { status, detail }) => (detail, Some(status)),
        other => return (other, None),
    };
    tracing::warn!(
        target: "kanade",
        event = "shiori_error_response",
        method,
        id = %event_id.as_str(),
        error = %e,
        "SHIORI がエラー応答——返事なし（204）と同じ扱いで会話を続ける"
    );
    let folded = if method == "GET" {
        ShioriOutcome::NoContent
    } else {
        ShioriOutcome::Notified
    };
    (folded, Some(Folded { status }))
}

/// 送出の檻を通して送り、SHIORI の結果を写さずに返す（エラー応答も `Failed` のまま）。
///
/// 許可表の検査・Reference の掃除・`shiori_request` の記録・往復をここで行う。ほかの呼び手は
/// [`round_trip_request`] を通し、翻訳の往復（`actor_translate`）はエラー応答を自分で読むので
/// これを直接呼ぶ（`shiori_error_response` を重ねて出さない）。
///
/// 送ってよいかの判定は掃除の前の生の Reference で行い、通った呼び出しだけを掃除して送る
/// （先に掃除すると、外から頼まれた名前の Reference の改行を断る検査が黙って効かなくなる）。
pub(crate) fn round_trip_raw(shiori: &Sender<ShioriMsg>, mut call: ShioriCall) -> ShioriOutcome {
    if let Some(refused) = refuse_unless_allowed(&call) {
        return refused;
    }
    clean_references(&mut call);
    // `status.render()` は `None` ⇔ Status ヘッダ行なし。
    let (method, event_id, references, status_wire) = match &call {
        ShioriCall::Get {
            id,
            references,
            status,
        } => ("GET", id, references, status.render()),
        ShioriCall::Notify {
            id,
            references,
            status,
        } => ("NOTIFY", id, references, status.render()),
    };
    // ログ証跡は wire 形（[`EventId::as_str`]）で残す——出所カテゴリは表現を変えない。
    let id = event_id.as_str();

    // 出どころの 3 項目は SHIORI の回り役が入れ物を作るのと同じ規則から導く。
    let origin_wire = crate::request_origin::RequestOrigin::of_event(event_id).wire();
    tracing::trace!(
        target: "kanade",
        event = "shiori_request",
        method = %method,
        id = %id,
        references = ?references,
        status = ?status_wire,
        sender = &*origin_wire.sender,
        sender_type = %origin_wire.sender_type,
        security_level = origin_wire.security_level,
        "SHIORI 送出"
    );

    let (reply_tx, reply_rx) = reply_channel::<ShioriOutcome>();
    round_trip(
        shiori,
        ShioriMsg::Request {
            call,
            reply: reply_tx,
        },
        reply_rx,
    )
}

/// ID 受理檻: 受理されない ID は
/// 送出せず内部規律違反として `Some(Failed(Internal))` を返す。送出可否は**出所カテゴリ別**に判定する。
///
/// - どの出所でも、ID の綴りに CR・LF・NUL があれば断る（頭書きの行を切らない・名前は変えない）。
/// - スケジューラ起源（`Static`）: 従来どおり「イベント許可 ∨ リソース許可」の論理和——固定表
///   （`ALLOWED_EVENT_IDS`）と別族のリソース許可集合（`ALLOWED_RESOURCE_IDS`）。
///   `OnTalk`／`OnHour` の恒久禁止（自発生成との二重駆動）はこちら側で**不変**。
/// - 選択起源（`Choice`）: `is_allowed_choice_event`（`On` 接頭のみ）。作者が `\q` の ID に書いた
///   名前を事前登録なしに逐語で発火するため固定表を要求せず、スケジューラ起源の恒久禁止も
///   適用しない（両禁止規則は非交差）。
fn refuse_unless_allowed(call: &ShioriCall) -> Option<ShioriOutcome> {
    let (ShioriCall::Get {
        id: event_id,
        references,
        ..
    }
    | ShioriCall::Notify {
        id: event_id,
        references,
        ..
    }) = call;
    let id = event_id.as_str();
    // 名前は他のゴーストの台本から来た外の入力なので、断りは内部規律違反（error）でなく warn に残す。
    if matches!(event_id, EventId::OtherGhost(_)) && crate::other_ghost::is_invalid_name(id) {
        tracing::warn!(target: "kanade", event = "other_ghost_event_invalid", id = ?id, "他のゴーストからのイベントの名前が空・空白・制御文字だけか改行を含む——送らない");
        return Some(ShioriOutcome::Failed(ShioriFailure::Internal(format!(
            "other_ghost_event_invalid: {id:?}"
        ))));
    }
    let allowed = !id.contains(crate::sstp::LINE_BREAKERS)
        && match event_id {
            EventId::Static(s) => {
                crate::schedule::events::is_allowed_event_id(s)
                    || crate::schedule::resources::is_allowed_resource_id(s)
            }
            EventId::Choice(name) => crate::schedule::events::is_allowed_choice_event(name),
            // 外から頼まれた名前（`Sstp`）・`\![get,property]` の返し（`Property`）・台本が書いた名前（`ScriptRaise`）: 入口・運行表の
            // 腕と同じ検査を満たすかだけで決める。許可の表とスケジューラ起源の恒久禁止は効かせない
            // （呼び手が 1 回ずつ頼むもの＝選択起源と同じ理屈）。
            EventId::Sstp(name, _) | EventId::Property(name) | EventId::ScriptRaise(name, _) => {
                crate::sstp::validate_notify(name, references).is_ok()
            }
            EventId::Translate(_) => crate::schedule::events::is_allowed_event_id("OnTranslate"),
            // 名前は固定なので許可の表を引かない。
            EventId::HostComplete(_) => true,
            // 綴りは構築関数が決めるので、型が許可の族を示す。
            EventId::NumberedResource(_) => true,
            // 名前の検査は上で済んでいる。
            EventId::OtherGhost(_) => true,
            EventId::MoveComplete(name) => {
                crate::schedule::events::is_allowed_choice_event(name)
                    && crate::sstp::validate_notify(name, references).is_ok()
            }
        };
    if allowed {
        return None;
    }
    tracing::error!(
        target: "kanade",
        event = "event_id_not_allowed",
        id = %id,
        "送出禁止イベント ID——ホワイトリスト違反ゆえ送出せず内部規律違反として失敗させる"
    );
    Some(ShioriOutcome::Failed(ShioriFailure::Internal(format!(
        "event_id_not_allowed: {id}"
    ))))
}

/// Reference を線に載せられる形にし、直した位置ごとに `warn!` を 1 件残す。
///
/// - 欠番の印（`ABSENT_REFERENCE`）と同じ値は空文字に置き換える（event=`reference_absent_marker_replaced`）。
///   印を正当に載せるのは `OnTranslate` の添字 1（[`crate::events::on_translate`] が置く欠番）だけで、そこは残す。
/// - CR・LF・NUL を含む値はそれを取り除いて送る（event=`reference_line_break_removed`）。SHIORI の答え
///   由来の値 1 つでゴーストを降ろさないため、断らずに取り除く（SSP の見え方と同じ）。
fn clean_references(call: &mut ShioriCall) {
    let (ShioriCall::Get { id, references, .. } | ShioriCall::Notify { id, references, .. }) = call;
    let translate = matches!(id, EventId::Translate(_));
    for (index, value) in references.iter_mut().enumerate() {
        if value == ABSENT_REFERENCE {
            if index == 1 && translate {
                continue;
            }
            tracing::warn!(
                target: "kanade",
                event = "reference_absent_marker_replaced",
                id = %id.as_str(),
                index,
                "Reference が欠番の印と同じ値——行が消えないよう空文字に置き換えて送る"
            );
            value.clear();
        } else if value.contains(crate::sstp::LINE_BREAKERS) {
            tracing::warn!(
                target: "kanade",
                event = "reference_line_break_removed",
                id = %id.as_str(),
                index,
                "Reference に CR・LF・NUL——頭書きの行を切らないよう取り除いて送る"
            );
            *value = value.replace(crate::sstp::LINE_BREAKERS, "");
        }
    }
}

/// unload の同期往復（送出＋応答受領）。失敗は error!＋`Failed(Ipc)` へ写像（宙吊りなし）。
fn round_trip_unload(shiori: &Sender<ShioriMsg>) -> ShioriOutcome {
    let (reply_tx, reply_rx) = reply_channel::<ShioriOutcome>();
    round_trip(shiori, ShioriMsg::Unload { reply: reply_tx }, reply_rx)
}

/// 送出＋応答受領の共通往復。shiori 切断（送出 Err）・応答 oneshot 切断（`ReplyError::Dropped`）を
/// いずれも error!＋`ShioriOutcome::Failed(ShioriFailure::Ipc)` へ写像する（宙吊りなし）。
/// 失敗の後どうするかは呼び手が決める（例: 会話の道は再投入した Failed で状態機械を Unloading{Fault}
/// へ倒し、照会の道は `ResourceOutcome::Failed` として返すだけ）。
fn round_trip(
    shiori: &Sender<ShioriMsg>,
    msg: ShioriMsg,
    reply_rx: areka_actor::ReplyReceiver<ShioriOutcome>,
) -> ShioriOutcome {
    if shiori.send(msg).is_err() {
        tracing::error!(
            target: "kanade",
            event = "shiori_send_failed",
            "SHIORI への要求を送れなかった（shiori の口が閉じている）——失敗として呼び手へ返す"
        );
        return ShioriOutcome::Failed(ShioriFailure::Ipc("shiori channel disconnected".into()));
    }
    match reply_rx.recv() {
        Ok(outcome) => outcome,
        Err(_) => {
            tracing::error!(
                target: "kanade",
                event = "shiori_reply_dropped",
                "SHIORI の答えの口が答えの前に閉じた（shiori アクターが落ちた等）——失敗として呼び手へ返す"
            );
            ShioriOutcome::Failed(ShioriFailure::Ipc("shiori reply dropped".into()))
        }
    }
}

/// talk 再生系へ [`TalkCommand`] を送出する**唯一の実行点**。
///
/// 送出失敗（sakura／中継の切断）は `error!`（event=`talk_command_send_failed`）を残したうえで
/// **運行を継続する**——当該指示は不成立（起動なら talk が起きず TalkDone も来ない・解決なら
/// バリアが解けない）だが、選択・再生の失敗でゴーストを終了させないという既存の起動失敗規律と
/// 同一の扱いである。
/// 種別は `kind` フィールドで区別でき、沈黙の失敗経路は持たない。
fn send_talk_command(sakura: &Sender<TalkCommand>, command: TalkCommand) {
    let (kind, talk_id) = match &command {
        TalkCommand::Start(start) => ("start", start.talk_id.0),
        TalkCommand::StartParallel(start) => ("start_parallel", start.talk_id.0),
        TalkCommand::ResolveChoice { talk_id, .. } => ("resolve_choice", talk_id.0),
        TalkCommand::CancelChoice { talk_id } => ("cancel_choice", talk_id.0),
    };
    if sakura.send(command).is_err() {
        tracing::error!(
            target: "kanade",
            event = "talk_command_send_failed",
            kind = %kind,
            talk_id = talk_id,
            "talk 指示の送出に失敗（再生系切断）——当該指示は不成立・運行は継続"
        );
    }
}

#[cfg(test)]
#[path = "actor_tests.rs"]
pub(crate) mod tests;

// 停止通知の発行点そのものの檻。
// 発行は呼出スレッドで同期に走る素の関数ゆえ、スレッドローカルの捕捉窓で観測できる
// （アクタースレッドを跨がない＝全スレッド捕捉の窓口を要さない）。
#[cfg(test)]
#[path = "actor_stop_notify_tests.rs"]
mod stop_notify_tests;

// エラー応答の写しの檻。
#[cfg(test)]
#[path = "actor_error_response_tests.rs"]
mod error_response_tests;

// 送る点の頭書きの守りの檻。
#[cfg(test)]
#[path = "actor_header_guard_tests.rs"]
mod header_guard_tests;

// 汎用の通知の入口の返事の檻。
#[cfg(test)]
#[path = "actor_raise_reply_tests.rs"]
mod raise_reply_tests;

// 台詞の切れ目の口の返信端の檻。
#[cfg(test)]
#[path = "actor_talk_gap_tests.rs"]
mod talk_gap_tests;

// SSTP の 2 つの入口の返事の檻。
#[cfg(test)]
#[path = "actor_sstp_tests.rs"]
mod sstp_tests;

#[cfg(test)]
#[path = "actor_other_ghost_tests.rs"]
mod other_ghost_tests;

// 殻が通信中の数を毎メッセージ読んで写しへ渡すことの檻。
#[cfg(test)]
#[path = "actor_online_tests.rs"]
mod online_tests;

// バッチ実行の翻訳の腕が入れ直すものを決めることの檻。
#[cfg(test)]
#[path = "actor_translate_batch_tests.rs"]
mod translate_batch_tests;

// post の完了の知らせが SHIORI へ出る順と、返事の材料に紛れないことの檻。
#[cfg(test)]
#[path = "actor_host_complete_tests.rs"]
mod host_complete_tests;

#[cfg(test)]
#[path = "actor_liveness_tests.rs"]
mod liveness_tests;

// 移動の終わりの知らせを送った後（送らなかったとき・失敗したときも）に区切りを解くことの檻。
#[cfg(test)]
#[path = "actor_move_complete_tests.rs"]
mod move_complete_tests;

#[cfg(test)]
#[path = "actor_boot_choice_tests.rs"]
mod boot_choice_tests;
