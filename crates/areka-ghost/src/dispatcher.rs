//! sakura dispatcher（再生の置き場 [`Playback`] の持ち主）。
//!
//! 主のトークの再生は dispatcher のスレッドが [`Playback`] を呼んで行う。同時に 1 本だけ再生する
//! 単一 slot を維持し、完了通知の中継・stale 通知の棄却・Close funnel・刻みの受け渡しを担う。
//! UI の押下の選択（選択肢・アンカー）は判断せずに kanade へ取り次ぐ。選択待ちの始まりの知らせと
//! 同じ inbox に並べるので、押下の選択がそれを追い越さない。選択肢の待ちを引き継ぐ開始では、古いトークに待ちを残させて、
//! 残っている選択肢を次のトークへ渡す。
//! 再生の中の panic はここで閉じ込め、再生していた物を終わらせて [`Playback`] を作り直す。
//!
//! # self-sender ハンドオフ
//!
//! [`Playback`] の完了通知ポートには dispatcher 自身の inbox
//! （`Sender<DispatcherMsg>`）のクローンが要るが、[`spawn_actor`] は body へ `Receiver` しか
//! 渡さない。そこで `spawn_actor` の直後（`spawn_dispatcher` が `tx` を返す前）に、body が受信ループの
//! 前でブロックしている `self_tx_recv.recv` へ [`reply_channel`] で `tx.clone()` を一度だけ送る。
//! この self-sender を持つので inbox は全 `Sender` drop で切断されず、唯一の停止経路は `Close`。

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::Sender;

use areka_actor::{ActorHandle, reply_channel, run_inbox, spawn_actor};
use areka_kanade::{AnchorInput, ChoiceInput, KanadeMsg};
use areka_sakura::contract::{
    ChoiceWaiting, CueSink, PendingChoice, StartTalk, TalkCommand, TalkDone, TalkEndReason, TalkId,
};
use areka_sakura::strict::StrictHooks;
use areka_sakura::{MainStart, ParallelStart, Playback};
use areka_talk::{
    FlowId, ParallelDone, ParallelEndReason, ParallelId, ReleaseLine, ScriptOrigin, TalkMeta,
};
use dola::TimePoint;

use crate::dispatcher_hold::{HeldOrder, TalkHold};
use crate::runtime::SystemVarSource;
use crate::sink::BootCueSink;
use crate::talk_gate::TalkGate;

/// dispatcher の inbox（1 アクター 1 enum・areka-actor inbox 規約）。
pub enum DispatcherMsg {
    /// kanade からの talk 起動。
    Start(StartTalk),
    /// kanade からのパラレルの 1 本の起動（今の talk を閉じず、開始の門にも問わない）。
    StartParallel(StartTalk),
    /// 走っているパラレルの流れを全部止める（主のトークは続く）。
    StopParallel,
    /// 再生からの完了通知。
    Done(TalkDone),
    /// 再生からのパラレルの 1 本の終わりの通知。
    ParallelDone(ParallelDone),
    /// ticker からの時刻前進（運ぶ時刻を変えずに再生へ渡す）。
    Tick { now: TimePoint },
    /// 停止規約の Close（active talk を終了させてから停止）。
    Close,
    /// kanade からの選択待ちバリア解決指示。`talk_id` は stale ガード用、`id` は選択肢 ID。
    ResolveChoice { talk_id: TalkId, id: String },
    /// kanade からの選択待ち解除＋トーク終了指示（Close funnel へ写像される）。
    CancelChoice { talk_id: TalkId },
    /// 区切りを解く指示（番号の照合は再生の側）。
    ReleaseWait { flow: FlowId, at: TimePoint },
    /// 再生からの選択待ち成立通知。
    ChoiceWaiting(ChoiceWaiting),
    /// UI の押下の選択（選択肢）。判断せず `KanadeMsg::Choice` としてそのまま送る。
    Choice(ChoiceInput),
    /// UI の押下の選択（アンカー）。判断せず `KanadeMsg::Anchor` としてそのまま送る。
    Anchor(AnchorInput),
    /// 持っている開始を再生する。`talk_id` が持っている開始と違えば記録して捨てる。
    ReleaseHeld { talk_id: TalkId },
    /// 持っている開始を捨て、kanade へ中断の完了を送る。`talk_id` が違えば記録して捨てる。
    DropHeld {
        talk_id: TalkId,
        reason: &'static str,
    },
}

impl From<StartTalk> for DispatcherMsg {
    fn from(start: StartTalk) -> Self {
        DispatcherMsg::Start(start)
    }
}

/// kanade の talk 指示チャンネル（`Sender<TalkCommand>`）から start-relay 経由で投函される
/// 唯一の変換点。単一チャンネル＋単一 inbox を通ることが `TalkCommand` の順序保存の前提なので、
/// 系統別にチャンネルを分けてはならない。
impl From<TalkCommand> for DispatcherMsg {
    fn from(command: TalkCommand) -> Self {
        match command {
            TalkCommand::Start(start) => DispatcherMsg::Start(start),
            TalkCommand::StartParallel(start) => DispatcherMsg::StartParallel(start),
            TalkCommand::ResolveChoice { talk_id, id } => {
                DispatcherMsg::ResolveChoice { talk_id, id }
            }
            TalkCommand::CancelChoice { talk_id } => DispatcherMsg::CancelChoice { talk_id },
        }
    }
}

impl From<TalkDone> for DispatcherMsg {
    fn from(done: TalkDone) -> Self {
        DispatcherMsg::Done(done)
    }
}

/// [`Playback`] の done ポート境界（`D: From<TalkDone> + From<ChoiceWaiting>`）を満たす変換。
/// `TalkDone` と同一ポートを流れるので、同一 talk の選択待ち成立と再生完了の因果順が保たれる。
impl From<ChoiceWaiting> for DispatcherMsg {
    fn from(waiting: ChoiceWaiting) -> Self {
        DispatcherMsg::ChoiceWaiting(waiting)
    }
}

/// `crate::ticker::Tick` からの変換（ticker 側は `D: From<Tick>` を要求する）。
impl From<crate::ticker::Tick> for DispatcherMsg {
    fn from(tick: crate::ticker::Tick) -> Self {
        DispatcherMsg::Tick { now: tick.now }
    }
}

/// dispatcher body の状態（`active` が単一 slot）。
struct DispatcherState {
    /// 稼働中の talk（stale 通知の棄却判定）。自分で終わった talk も、完了を捌くまで残る。
    active: Option<TalkId>,
    playback: Playback<DispatcherMsg>,
    /// 終わりをまだ kanade へ送っていないパラレルの 1 本。数に上限は無い。
    running: BTreeSet<TalkId>,
    /// 自分の受け箱（置き場の知らせの口）。
    inbox: Sender<DispatcherMsg>,
    /// 開始の門と、門が持たせた開始。
    hold: TalkHold,
    /// 受け口へ選択肢の待ちを残すと知らせ、まだ終わりを知らせていない間の、残っている選択肢。
    wait_kept: Option<Vec<PendingChoice>>,
    kanade: Sender<KanadeMsg>,
    /// 構築時注入の sink 列（登録順＝broadcast 順）。talk 起動ごとに各要素を `clone_box` して
    /// 再生へ渡す。
    sinks: Vec<Box<dyn BootCueSink>>,
    /// パラレルの流れに複製する受け手の原本（登録順＝broadcast 順）。
    parallel_sinks: Vec<Box<dyn BootCueSink>>,
    /// システム変数の供給シーム。talk 起動ごとに一度呼んで凍結スナップショットを得、再生へ渡す。
    system_vars: SystemVarSource,
    /// strict の記録の束ね（ゴースト名と判定）。`None` は判定の差し込みが無い構築。
    strict: Option<StrictHooks>,
}

impl DispatcherState {
    fn handle(&mut self, msg: DispatcherMsg) -> ControlFlow<()> {
        match msg {
            DispatcherMsg::Start(start) => self.on_start(start),
            DispatcherMsg::StartParallel(start) => self.on_start_parallel(start),
            DispatcherMsg::StopParallel => {
                self.playing(Playback::stop_parallel);
                ControlFlow::Continue(())
            }
            DispatcherMsg::Done(done) => self.on_done(done),
            DispatcherMsg::ParallelDone(done) => self.on_parallel_done(done),
            DispatcherMsg::Tick { now } => self.on_tick(now),
            DispatcherMsg::Close => self.on_close(),
            DispatcherMsg::ResolveChoice { talk_id, id } => self.on_resolve_choice(talk_id, &id),
            DispatcherMsg::CancelChoice { talk_id } => self.on_cancel_choice(talk_id),
            DispatcherMsg::ReleaseWait { flow, at } => self.on_release_wait(flow, at),
            DispatcherMsg::ChoiceWaiting(waiting) => self.on_choice_waiting(waiting),
            DispatcherMsg::Choice(input) => self.forward_selection(
                input.id.clone(),
                input.scope,
                KanadeMsg::Choice(input),
                "choice_forward_failed",
            ),
            DispatcherMsg::Anchor(input) => self.forward_selection(
                input.id.clone(),
                input.scope,
                KanadeMsg::Anchor(input),
                "anchor_forward_failed",
            ),
            DispatcherMsg::ReleaseHeld { talk_id } => self.on_release_held(talk_id),
            DispatcherMsg::DropHeld { talk_id, reason } => self.on_drop_held(talk_id, reason),
        }
    }

    /// UI の押下の選択（`Choice`／`Anchor`）を kanade へそのまま送る。
    ///
    /// slot とは突き合わせない（stale の棄却は kanade が決める）。inbox に入った順に kanade へ着き、
    /// `ChoiceWaiting` は UI が選択待ちの始まりを受けるより先に inbox へ入るので、押下の選択は必ずその後に着く。
    /// kanade の停止後は UI 側（`choice_drain`）と同じ名前の `warn!` を残して続ける（panic しない）。
    fn forward_selection(
        &self,
        id: String,
        scope: u32,
        msg: KanadeMsg,
        forward_failed: &'static str,
    ) -> ControlFlow<()> {
        if self.kanade.send(msg).is_err() {
            tracing::warn!(
                event = forward_failed,
                scope,
                id = %id,
                "kanade Sender 送出失敗（actor 停止後）: 記録して次の伝言へ継続"
            );
        }
        ControlFlow::Continue(())
    }

    /// `ResolveChoice` 受領。
    ///
    /// 現行 slot と `talk_id` が一致するときのみ、選択肢 ID を無改変で再生へ渡す。バリアを解くだけで talk の同一性も時刻起点も変えないので、slot は
    /// 不変（バリア状態を dispatcher 側に複製しない）。
    ///
    /// 不一致・slot 空は stale（既に差し替わった／終了した選択待ち宛の遅延指示）として
    /// `resolve_choice_stale` で info 棄却する。
    ///
    /// 待ちを引き継ぐ開始を門が持っている間の選択は、覚えておいて始まりに当てる。kanade は送った時に
    /// 待ちを終えているので、捨てると選んだ後の待ちが生き返る。
    fn on_resolve_choice(&mut self, talk_id: TalkId, id: &str) -> ControlFlow<()> {
        let order = HeldOrder::ResolveChoice(id.to_string());
        if self.hold.remember(talk_id, order) {
            return ControlFlow::Continue(());
        }
        if self.active == Some(talk_id) {
            self.playing(|playback| playback.resolve_choice(id));
        } else {
            tracing::info!(
                event = "resolve_choice_stale",
                talk_id = talk_id.0,
                choice_id = %id,
                current_talk_id = ?self.active.map(|t| t.0),
                "stale ResolveChoice discarded (slot already replaced or empty)"
            );
        }
        ControlFlow::Continue(())
    }

    fn on_release_wait(&mut self, flow: FlowId, at: TimePoint) -> ControlFlow<()> {
        match (flow.main_talk(), self.active) {
            (Some(talk_id), None) => tracing::debug!(
                event = "release_wait_stale",
                talk_id = talk_id.0,
                "stale ReleaseWait discarded (no active talk)"
            ),
            _ => self.playing(|playback| playback.release(flow, at)),
        }
        ControlFlow::Continue(())
    }

    /// `CancelChoice` 受領。
    ///
    /// 一致時は再生を閉じるだけで、slot は保持する。
    /// [`close_active_if_any`](Self::close_active_if_any) を使って slot まで空けると、再生が返す
    /// `TalkDone{Interrupted}` が [`on_done`](Self::on_done) の一致判定で stale 化し、kanade が選択待ちから
    /// 復帰できなくなる。slot を維持して中断 ACK を正規経路で kanade へ転送させる。
    ///
    /// 不一致・slot 空は `cancel_choice_stale` で info 棄却する（現行 talk を巻き添えにしない）。
    ///
    /// 待ちを引き継ぐ開始を門が持っている間の中断は、待ちの終わりだけをその場で知らせ、閉じる指示は
    /// 覚えておいて始まりに当てる。ここで開始を捨てると、後で放した門が、来ない終わりを待ち続ける。
    fn on_cancel_choice(&mut self, talk_id: TalkId) -> ControlFlow<()> {
        if self.hold.remember(talk_id, HeldOrder::Cancel) {
            self.drop_kept_wait();
            return ControlFlow::Continue(());
        }
        if self.active == Some(talk_id) {
            self.playing(Playback::close_main);
        } else {
            tracing::info!(
                event = "cancel_choice_stale",
                talk_id = talk_id.0,
                current_talk_id = ?self.active.map(|t| t.0),
                "stale CancelChoice discarded (slot already replaced or empty)"
            );
        }
        ControlFlow::Continue(())
    }

    /// `ChoiceWaiting` 受領。
    ///
    /// 一致時のみ、talk が通知した表示の終わり（再生機の占有の終わり・刻みと同じ物差しの絶対の時刻）と
    /// タイムアウト指令を換算せずに `KanadeMsg::ChoiceWaiting` として kanade へ転送する（deadline 写像は kanade）。
    /// 不一致・slot 空は `choice_waiting_stale` の info で棄却する。
    fn on_choice_waiting(&mut self, waiting: ChoiceWaiting) -> ControlFlow<()> {
        if self.active != Some(waiting.talk_id) {
            tracing::info!(
                event = "choice_waiting_stale",
                talk_id = waiting.talk_id.0,
                choice_count = waiting.choice_ids.len(),
                current_talk_id = ?self.active.map(|t| t.0),
                "stale ChoiceWaiting discarded (slot already replaced or empty)"
            );
            return ControlFlow::Continue(());
        }

        let talk_id = waiting.talk_id;
        if self
            .kanade
            .send(KanadeMsg::ChoiceWaiting {
                talk_id,
                choice_ids: waiting.choice_ids,
                display_end: waiting.display_end,
                timeout_directive: waiting.timeout_directive,
            })
            .is_err()
        {
            tracing::debug!(
                talk_id = talk_id.0,
                "kanade already stopped; dropping ChoiceWaiting forward (expected during shutdown)"
            );
        }
        ControlFlow::Continue(())
    }

    /// `Start` 受領: 既存 active があれば Close funnel で終了させてから、
    /// 門が通した開始だけを再生する（持つ答えでも今のトークは先に閉じる）。
    ///
    /// 選択肢の待ちを引き継ぐ開始には残っている選択肢を渡し、引き継がない開始なら、残していた待ちの
    /// 終わりを新しいトークより先に受け口へ知らせる。
    fn on_start(&mut self, mut start: StartTalk) -> ControlFlow<()> {
        if let Some(carry) = &mut start.meta.choice_carry {
            carry.choices = self.keep_choice_wait(start.talk_id);
        } else {
            self.close_active_if_any();
            self.drop_kept_wait();
        }
        if let Some(start) = self.hold.admit(start) {
            self.play(start);
        }
        ControlFlow::Continue(())
    }

    /// 今のトークに待ちを残させてから閉じ、次のトーク `next` へ渡す選択肢を返す。
    ///
    /// 待ちを残す知らせは、今のトークが自分の受け口から出す（原本の受け口からは出さない）。
    fn keep_choice_wait(&mut self, next: TalkId) -> Vec<PendingChoice> {
        let answered = if self.active.take().is_some() {
            let choices = self.playing(Playback::close_main_keeping_choices);
            let answered = choices.is_some();
            self.wait_kept = Some(choices.unwrap_or_default());
            answered
        } else {
            // 前の引き継ぎ先が始まる前に門で待っていたなら、覚えている選択肢をそのまま渡す。
            self.wait_kept.is_some()
        };
        if !answered {
            tracing::debug!(
                event = "choice_wait_already_ended",
                talk_id = next.0,
                "old talk ended before its choice wait could be kept; starting with no carried choices"
            );
        }
        self.wait_kept.clone().unwrap_or_default()
    }

    /// 残していた待ちが在れば、その終わりを受け口へ知らせる。
    ///
    /// 今のトークを閉じた後に呼ぶ。知らせるトークがもう居ないので、登録された原本から知らせる。
    fn drop_kept_wait(&mut self) {
        if self.wait_kept.take().is_some() {
            for sink in &mut self.sinks {
                sink.choice_wait_dropped();
            }
        }
    }

    /// `ReleaseHeld` 受領: 番号が合えば、持っている開始を今の再生の道へ渡す。
    ///
    /// 開始を持つ前に active は必ず閉じているので、ここで slot は空いている。
    fn on_release_held(&mut self, talk_id: TalkId) -> ControlFlow<()> {
        if let Some((start, orders)) = self.hold.release(talk_id) {
            self.play(start);
            for order in orders {
                match order {
                    HeldOrder::ResolveChoice(id) => {
                        self.playing(|playback| playback.resolve_choice(&id));
                    }
                    HeldOrder::Cancel => self.playing(Playback::close_main),
                }
            }
        }
        ControlFlow::Continue(())
    }

    /// `DropHeld` 受領: 番号が合えば、持っている開始を捨てて中断の完了を kanade へ送る。
    fn on_drop_held(&mut self, talk_id: TalkId, reason: &'static str) -> ControlFlow<()> {
        if self.hold.discard(talk_id, reason) {
            self.drop_kept_wait();
            self.forward_done(TalkDone {
                talk_id,
                reason: TalkEndReason::Interrupted,
                quit_reserved: false,
            });
        }
        ControlFlow::Continue(())
    }

    /// 新規 talk の再生を始めて slot へ据える。
    fn play(&mut self, start: StartTalk) {
        let talk_id = start.talk_id;
        let origin = start.origin;

        // sink を talk ごとに `clone_box` して独立インスタンスを組む（登録順＝broadcast 順）。
        // 複製の直後、再生へ渡す前にこのトークの番号・出どころ・付帯情報を渡す（begin_talk）。
        // 古いトークの複製は、呼び手が閉じた時に既に落ちている。
        let sinks: Vec<Box<dyn CueSink + Send>> = self
            .sinks
            .iter()
            .map(|sink| {
                let mut sink = sink.clone_box();
                sink.begin_talk(talk_id, origin, &start.meta);
                sink as Box<dyn CueSink + Send>
            })
            .collect();

        // provider を talk の起動時点で一度だけ呼び、凍結スナップショットを talk へ渡す
        // （boot 時 1 回きりの固定像ではない）。sakura は値源を所有せず、この凍結像だけを参照する。
        let system_vars = (self.system_vars)(&start.script);

        // 区間の流れの受け手は、区間が始まるたびにこの組をもう 1 度複製して作る。
        let originals: Vec<_> = self
            .parallel_sinks
            .iter()
            .map(|sink| sink.clone_box())
            .collect();
        let meta = start.meta.clone();
        let section_sinks = Box::new(move |id| flow_sinks(&originals, id, origin, &meta));

        let strict = strict_hooks_for(&start, self.strict.as_ref());
        let main = MainStart {
            start,
            sinks,
            section_sinks,
            system_vars,
            strict,
        };
        self.active = Some(talk_id);
        self.playing(|playback| playback.start_main(main));
    }

    /// 完了を kanade へ送る（停止後の送出失敗は debug で記録して続ける）。
    fn forward_done(&self, done: TalkDone) {
        if self.kanade.send(KanadeMsg::TalkDone(done)).is_err() {
            tracing::debug!(
                talk_id = done.talk_id.0,
                "kanade already stopped; dropping TalkDone forward (expected during shutdown)"
            );
        }
    }

    /// `Done` 受領: 現 slot と `talk_id` が一致する場合のみ kanade へ転送して slot を解放する。
    /// 不一致（既に差し替え済みの旧 talk からの通知）は stale として棄却する。
    fn on_done(&mut self, done: TalkDone) -> ControlFlow<()> {
        if self.active == Some(done.talk_id) {
            self.forward_done(done);
            self.active = None;
            self.drop_kept_wait();
            self.hold.ended(done.talk_id);
        } else {
            tracing::info!(
                event = "talk_done_stale",
                talk_id = done.talk_id.0,
                "stale TalkDone discarded (slot already replaced or empty)"
            );
        }
        ControlFlow::Continue(())
    }

    /// `Tick{now}` 受領: `now` を変えずに再生へ渡す。slot が空でも渡す（パラレルの流れは主のトークが
    /// 居なくても進む）。
    fn on_tick(&mut self, now: TimePoint) -> ControlFlow<()> {
        self.playing(|playback| playback.tick(now));
        ControlFlow::Continue(())
    }

    /// `StartParallel` 受領: 今のトークを閉じず、開始の門にも問わずに、流れ用の受け手だけで始める。
    /// slot・残していた待ち・持っている開始には触らない。
    fn on_start_parallel(&mut self, start: StartTalk) -> ControlFlow<()> {
        let id = ParallelId::Script(start.talk_id);
        let sinks = flow_sinks(&self.parallel_sinks, id, start.origin, &start.meta);
        let strict = strict_hooks_for(&start, self.strict.as_ref());
        self.running.insert(start.talk_id);
        let parallel = ParallelStart {
            start,
            sinks,
            strict,
        };
        self.playing(|playback| playback.start_parallel(parallel));
        ControlFlow::Continue(())
    }

    /// `ParallelDone` 受領: 終わりをまだ送っていない 1 本なら kanade へ送る（停止後の送出失敗は debug で
    /// 記録して続ける）。もう送った 1 本の 2 回目の知らせは捨てる。
    fn on_parallel_done(&mut self, done: ParallelDone) -> ControlFlow<()> {
        if !self.running.remove(&done.talk_id) {
            tracing::debug!(
                event = "parallel_done_stale",
                talk_id = done.talk_id.0,
                reason = ?done.reason,
                "stale ParallelDone discarded (its end was already forwarded)"
            );
            return ControlFlow::Continue(());
        }
        if self.kanade.send(KanadeMsg::ParallelDone(done)).is_err() {
            tracing::debug!(
                event = "parallel_done_forward_failed",
                talk_id = done.talk_id.0,
                reason = ?done.reason,
                "kanade already stopped; dropping ParallelDone forward (expected during shutdown)"
            );
        }
        ControlFlow::Continue(())
    }

    /// 置き場を呼ぶただ 1 つの道。中の panic を閉じ込め、その時は既定の値を返す。
    fn playing<T: Default>(&mut self, call: impl FnOnce(&mut Playback<DispatcherMsg>) -> T) -> T {
        // 途中で切れた置き場は、作り直して二度と呼ばない。
        match catch_unwind(AssertUnwindSafe(|| call(&mut self.playback))) {
            Ok(answer) => answer,
            Err(payload) => {
                let text = payload
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
                self.rebuild_playback(text.unwrap_or("<non-string panic payload>"));
                T::default()
            }
        }
    }

    /// panic した置き場を捨てて空の置き場に替え、再生していた物の終わりを知らせる。
    ///
    /// 知らせは自分の受け箱の後ろに並べる。古い置き場が panic の前に入れた本当の終わりが先に着けば
    /// そちらを使い、ここで足した分は古い知らせとして捨てられる。
    fn rebuild_playback(&mut self, panic: &str) {
        tracing::error!(
            event = "playback_panicked",
            talk_id = self.active.map(|talk| talk.0),
            parallel = self.running.len(),
            panic,
            "playback panicked; ending everything it was playing and rebuilding it"
        );
        let old = std::mem::replace(&mut self.playback, new_playback(&self.inbox));
        // 終わりの知らせより先に落とす。受け手の片づけも panic しうる。
        if catch_unwind(AssertUnwindSafe(|| drop(old))).is_err() {
            tracing::error!(
                event = "playback_drop_panicked",
                "a sink panicked again while the broken playback was dropped"
            );
        }
        if let Some(talk_id) = self.active {
            let done = TalkDone {
                talk_id,
                reason: TalkEndReason::Interrupted,
                quit_reserved: false,
            };
            if self.inbox.send(DispatcherMsg::Done(done)).is_err() {
                tracing::debug!(
                    talk_id = talk_id.0,
                    "dispatcher inbox already closed; dropping TalkDone"
                );
            }
        }
        let mut stopped = parallel_done_port(self.inbox.clone());
        for &talk_id in &self.running {
            stopped(ParallelDone {
                talk_id,
                reason: ParallelEndReason::Stopped,
            });
        }
    }

    /// `Close` 受領: 稼働中の active と流れがあれば終了させ、持っている開始を手放してから、
    /// dispatcher 自身を停止する。
    fn on_close(&mut self) -> ControlFlow<()> {
        self.close_active_if_any();
        self.drop_kept_wait();
        self.playing(Playback::stop_parallel);
        self.hold.close();
        ControlFlow::Break(())
    }

    /// 稼働中 active があれば再生を閉じて slot を解放する（Close funnel の共通実装）。
    fn close_active_if_any(&mut self) {
        if self.active.take().is_some() {
            self.playing(Playback::close_main);
        }
    }
}

/// パラレルの流れ `id` の受け手を複製し、再生へ渡す前に流れの識別・出どころ・付帯情報を渡す（登録順）。
fn flow_sinks(
    originals: &[Box<dyn BootCueSink>],
    id: ParallelId,
    origin: ScriptOrigin,
    meta: &TalkMeta,
) -> Vec<Box<dyn CueSink + Send>> {
    originals
        .iter()
        .map(|sink| {
            let mut sink = sink.clone_box();
            sink.begin_flow(id, origin, meta);
            sink as Box<dyn CueSink + Send>
        })
        .collect()
}

/// 印が真の台本のときだけ束ねを渡す。判定の差し込みが無い構築では、名と判定が揃わず記録を書けないので
/// strict の台本も記録せずに再生する。
fn strict_hooks_for(start: &StartTalk, hooks: Option<&StrictHooks>) -> Option<StrictHooks> {
    if !start.strict {
        return None;
    }
    if hooks.is_none() {
        tracing::debug!(
            talk_id = start.talk_id.0,
            "strict talk without strict judges; playing without strict records"
        );
    }
    hooks.cloned()
}

/// dispatcher を起動する。`sinks` は構築時注入の sink 列で、各 talk へは `clone_box` した専用インスタンス列を
/// 渡す（登録順＝broadcast 順）。`system_vars` は talk 起動ごとに一度呼んで凍結スナップショットを得る。
/// `strict` は strict の記録の束ねで、印が真の台本のときだけ再生へ渡す。
///
/// self-sender ハンドオフ（モジュール doc 参照）により、inbox は全 `Sender` drop で切断されず、
/// 唯一の停止経路は [`DispatcherMsg::Close`]。
pub fn spawn_dispatcher(
    kanade: Sender<KanadeMsg>,
    sinks: Vec<Box<dyn BootCueSink>>,
    system_vars: SystemVarSource,
    strict: Option<StrictHooks>,
) -> (Sender<DispatcherMsg>, ActorHandle) {
    spawn_dispatcher_with_gate(kanade, sinks, Vec::new(), system_vars, strict, None)
}

/// [`spawn_dispatcher`] の派生。`parallel_sinks` はパラレルの流れに複製する受け手で、`gate` には
/// 主のトークの開始を通すか持つかを問う（`None` は門なし＝全部通す）。
pub fn spawn_dispatcher_with_gate(
    kanade: Sender<KanadeMsg>,
    sinks: Vec<Box<dyn BootCueSink>>,
    parallel_sinks: Vec<Box<dyn BootCueSink>>,
    system_vars: SystemVarSource,
    strict: Option<StrictHooks>,
    gate: Option<Box<dyn TalkGate>>,
) -> (Sender<DispatcherMsg>, ActorHandle) {
    let (self_tx_reply, self_tx_recv) = reply_channel::<Sender<DispatcherMsg>>();

    let (tx, handle) = spawn_actor::<DispatcherMsg, _>("ghost-dispatcher", move |rx| {
        let self_sender: Sender<DispatcherMsg> = self_tx_recv
            .recv()
            .expect("self sender is always sent before the actor thread can observe anything else");
        let line = release_line(self_sender.clone());
        let (mut sinks, mut parallel_sinks) = (sinks, parallel_sinks);
        for sink in sinks.iter_mut().chain(&mut parallel_sinks) {
            sink.bind_release_line(&line);
        }

        let mut state = DispatcherState {
            active: None,
            playback: new_playback(&self_sender),
            running: BTreeSet::new(),
            inbox: self_sender,
            hold: TalkHold::new(gate),
            wait_kept: None,
            kanade,
            sinks,
            parallel_sinks,
            system_vars,
            strict,
        };

        run_inbox::<DispatcherMsg, std::convert::Infallible>(rx, move |msg| Ok(state.handle(msg)));
    });

    // self-sender ハンドオフ（モジュール doc 参照）。
    let _ = self_tx_reply.send(tx.clone());

    (tx, handle)
}

/// 完了と終わりの知らせを `inbox` へ入れる、空の置き場を作る。
fn new_playback(inbox: &Sender<DispatcherMsg>) -> Playback<DispatcherMsg> {
    Playback::new(inbox.clone(), parallel_done_port(inbox.clone()))
}

/// パラレルの 1 本の終わりを dispatcher 自身の受け箱へ入れる口。
fn parallel_done_port(inbox: Sender<DispatcherMsg>) -> Box<dyn FnMut(ParallelDone)> {
    Box::new(move |done| {
        if inbox.send(DispatcherMsg::ParallelDone(done)).is_err() {
            tracing::debug!(
                event = "parallel_done_forward_failed",
                talk_id = done.talk_id.0,
                reason = ?done.reason,
                "dispatcher inbox already closed; dropping ParallelDone"
            );
        }
    })
}

/// 区切りを解く指示を受け箱へ直に入れる送り口。受け箱は `Close` でだけ止まるので、UI の預かった札が
/// この送り口を持ち続けても停止と読み直しを妨げない（止まった後の送りは失敗を返すだけ）。
fn release_line(inbox: Sender<DispatcherMsg>) -> ReleaseLine {
    ReleaseLine::new(move |flow, at| inbox.send(DispatcherMsg::ReleaseWait { flow, at }).is_ok())
}

#[cfg(test)]
#[path = "dispatcher_begin_talk_tests.rs"]
mod begin_talk_tests;
#[cfg(test)]
#[path = "dispatcher_choice_carry_tests.rs"]
mod choice_carry_tests;
#[cfg(test)]
#[path = "dispatcher_choice_tests.rs"]
mod choice_tests;
#[cfg(test)]
#[path = "dispatcher_choice_timeout_tests.rs"]
mod choice_timeout_tests;
#[cfg(test)]
#[path = "dispatcher_choice_waiting_tests.rs"]
mod choice_waiting_tests;
#[cfg(test)]
#[path = "dispatcher_hold_tests.rs"]
mod hold_tests;
#[cfg(test)]
#[path = "dispatcher_panic_tests.rs"]
mod panic_tests;
#[cfg(test)]
#[path = "dispatcher_parallel_tests.rs"]
mod parallel_tests;
#[cfg(test)]
#[path = "dispatcher_release_tests.rs"]
mod release_tests;
#[cfg(test)]
#[path = "dispatcher_selection_tests.rs"]
mod selection_tests;
#[cfg(test)]
#[path = "dispatcher_slot_tests.rs"]
mod slot_tests;
#[cfg(test)]
#[path = "dispatcher_strict_tests.rs"]
mod strict_tests;
