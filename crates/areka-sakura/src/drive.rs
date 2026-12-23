//! 再生駆動層（drive）— per-talk transient アクターの起動・自己投函・cue 再生ランタイム glue。
//!
//! [`spawn_talk`] は talk ごとに名前付きのアクター（`sakura-talk-{talk_id}`）を起こし、
//! spawn 直後に [`SakuraMsg::Start`] を自身の inbox へ**自己投函**する。以降の `Tick`/`Close`
//! 投函端と join ハンドルを [`TalkHandle`] として呼び出し元へ返す。
//!
//! # cue 再生ランタイムへの委譲
//!
//! 本層は配送・状態機械・完了判定を**自前実装しない**。talk アクターは dola の受動ランタイム
//! [`dola::cue::CuePlayer`] を包み、注入時刻（`Tick`）を渡すだけの薄い glue に縮小する:
//!
//! - `Start` 受領時に上流 [`areka_parsers::sakura::parse`] → [`crate::compile::compile`] で
//!   コンパイル済み台本 [`CueSheet`] を得る（アンカー未刻印）。空 sheet は時間軸駆動せず
//!   即 [`TalkDone`] を返す（裸 `\-` は空 sheet＋Quit）。
//! - **初回 `Tick(t)` で絶対開始時刻を刻印する**: talk の再生開始時刻（＝初回注入時刻 `t`）を
//!   [`CueSheet::with_absolute_start_time`] でアンカーとして焼き込み、刻印済み台本から
//!   [`CuePlayer`] を構築して両演者 sink を **broadcast** 登録する。各 cue の絶対発火時刻は
//!   `アンカー + 相対 start_time`＝異なる時刻に再生開始した同一台本は異なる絶対発火時刻で
//!   配送される（配送時導出は desync を招くので禁忌）。
//! - 以降の `Tick(t)` は、次の時刻が来ている間 [`CuePlayer::step`] を 1 件ずつ呼ぶ（broadcast fan-out は
//!   CuePlayer が担う）。
//!   完了は [`CuePlayer::is_completed`]（占有 horizon gated）で検知し [`TalkDone`] を返す
//!   （entry 枯渇でなく horizon 到達で完了するので早期終了しない）。
//!
//! # 高々 1 回の唯一機構
//!
//! body は [`TalkPhase`] の所有権スロットを保持し、全終端経路は「phase を [`TalkPhase::Idle`]
//! へ差し替え → `done.send(D::from(TalkDone))` → 直後に `Break`」で実装する（終端後は phase が
//! Idle かつ body が `Break` で終わるため二度目の TalkDone は構造的に不能）。
//!
//! # talk のスレッド
//!
//! talk の body は、終わっても残るスレッド（[`areka_actor::ActorCarriers`]）の上で回す。
//! talk ごとに OS のスレッドを起こすと、Windows がプロセスに載っている DLL のスレッドごとの領域
//! （GPU のドライバの DLL で数十 KB）を talk のたびにヒープから取って返し、待機のヒープの
//! 高水位を押し上げるため。

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ops::{ControlFlow, Range};
use std::rc::Rc;
use std::sync::LazyLock;
use std::sync::mpsc::Sender;

use crate::compile::{compile_carrying, compile_strict};
use crate::contract::{
    ChoiceWaiting, CueSheet, PendingChoice, SakuraMsg, StartTalk, SystemVarSnapshot, TalkCue,
    TalkDone, TalkEndReason, TalkHandle, TalkId, TimePoint,
};
use crate::parallel_flow::FlowStrict;
use crate::strict::StrictHooks;
use crate::strict_tap::{StrictLedger, StrictTap, StrictTrace};
use areka_actor::{ActorCarriers, run_inbox, spawn_actor_reused};
use areka_talk::PARALLEL_COMMAND;
use dola::cue::{BarrierKind, CuePlayer, CuePlayerState, CueSink, StepOutcome};

/// per-talk transient を起動し、`Tick`/`Close` の投函端と join ハンドルを返す。
///
/// talk ごとに名前 `sakura-talk-{talk_id}` のアクターを `carriers` のスレッドの上で起こし
/// （[`spawn_actor_reused`]）、spawn 直後に [`SakuraMsg::Start`]`(start)` を返された `Sender` へ
/// **自己投函**する（投函経路は inbox 一貫・単一 inbox の全順序で `Start` 先行を保証）。
/// 呼び出し元へは [`TalkHandle`]`{inbox, actor}` を返し、以降 kanade/テストは inbox へ
/// `Tick`/`Close` のみ送る。
///
/// `sinks` は演者非依存の単一出力契約 [`CueSink`] の可変長列で、初回 `Tick` 時に
/// [`CuePlayer`] へ**登録順のまま**登録され、以降 broadcast で全 cue を受ける（どの action を
/// 演じるかは演者側 relevance の責務）。順序が broadcast 順を決めるため
/// 呼び出し側（ghost の boot 結線）が決定論的な登録順を与える。
///
/// `system_vars` は **talk 起動時に ghost から手渡される名前→値の凍結スナップショット**
/// （プロパティシステム読み口の凍結像）で、`Start` 受領時のコンパイルへそのまま渡す。
/// sakura は値源を所有せず（永続化層・SHIORI・OS 環境を直接読まない）このスナップショットを
/// 参照するだけである（スナップショットは `StartTalk` でなく talk 起動境界で手渡す）。
///
/// `done` は talk からの**完了通知ポート**（呼び出し側 inbox への変換投函）。境界は
/// `D: From<TalkDone> + From<ChoiceWaiting>` で、[`TalkDone`]（通算高々 1 回）と
/// [`ChoiceWaiting`]（選択待ち成立）が**同一ポート**を流れる——同一 talk についての
/// 「選択待ち成立」と「再生完了」の因果順が単一 FIFO で保存される（別チャンネルへ分離しない）。
///
/// `strict` はゴースト名と判定の束。`start.strict` が真でこれが在るときだけ、
/// 印付きの読み → 控え付きの走査をし、実の sink を全部 [`StrictTap`] で覆って合図の順に記録する。
/// それ以外は今の道を 1 つも変えない。
///
/// # Preconditions
///
/// `done` の受信端が生存している（kanade or テスト）。
///
/// # Postconditions
///
/// 終端・中断のいずれでも `TalkDone`（`D` へ変換して）を高々 1 回 `done` へ送り
/// body 復帰（スレッドは次の talk を待つ）。受信端が既に drop 済みなら送信は `Err` になるが、
/// `error!` を記録して黙殺せず talk を終える（受信端不在は致命ではない）。
pub fn spawn_talk_on<D>(
    carriers: &ActorCarriers,
    start: StartTalk,
    done: Sender<D>,
    sinks: Vec<Box<dyn CueSink + Send>>,
    system_vars: SystemVarSnapshot,
    strict: Option<StrictHooks>,
) -> TalkHandle
where
    D: From<TalkDone> + From<ChoiceWaiting> + Send + 'static,
{
    let talk_id = start.talk_id;
    let name = format!("sakura-talk-{}", talk_id.0);

    let (inbox, actor) = spawn_actor_reused::<SakuraMsg, _>(carriers, &name, move |rx| {
        // 演者 sink（Send 境界付き＝thread へ move 可）を register 順のまま保持する。
        // 初回 Tick で刻印済み台本の CuePlayer へ broadcast 登録する。
        let mut handle = talk_handler(sinks, system_vars, done, strict);
        run_inbox::<SakuraMsg, std::convert::Infallible>(rx, move |msg| Ok(handle(msg)));
    });

    // spawn 直後に Start を自己投函する。
    // 送信失敗はアクタースレッドが既に消えている場合のみ（通常不到達）。ログして継続。
    if inbox.send(SakuraMsg::Start(start)).is_err() {
        tracing::error!(actor = %name, "failed to self-post Start; actor thread gone");
    }

    TalkHandle { inbox, actor }
}

/// プロセスで 1 つの talk のスレッドの持ち主の上で [`spawn_talk_on`] を呼ぶ。
pub fn spawn_talk<D>(
    start: StartTalk,
    done: Sender<D>,
    sinks: Vec<Box<dyn CueSink + Send>>,
    system_vars: SystemVarSnapshot,
    strict: Option<StrictHooks>,
) -> TalkHandle
where
    D: From<TalkDone> + From<ChoiceWaiting> + Send + 'static,
{
    static CARRIERS: LazyLock<ActorCarriers> = LazyLock::new(ActorCarriers::new);
    spawn_talk_on(&CARRIERS, start, done, sinks, system_vars, strict)
}

/// [`spawn_talk`] の talk スレッドが inbox の 1 通ずつを捌く口（同じ駆動）を、呼んだスレッドの上に作る。
///
/// 戻りが `Break` なら talk は終わった。strict の記録は捌いたスレッドで書かれるので、記録を
/// そのスレッドで捕える試験が talk スレッドを起こさずに同じ駆動を回すために使う。
pub fn talk_handler<D>(
    sinks: Vec<Box<dyn CueSink + Send>>,
    system_vars: SystemVarSnapshot,
    done: Sender<D>,
    strict: Option<StrictHooks>,
) -> impl FnMut(SakuraMsg) -> ControlFlow<()>
where
    D: From<TalkDone> + From<ChoiceWaiting> + Send + 'static,
{
    let mut driver = TalkDriver::new(sinks, system_vars, done, strict);
    move |msg| driver.handle(msg)
}

/// 1 talk の駆動状態機械（body ローカル・他 talk と共有しない）。
///
/// `Start` 受領で `Armed`（コンパイル済み台本を保持・アンカー未刻印）へ、初回 `Tick` で
/// アンカーを刻印して `Driving`（[`CuePlayer`] を保持）へ遷移する。全終端経路は phase を
/// [`TalkPhase::Idle`] へ差し替えて `Break` する（高々 1 回の唯一機構）。
enum TalkPhase {
    /// `Start` 未受領（初期）。終端後もこの状態へ戻す（phase 差し替えの受け皿）。
    Idle,
    /// `Start` 受領・初回 `Tick` 前。アンカー刻印待ちのコンパイル済み台本を保持する。
    Armed {
        /// talk 相関 ID（全出力へ対応付け）。
        talk_id: TalkId,
        /// コンパイル済み台本（アンカー未刻印・初回 Tick で刻印する）。
        sheet: CueSheet,
        /// コンパイル時点で確定した終端理由（自然終端で返す reason）。
        end: TalkEndReason,
    },
    /// 初回 `Tick` 後・駆動中。刻印済みアンカーで構築した [`CuePlayer`] を保持する。
    Driving {
        /// talk 相関 ID。
        talk_id: TalkId,
        /// cue 再生ランタイム（broadcast・完了 horizon・バリア seam を内包）。
        player: CuePlayer,
        /// 終端理由（自然終端で返す reason）。
        end: TalkEndReason,
    },
}

/// per-talk 駆動アクター本体。[`TalkPhase`] スロットと未登録の演者 sink を保持し、cue 再生の
/// 制御（配送・状態機械・完了）は [`CuePlayer`] へ委譲する（自前実装しない）。
///
/// 再生は 4 つの手で進める: 始める（[`begin`](Self::begin)）・次の時刻（[`next_due`](Self::next_due)）・
/// 1 件進める（[`step`](Self::step)）・後始末（[`settle`](Self::settle)）。
pub(crate) struct TalkDriver<D> {
    /// 駆動状態機械。
    phase: TalkPhase,
    /// 受けた `Tick` の時刻の最大値（区切りが解けたときに同じ時刻で進め直すのに使う）。
    last_tick: Option<TimePoint>,
    /// 初回 `Tick` で [`CuePlayer`] へ登録する演者 sink（register 順＝呼び出し側が与える broadcast 順）。
    /// 初回 `Tick` で drain して CuePlayer へ move する（それ以降は空）。
    sinks: Vec<Box<dyn CueSink + Send>>,
    /// talk 起動時に ghost から手渡された名前→値の凍結スナップショット。
    /// `Start` 受領時のコンパイルへ参照渡しする（sakura は値源を所有しない）。
    system_vars: SystemVarSnapshot,
    /// `TalkDone` の届け先（呼び出し側 inbox への変換投函）。
    done: Sender<D>,
    /// 現在の選択待ちバリアについて [`ChoiceWaiting`] を送出済みか（一度きり検出）。
    ///
    /// `WaitingForChoice` へ遷移した tick で `true` にし、以降の tick では再送しない
    /// （`CuePlayer` は待機中 tick を早期 return するため状態は待機のまま維持される）。
    /// 解決の後も戻さない——compile は talk あたり高々 1 個の選択待ちバリアしか発行しない。
    choice_notified: bool,
    /// 前のトークの選択待ちを引き継いだトークなら `Some`。中身は再生機へ渡す前の選択肢で、
    /// 初回 `Tick` で渡した後は空になる。
    carried: Option<Vec<PendingChoice>>,
    /// 引き継いだトークへ届いた選択の ID（選択待ちの区切りで使う）。
    picked: Option<String>,
    /// ゴースト名と判定の束（strict の台本でなければ使わない）。
    strict_hooks: Option<StrictHooks>,
    /// strict の talk の `Start` 受領から初回 `Tick` まで: 合図ごとの位置と台本（覆いを作る材料・ゴースト名は控えの台帳が持つ）。
    strict_arm: Option<(Vec<Option<Range<usize>>>, String)>,
    /// strict の talk の残りの控え（覆いと分け持つ）。自然な終わりで記録し、打ち切りでは捨てる。
    strict_ledger: Option<Rc<RefCell<StrictLedger>>>,
    /// まだ始まっていないパラレルの区間の表（始まる順）。
    sections: VecDeque<CueSheet>,
    /// strict の talk の、台本と区間ごとの控え（`sections` と同じ並び）。
    section_strict: Option<(String, VecDeque<StrictTrace>)>,
    /// 直前に配った区間を始める合図の発火時刻（[`take_section`](Self::take_section) が取り出す）。
    section_mark: Rc<Cell<Option<TimePoint>>>,
}

impl<D> TalkDriver<D>
where
    D: From<TalkDone> + From<ChoiceWaiting>,
{
    pub(crate) fn new(
        sinks: Vec<Box<dyn CueSink + Send>>,
        system_vars: SystemVarSnapshot,
        done: Sender<D>,
        strict_hooks: Option<StrictHooks>,
    ) -> Self {
        Self {
            phase: TalkPhase::Idle,
            last_tick: None,
            sinks,
            system_vars,
            done,
            choice_notified: false,
            carried: None,
            picked: None,
            strict_hooks,
            strict_arm: None,
            strict_ledger: None,
            sections: VecDeque::new(),
            section_strict: None,
            section_mark: Rc::default(),
        }
    }

    /// inbox メッセージ 1 件を処理し、`run_inbox` 用の `ControlFlow` を返す。
    fn handle(&mut self, msg: SakuraMsg) -> ControlFlow<()> {
        match msg {
            SakuraMsg::Start(start) => self.on_start(start),
            SakuraMsg::Tick(t) => self.on_tick(t),
            SakuraMsg::Close => self.on_close(),
            SakuraMsg::ResolveChoice { id } => {
                self.resolve_choice(id);
                self.settle()?;
                self.advance()
            }
            SakuraMsg::ReleaseWait { talk_id, at } => {
                self.release_wait(talk_id, at);
                self.advance()
            }
            SakuraMsg::KeepChoiceWait { reply } => {
                if reply.send(self.keep_choices()).is_err() {
                    tracing::error!("KeepChoiceWait reply receiver dropped");
                }
                ControlFlow::Continue(())
            }
        }
    }

    /// `Start` 受領: parse → compile。空 sheet なら即 `TalkDone`→`Break`、非空 sheet なら
    /// `Armed`（アンカー刻印待ち）へ遷移して継続（刻印・CuePlayer 構築は初回 `Tick`）。
    pub(crate) fn on_start(&mut self, start: StartTalk) -> ControlFlow<()> {
        // Start 二重受領は error!＋無視（プロトコル異常・非 panic）。
        if !matches!(self.phase, TalkPhase::Idle) {
            tracing::error!("duplicate Start received; ignoring");
            return ControlFlow::Continue(());
        }

        let StartTalk {
            script,
            talk_id,
            // 出どころは運ぶだけで再生の層は解釈しない。
            origin: _,
            // strict の印は再生の振る舞いを変えない。記録するかだけを決める。
            strict,
            meta,
            kind: _,
        } = start;
        let carry = meta.choice_carry;

        // talk 起動時に手渡された凍結スナップショットを参照してコンパイルする。
        // sakura は値源を所有せず、この凍結像だけを見る（provider 差替で本層は無改変＝差替シーム）。
        let compiled = match self.strict_hooks.as_ref().filter(|_| strict) {
            // strict: 印付きの読み → 控え付きの走査（合図の列は `compile` と同じ）。
            Some(hooks) => {
                let reads = areka_parsers::sakura::parse_noted(&script);
                let (compiled, trace, sections) = compile_strict(
                    &reads,
                    &self.system_vars,
                    hooks.judges.as_ref(),
                    carry.as_deref(),
                );
                let ledger = StrictLedger::new(hooks.ghost.clone(), &script, trace.pending);
                self.strict_ledger = Some(Rc::new(RefCell::new(ledger)));
                if !sections.is_empty() {
                    self.section_strict = Some((script.clone(), sections.into()));
                }
                self.strict_arm = Some((trace.cue_spans, script));
                compiled
            }
            // 上流パーサで Instruction 列へ変換（再パースしない）→ 純粋コンパイル。
            None => compile_carrying(
                &areka_parsers::sakura::parse(&script),
                &self.system_vars,
                carry.as_deref(),
            ),
        };
        self.carried = carry.map(|carry| carry.choices);
        self.sections = compiled.sections.into();

        // 空 sheet: 時間軸駆動せず即終端。end は Ended 固定でなく compiled.end
        // （裸の `\-` は空 sheet＋Quit）。
        if compiled.sheet.is_empty() {
            // 合図の無い strict の台本: 控えは全部「最後の合図より後ろ」なので終わりの前に記録する。
            self.finish_strict();
            self.send_done(talk_id, compiled.end, false);
            return ControlFlow::Break(());
        }

        // 非空 sheet: 刻印は初回 Tick に遅延（アンカー＝初回注入時刻）。台本を保持して継続。
        self.phase = TalkPhase::Armed {
            talk_id,
            sheet: compiled.sheet,
            end: compiled.end,
        };
        ControlFlow::Continue(())
    }

    /// `Tick(t)` 受領: 初回なら始め、時刻の来た項目を全部進める。
    ///
    /// 状態未確定（`Idle`＝`Start` 未受領・投函経路上は非到達の防御枝）なら no-op で `Continue`。
    fn on_tick(&mut self, t: TimePoint) -> ControlFlow<()> {
        if matches!(self.phase, TalkPhase::Idle) {
            tracing::error!("Tick received before Start; ignoring");
            return ControlFlow::Continue(());
        }
        self.last_tick = self.last_tick.max(Some(t));
        self.begin(t)?;
        self.advance()
    }

    /// 最後に受けた `Tick` の時刻までに来た項目を、1 件ずつ全部進める。
    fn advance(&mut self) -> ControlFlow<()> {
        let Some(now) = self.last_tick else {
            return ControlFlow::Continue(());
        };
        while self.next_due().is_some_and(|due| due <= now) {
            match self.step(now) {
                StepOutcome::Delivered | StepOutcome::Passed => {}
                StepOutcome::Barrier | StepOutcome::Completed => self.settle()?,
                StepOutcome::Idle => break,
            }
        }
        ControlFlow::Continue(())
    }

    /// 始める手: 初回 `Tick` を待つ talk の起点を `now` に押し、再生機を作って受け口を登録する。
    ///
    /// 合図はまだ配らない。初回 `Tick` を待っていなければ何もしない。再生機を作れなければ
    /// `TalkDone{Interrupted}` を送って `Break`。
    pub(crate) fn begin(&mut self, now: TimePoint) -> ControlFlow<()> {
        let (talk_id, sheet, end) = match std::mem::replace(&mut self.phase, TalkPhase::Idle) {
            TalkPhase::Armed {
                talk_id,
                sheet,
                end,
            } => (talk_id, sheet, end),
            phase => {
                self.phase = phase;
                return ControlFlow::Continue(());
            }
        };
        // 相対 start_time は書き換えず、その上にアンカーが載る。
        let sheet = sheet.with_absolute_start_time(now);
        let mut player = match CuePlayer::from_sheet(&sheet) {
            Ok(player) => player,
            Err(e) => {
                tracing::error!(talk_id = talk_id.0, error = %e, "cue player not built; ending talk");
                self.send_done(
                    talk_id,
                    TalkEndReason::Interrupted,
                    end == TalkEndReason::Quit,
                );
                return ControlFlow::Break(());
            }
        };
        // 演者 sink を broadcast 登録（register 順: surface, text）。strict の talk は
        // 実の sink を全部覆いへ入れ、覆い 1 つを登録する（覆いが登録順のまま配る）。
        match (self.strict_arm.take(), &self.strict_ledger) {
            (Some((cue_spans, script)), Some(ledger)) => {
                player.register_sink(Box::new(StrictTap::new(
                    std::mem::take(&mut self.sinks),
                    cue_spans,
                    &script,
                    Rc::clone(ledger),
                )));
            }
            _ => {
                for sink in self.sinks.drain(..) {
                    player.register_sink(sink);
                }
            }
        }
        if !self.sections.is_empty() {
            player.register_sink(Box::new(SectionMark(Rc::clone(&self.section_mark))));
        }
        if let Some(choices) = &mut self.carried {
            player.seed_choices(std::mem::take(choices));
        }
        self.phase = TalkPhase::Driving {
            talk_id,
            player,
            end,
        };
        ControlFlow::Continue(())
    }

    /// 次に進む時刻。始まっていない・区切りで待っている・終わった talk は `None`。
    pub(crate) fn next_due(&self) -> Option<TimePoint> {
        match &self.phase {
            TalkPhase::Driving { player, .. } => player.next_due(),
            TalkPhase::Armed { .. } | TalkPhase::Idle => None,
        }
    }

    /// 時刻 `now` までに来た項目を 1 件だけ進める。
    ///
    /// `Barrier` か `Completed` が返ったら、呼び手は続けて [`settle`](Self::settle) を呼ぶ。
    pub(crate) fn step(&mut self, now: TimePoint) -> StepOutcome {
        match &mut self.phase {
            TalkPhase::Driving { player, .. } => player.step(now),
            TalkPhase::Armed { .. } | TalkPhase::Idle => StepOutcome::Idle,
        }
    }

    /// 直前の [`step`](Self::step) が区間を始める合図を配っていれば、その発火時刻と、始める区間の表と
    /// strict の材料を返す。合図は書いた順に 1 回ずつ配られるので、n 番目の合図が n 番目の区間に当たる。
    pub(crate) fn take_section(&mut self) -> Option<(TimePoint, CueSheet, Option<FlowStrict<'_>>)> {
        let origin = self.section_mark.take()?;
        let sheet = self.sections.pop_front()?;
        let strict = match (&self.strict_hooks, &mut self.section_strict) {
            (Some(hooks), Some((script, traces))) => traces.pop_front().map(|trace| FlowStrict {
                ghost: hooks.ghost.clone(),
                script,
                trace,
            }),
            _ => None,
        };
        Some((origin, sheet, strict))
    }

    /// 最初の刻みを待つ台本の合図の数（始まった後と終わった後は 0）。
    pub(crate) fn armed_cues(&self) -> usize {
        match &self.phase {
            TalkPhase::Armed { sheet, .. } => sheet.cues().len(),
            TalkPhase::Driving { .. } | TalkPhase::Idle => 0,
        }
    }

    /// 後始末の手: 占有 horizon 到達（[`CuePlayer::is_completed`]）なら `TalkDone{end}` を送出し
    /// `Break`、未完了なら選択待ちの成立を知らせて `Continue`。
    ///
    /// 引き継いだトークで選択が届いていて選択待ちの区切りに着いていれば、待ちを知らせずにその選択で
    /// 解く。区切りの後ろは進めず、[`next_due`](Self::next_due) が答えて呼び手が進める。
    pub(crate) fn settle(&mut self) -> ControlFlow<()> {
        let TalkPhase::Driving {
            talk_id,
            player,
            end,
        } = &mut self.phase
        else {
            return ControlFlow::Continue(());
        };
        let (talk_id, end) = (*talk_id, *end);
        if player.is_completed() {
            // 受け口は終わりを知らせる**前**に落とす——受け口が落ちる時に送る最後の合図（中断の旗の
            // TalkEnded）を TalkDone より前に並べ、TalkDone を受けた側が次の手を打つ前にこのトークの
            // 終わりが各層へ届いているようにするため。
            // strict の残りの控え（最後の合図より後ろの命令の誤り）も終わりの前に記録する。
            self.finish_strict();
            self.phase = TalkPhase::Idle;
            self.send_done(talk_id, end, false);
            return ControlFlow::Break(());
        }
        if matches!(player.state(), CuePlayerState::WaitingForChoice)
            && let Some(id) = self.picked.take()
        {
            resolve_picked(talk_id, player, &id);
        }
        self.notify_choice_waiting_if_newly_waiting();
        ControlFlow::Continue(())
    }

    /// 選択待ちバリアの成立（[`CuePlayerState::WaitingForChoice`] 遷移）を**一度きり**検出し、
    /// [`ChoiceWaiting`] を done ポートへ送出する。
    ///
    /// 通知の真実源は**再生層**（[`CuePlayer`]）であり、本メソッドは検出時点の player から
    /// 3 つの事実をその場で写し取って送る:
    ///
    /// - **候補選択肢 ID 列**: [`CuePlayer::pending_choices`] の表示順（照合は下流。talk 側
    ///   [`CuePlayer::resolve_choice`] の id 照合は二重防御として温存する）。
    /// - **表示完了時刻**: [`CuePlayer::occupancy_horizon`]（アンカー込みの絶対値＝duration 権威）。
    ///   注入 Tick の現在時刻ではない——タイムアウト計測の起点に再生層以外の時間基準を持ち込まない。
    /// - **タイムアウト指令**: [`BarrierKind::WaitForChoice`] の `timeout` をそのまま搬送する
    ///   （写像も既定値の適用も本層では行わない）。
    ///
    /// 二重送出は [`choice_notified`](Self::choice_notified) が塞ぐ。送信失敗は `error!` を記録して
    /// 黙殺せず、talk は終端させない（`TalkDone` 送出と同規律・受信端不在は致命ではない）。
    ///
    /// 送った**後**に、登録された受け口へ選択待ちの始まり（[`CuePlayer::announce_choice_wait`]）を
    /// 1 回配る。押下の選択は始まりを受けた UI から
    /// `ChoiceWaiting` と同じ dispatcher の inbox へ送られるので、この順なら選択は必ず待ちの後に
    /// kanade へ着く。再生器の状態の移りの中では配らない（`ChoiceWaiting` より先に文字の層へ着く）。
    fn notify_choice_waiting_if_newly_waiting(&mut self) {
        let TalkPhase::Driving {
            talk_id, player, ..
        } = &mut self.phase
        else {
            return;
        };
        let talk_id = *talk_id;
        if self.choice_notified || !matches!(player.state(), CuePlayerState::WaitingForChoice) {
            return;
        }

        let choice_ids: Vec<String> = player
            .pending_choices()
            .iter()
            .map(|choice| choice.id.clone())
            .collect();
        let timeout_directive = match player.current_barrier() {
            Some(BarrierKind::WaitForChoice { timeout }) => *timeout,
            other => {
                // 非到達（`WaitingForChoice` は `WaitForChoice` バリアでのみ成立する）。黙って
                // 既定へ倒さず記録したうえで「未指定」として搬送する（防御枝）。
                tracing::warn!(
                    talk_id = talk_id.0,
                    barrier = ?other,
                    "WaitingForChoice なのに WaitForChoice バリアではない; タイムアウト指令を未指定として扱う"
                );
                None
            }
        };
        let display_end = player.occupancy_horizon();

        let waiting = ChoiceWaiting {
            talk_id,
            choice_ids,
            display_end,
            timeout_directive,
        };
        tracing::info!(
            talk_id = talk_id.0,
            choice_count = waiting.choice_ids.len(),
            display_end = %display_end,
            timeout_directive = ?timeout_directive.map(tracing::field::display),
            "choice barrier reached; notifying ChoiceWaiting"
        );
        if self.done.send(D::from(waiting)).is_err() {
            tracing::error!(talk_id = talk_id.0, "ChoiceWaiting done receiver dropped");
        }
        player.announce_choice_wait();
        self.choice_notified = true;
    }

    /// `Close` 受領: 進行中の再生を即時停止し、中断 ACK を返す。
    ///
    /// `Driving` なら [`CuePlayer`] を落として残 entry を捨ててから（未発火 cue は sink へ届かない）、
    /// `Armed`（初回 Tick 前）なら直接、`TalkDone{Interrupted}` を送出し
    /// `Break` する。phase は取り出しで Idle へ差し替わるため二度目の ACK は不能（通算高々 1 回）。
    /// `Idle`（`Start` 前の防御枝・自然終端後は既に body が終わっていて Close 未達）は
    /// 二度目の TalkDone を送らずログのみ。
    ///
    /// いずれの場面でも、止めた時点の状態が持ち回っている終わり方（[`TalkEndReason::Quit`]＝
    /// 台本が `\-` で終了を予約している）を読み、`quit_reserved` として完了通知に載せる。
    /// 終わり方そのものは `Interrupted` のままで種類は増やさず、予約を終了へ結び付けるかどうかは
    /// 運行の側（areka-kanade）が判断する。
    fn on_close(&mut self) -> ControlFlow<()> {
        match std::mem::replace(&mut self.phase, TalkPhase::Idle) {
            TalkPhase::Driving {
                talk_id,
                player,
                end,
                ..
            } => {
                // 落として残 entry を捨てる（以降配送しない）。受け口は中断の知らせの**前**に
                // 落とす（最後の合図を知らせより前に並べる・自然終端と同じ理由）。
                drop(player);
                self.send_done(
                    talk_id,
                    TalkEndReason::Interrupted,
                    end == TalkEndReason::Quit,
                );
                ControlFlow::Break(())
            }
            TalkPhase::Armed { talk_id, end, .. } => {
                // 初回 Tick 前の中断: CuePlayer 未構築。ACK のみ返す。
                self.send_done(
                    talk_id,
                    TalkEndReason::Interrupted,
                    end == TalkEndReason::Quit,
                );
                ControlFlow::Break(())
            }
            TalkPhase::Idle => {
                // 状態未確定での Close（Start 前の防御枝・投函経路上は通常非到達）。
                // 二度目の TalkDone を送らずログのみ（通算高々 1 回）。
                tracing::debug!("Close received without active playback state; no ACK sent");
                ControlFlow::Break(())
            }
        }
    }

    /// 選択待ち（barrier）で止まった talk へ選択 id を投入する型付き口。解決入力の唯一の到達点であり、
    /// [`CuePlayer::resolve_choice`] を外部から直接呼ぶ経路は存在しない（アクター内に閉じる）。
    ///
    /// 区切りの後ろは進めない。呼び手が最後に受けた時刻のまま進める（時刻はずらさず、次 Tick を
    /// 待たない）。id の不一致・待っていない時・初回 Tick 前・talk の不在は、`warn!` で記録して
    /// 状態を変えない。
    ///
    /// 前の選択待ちを引き継いだトークでは、どの状態で届いても捨てずに覚え、区切りの後始末
    /// （[`settle`](Self::settle)）で使う。kanade は送った時に待ちを終えているので、
    /// 捨てると終わらないトークになる。
    fn resolve_choice(&mut self, id: String) {
        if self.carried.is_some() {
            tracing::debug!(event = "carried_choice_picked", choice_id = %id, "choice picked on a carried wait");
            self.picked = Some(id);
            return;
        }
        match &mut self.phase {
            TalkPhase::Driving { player, .. } => {
                if player.resolve_choice(&id).is_none() {
                    tracing::warn!(
                        choice_id = %id,
                        "ResolveChoice: no matching pending choice (id mismatch or not waiting); continuing"
                    );
                }
            }
            TalkPhase::Armed { .. } => {
                tracing::warn!(
                    choice_id = %id,
                    "ResolveChoice received before playback started (Armed); ignoring"
                );
            }
            TalkPhase::Idle => {
                tracing::warn!(
                    choice_id = %id,
                    "ResolveChoice received with no active talk (Idle); ignoring"
                );
            }
        }
    }

    /// 受け口へ選択待ちを残すと知らせ、残っている選択肢を返す。
    ///
    /// 開始の前は知らせる待ちが無いので、空の列だけを返す。待ちの状態は変えない。
    pub(crate) fn keep_choices(&mut self) -> Vec<PendingChoice> {
        match &mut self.phase {
            TalkPhase::Driving { player, .. } => {
                player.announce_choice_wait_kept();
                player.pending_choices().to_vec()
            }
            TalkPhase::Armed { .. } => {
                for sink in &mut self.sinks {
                    sink.choice_wait_kept();
                }
                self.carried.clone().unwrap_or_default()
            }
            TalkPhase::Idle => Vec::new(),
        }
    }

    /// 知らせの処理を待つ区切りを `at` に解く。区切りの後ろは進めない（呼び手が進める）。
    ///
    /// 今のトークと番号が違う解き（置き換えられた古いトークへの指示）は捨てて `debug!` を 1 行残す。
    /// 区切りより先に届いた解きは [`CuePlayer::resolve_release`] が覚える。
    fn release_wait(&mut self, talk_id: TalkId, at: TimePoint) {
        match &mut self.phase {
            TalkPhase::Driving {
                talk_id: current,
                player,
                ..
            } if *current == talk_id => {
                player.resolve_release(at);
            }
            TalkPhase::Armed {
                talk_id: current, ..
            } if *current == talk_id => {
                // 区切りは初回 Tick より後にしか出ない合図から解かれるので、ここへは来ない。
                tracing::warn!(
                    event = "release_wait_before_start",
                    talk_id = talk_id.0,
                    "ReleaseWait received before playback started (Armed); ignoring"
                );
            }
            phase => {
                let current = match phase {
                    TalkPhase::Driving { talk_id, .. } | TalkPhase::Armed { talk_id, .. } => {
                        Some(talk_id.0)
                    }
                    TalkPhase::Idle => None,
                };
                tracing::debug!(
                    event = "release_wait_stale",
                    talk_id = talk_id.0,
                    current_talk_id = ?current,
                    "stale ReleaseWait discarded"
                );
            }
        }
    }

    /// strict の talk の残りの控えを全部記録する（自然な終わりだけ。打ち切りは呼ばずに捨てる）。
    /// strict でなければ何もしない。
    fn finish_strict(&mut self) {
        if let Some(ledger) = self.strict_ledger.take() {
            ledger.borrow_mut().finish();
        }
    }

    /// `TalkDone{reason, quit_reserved}` を送出する（受信端 drop は error ログ・黙殺しない）。
    ///
    /// `quit_reserved` は中断のとき、止めた時点で台本が終了を予約していたか（呼び出し側が phase の
    /// 終わり方から判定する）。自然終端では `false`。
    fn send_done(&self, talk_id: TalkId, reason: TalkEndReason, quit_reserved: bool) {
        let done = TalkDone {
            talk_id,
            reason,
            quit_reserved,
        };
        if self.done.send(D::from(done)).is_err() {
            tracing::error!(
                talk_id = talk_id.0,
                ?reason,
                "TalkDone done receiver dropped"
            );
        }
    }
}

/// 選択待ちの区切りを `id` で解く。列に無ければ `error!` を残し、列の先頭で解く。
fn resolve_picked(talk_id: TalkId, player: &mut CuePlayer, id: &str) {
    if player.resolve_choice(id).is_some() {
        return;
    }
    let first = player.pending_choices().first().map(|c| c.id.clone());
    tracing::error!(
        event = "carried_choice_missing",
        talk_id = talk_id.0,
        choice_id = %id,
        resolved_with = ?first,
        "picked choice is not in the waiting list; resolving with the first one"
    );
    if let Some(first) = first {
        player.resolve_choice(&first);
    }
}

/// 主の再生機に最後に登録する受け手。区間を始める合図の発火時刻を控える。
struct SectionMark(Rc<Cell<Option<TimePoint>>>);

impl CueSink for SectionMark {
    fn emit(&mut self, cue: TalkCue) {
        let carrier = cue.command.as_command_carrier();
        if carrier.is_some_and(|(name, args)| name == PARALLEL_COMMAND && args == ["1"]) {
            self.0.set(Some(cue.fire_time));
        }
    }
}

#[cfg(test)]
#[path = "drive_carry_tests.rs"]
mod carry_tests;
#[cfg(test)]
#[path = "drive_choice_tests.rs"]
mod choice_tests;
#[cfg(test)]
#[path = "drive_choice_timeout_tests.rs"]
mod choice_timeout_tests;
#[cfg(test)]
#[path = "drive_choice_wait_began_tests.rs"]
mod choice_wait_began_tests;
#[cfg(test)]
#[path = "drive_delivery_tests.rs"]
mod delivery_tests;
#[cfg(test)]
#[path = "drive_lifecycle_tests.rs"]
mod lifecycle_tests;
#[cfg(test)]
#[path = "drive_release_tests.rs"]
mod release_tests;
#[cfg(test)]
#[path = "drive_strict_tests.rs"]
mod strict_tests;
#[cfg(test)]
#[path = "drive_test_support.rs"]
pub(crate) mod test_support;
