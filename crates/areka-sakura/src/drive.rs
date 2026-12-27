//! 再生駆動層（drive）— 主のトーク 1 本の駆動と、それだけを回すアクターの起動・自己投函。
//!
//! 本番の再生は、配送（areka-ghost の dispatcher）のスレッドが [`Playback`] を直に呼んで行い、駆動
//! （[`TalkDriver`]）はその中で動く。[`spawn_talk`]・[`talk_handler`] は、トーク 1 本だけを回す包みで、
//! 配送を通さない試験が使う。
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
//! - `Start` 受領時に上流 [`areka_parsers::sakura::parse_noted`] → [`crate::compile`] で
//!   コンパイル済み台本 [`CueSheet`] を得る（アンカー未刻印）。空 sheet は時間軸駆動せず
//!   即 [`TalkDone`] を返す（裸 `\-` は空 sheet＋Quit）。
//! - **初回 `Tick(t)` で絶対開始時刻を刻印する**: talk の再生開始時刻（＝初回注入時刻 `t`）を
//!   [`CueSheet::with_absolute_start_time`] でアンカーとして焼き込み、刻印済み台本から
//!   [`CuePlayer`] を構築して両演者 sink を **broadcast** 登録する。各 cue の絶対発火時刻は
//!   `アンカー + 相対 start_time`＝異なる時刻に再生開始した同一台本は異なる絶対発火時刻で
//!   配送される（配送時導出は desync を招くので禁忌）。
//! - 以降の `Tick(t)` は [`Playback::tick`] が受け、次の時刻が来ている間 [`CuePlayer::step`] を 1 件ずつ
//!   呼ぶ（broadcast fan-out は CuePlayer が担う）。
//!   完了は [`CuePlayer::is_completed`]（占有 horizon gated）で検知し [`TalkDone`] を返す
//!   （entry 枯渇でなく horizon 到達で完了するので早期終了しない）。
//!
//! # 高々 1 回の唯一機構
//!
//! [`TalkDriver`] は [`TalkPhase`] の所有権スロットを保持し、全終端経路は「phase を
//! [`TalkPhase::Idle`] へ差し替え → `done.send(D::from(TalkDone))` → 直後に `Break`」か、駆動を
//! 使い切る [`TalkDriver::close`] で実装する。[`Playback`] は終わった駆動を落とすので、二度目の
//! TalkDone は構造的に不能である。
//!
//! # talk のスレッド
//!
//! [`spawn_talk`] の body は、終わっても残るスレッド（[`areka_actor::ActorCarriers`]）の上で回す。
//! talk ごとに OS のスレッドを起こすと、Windows がプロセスに載っている DLL のスレッドごとの領域
//! （GPU のドライバの DLL で数十 KB）を talk のたびにヒープから取って返し、待機のヒープの
//! 高水位を押し上げるため。

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ops::{ControlFlow, Range};
use std::rc::Rc;
use std::sync::LazyLock;
use std::sync::mpsc::Sender;

use crate::break_position::BreakTrail;
use crate::compile::{compile_reads, compile_strict};
use crate::contract::{SakuraMsg, SystemVarSnapshot, TalkHandle};
use crate::parallel_flow::FlowStrict;
use crate::playback::{MainStart, Playback};
use crate::strict::StrictHooks;
use crate::strict_tap::{StrictLedger, StrictTap, StrictTrace};
use areka_actor::{ActorCarriers, run_inbox, spawn_actor_reused};
use areka_talk::{
    ChoiceWaiting, FlowId, PARALLEL_COMMAND, StartTalk, TalkDone, TalkEndReason, TalkId,
};
use dola::TimePoint;
use dola::cue::{
    BarrierKind, CuePlayer, CuePlayerState, CueSheet, CueSink, PendingChoice, StepOutcome, TalkCue,
};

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
    let mut talk = SoleTalk::new(sinks, system_vars, done, strict);
    move |msg| talk.handle(msg)
}

/// 主のトークを 1 本だけ [`Playback`] で再生する包み。
///
/// 台本の区間の流れは受け手なしで進む。主のトークが終われば、残りの区間を待たずに終わる。
struct SoleTalk<D> {
    playback: Playback<D>,
    /// `Start` を受けるまで持つ、主のトークの開始の材料。
    unstarted: Option<Unstarted>,
}

struct Unstarted {
    sinks: Vec<Box<dyn CueSink + Send>>,
    system_vars: SystemVarSnapshot,
    strict: Option<StrictHooks>,
}

impl<D> SoleTalk<D>
where
    D: From<TalkDone> + From<ChoiceWaiting>,
{
    fn new(
        sinks: Vec<Box<dyn CueSink + Send>>,
        system_vars: SystemVarSnapshot,
        done: Sender<D>,
        strict: Option<StrictHooks>,
    ) -> Self {
        Self {
            playback: Playback::new(done, Box::new(|_| {})),
            unstarted: Some(Unstarted {
                sinks,
                system_vars,
                strict,
            }),
        }
    }

    /// inbox メッセージ 1 件を処理し、`run_inbox` 用の `ControlFlow` を返す。
    fn handle(&mut self, msg: SakuraMsg) -> ControlFlow<()> {
        match msg {
            SakuraMsg::Start(start) => match self.unstarted.take() {
                Some(Unstarted {
                    sinks,
                    system_vars,
                    strict,
                }) => self.playback.start_main(MainStart {
                    start,
                    sinks,
                    section_sinks: Box::new(|_| Vec::new()),
                    system_vars,
                    strict,
                }),
                None => tracing::error!("duplicate Start received; ignoring"),
            },
            SakuraMsg::Tick(_) if self.unstarted.is_some() => {
                tracing::error!("Tick received before Start; ignoring");
            }
            SakuraMsg::Tick(now) => self.playback.tick(now),
            SakuraMsg::Close => {
                self.playback.close_main();
                return ControlFlow::Break(());
            }
            SakuraMsg::ResolveChoice { id } => self.playback.resolve_choice(&id),
            SakuraMsg::ReleaseWait { talk_id, at } => {
                self.playback.release(FlowId::Main(talk_id), at);
            }
        }
        if self.unstarted.is_some() || self.playback.has_main() {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    }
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
    /// 中断位置を求める材料（台本の全文を含む）。空でない表の talk だけが持つ。
    trail: Option<BreakTrail>,
    /// strict の talk の `Start` 受領から初回 `Tick` まで: 合図ごとの位置（覆いを作る材料・ゴースト名は控えの台帳が持つ）。
    strict_arm: Option<Vec<Option<Range<usize>>>>,
    /// strict の talk の残りの控え（覆いと分け持つ）。自然な終わりで記録し、打ち切りでは捨てる。
    strict_ledger: Option<Rc<RefCell<StrictLedger>>>,
    /// まだ始まっていないパラレルの区間の表（始まる順）。
    sections: VecDeque<CueSheet>,
    /// strict の talk の、区間ごとの控え（`sections` と同じ並び。strict でなければ空）。
    section_strict: VecDeque<StrictTrace>,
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
            sinks,
            system_vars,
            done,
            choice_notified: false,
            carried: None,
            picked: None,
            strict_hooks,
            trail: None,
            strict_arm: None,
            strict_ledger: None,
            sections: VecDeque::new(),
            section_strict: VecDeque::new(),
            section_mark: Rc::default(),
        }
    }

    /// `Start` 受領: parse → compile。空 sheet なら即 `TalkDone`→`Break`、非空 sheet なら
    /// `Armed`（アンカー刻印待ち）へ遷移して継続（刻印・CuePlayer 構築は初回 `Tick`）。
    pub(crate) fn on_start(&mut self, start: StartTalk) -> ControlFlow<()> {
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
        let reads = areka_parsers::sakura::parse_noted(&script);
        let compiled = match self.strict_hooks.as_ref().filter(|_| strict) {
            // strict: 控え付きの走査（合図の列は `compile_reads` と同じ）。
            Some(hooks) => {
                let (compiled, trace, sections) = compile_strict(
                    &reads,
                    &self.system_vars,
                    hooks.judges.as_ref(),
                    carry.as_deref(),
                );
                let ledger = StrictLedger::new(hooks.ghost.clone(), &script, trace.pending);
                self.strict_ledger = Some(Rc::new(RefCell::new(ledger)));
                self.section_strict = sections.into();
                self.strict_arm = Some(trace.cue_spans);
                compiled
            }
            None => compile_reads(&reads, &self.system_vars, carry.as_deref()),
        };
        self.carried = carry.map(|carry| carry.choices);
        self.sections = compiled.sections.into();

        // 空 sheet: 時間軸駆動せず即終端。end は Ended 固定でなく compiled.end
        // （裸の `\-` は空 sheet＋Quit）。
        if compiled.sheet.is_empty() {
            // 合図の無い strict の台本: 控えは全部「最後の合図より後ろ」なので終わりの前に記録する。
            self.finish_strict();
            self.send_done(talk_id, compiled.end, false, None);
            return ControlFlow::Break(());
        }
        let items = compiled.sheet.cues().len();
        self.trail = Some(BreakTrail::new(script, reads, compiled.marks, items));

        // 非空 sheet: 刻印は初回 Tick に遅延（アンカー＝初回注入時刻）。台本を保持して継続。
        self.phase = TalkPhase::Armed {
            talk_id,
            sheet: compiled.sheet,
            end: compiled.end,
        };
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
                    Some(0),
                );
                return ControlFlow::Break(());
            }
        };
        // 演者 sink を broadcast 登録（register 順: surface, text）。strict の talk は
        // 実の sink を全部覆いへ入れ、覆い 1 つを登録する（覆いが登録順のまま配る）。
        match (self.strict_arm.take(), &self.strict_ledger, &self.trail) {
            (Some(cue_spans), Some(ledger), Some(trail)) => {
                player.register_sink(Box::new(StrictTap::new(
                    std::mem::take(&mut self.sinks),
                    cue_spans,
                    trail.script(),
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
        let trace = self.section_strict.pop_front();
        let strict = match (&self.strict_hooks, &self.trail, trace) {
            (Some(hooks), Some(trail), Some(trace)) => Some(FlowStrict {
                ghost: hooks.ghost.clone(),
                script: trail.script(),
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
            self.send_done(talk_id, end, false, None);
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

    /// 進行中の再生を即時停止し、中断 ACK（`TalkDone{Interrupted}`）を 1 回返す。
    ///
    /// 止めた時点の状態が持ち回っている終わり方（[`TalkEndReason::Quit`]＝台本が `\-` で終了を
    /// 予約している）を読み、`quit_reserved` として完了通知に載せる。終わり方そのものは
    /// `Interrupted` のままで種類は増やさず、予約を終了へ結び付けるかどうかは運行の側
    /// （areka-kanade）が判断する。
    ///
    /// `last_tick` は再生が最後に進んだ時刻で、中断位置を求めるのに使う。
    pub(crate) fn close(mut self, last_tick: Option<TimePoint>) {
        let (talk_id, end, position) = match std::mem::replace(&mut self.phase, TalkPhase::Idle) {
            TalkPhase::Driving {
                talk_id,
                player,
                end,
            } => {
                let position = self.trail.as_ref().zip(last_tick).map(|(trail, now)| {
                    trail.position(player.unfinished_items(), now - player.origin())
                });
                // 受け口は中断の知らせの**前**に落とす（最後の合図を知らせより前に並べる・
                // 自然終端と同じ理由）。
                drop(player);
                (talk_id, end, position)
            }
            TalkPhase::Armed { talk_id, end, .. } => (talk_id, end, Some(0)),
            TalkPhase::Idle => return,
        };
        self.send_done(
            talk_id,
            TalkEndReason::Interrupted,
            end == TalkEndReason::Quit,
            position,
        );
    }

    /// 選択待ち（barrier）で止まった talk へ選択 id を投入する型付き口。解決入力の唯一の到達点であり、
    /// [`CuePlayer::resolve_choice`] を外部から直接呼ぶ経路は存在しない（アクター内に閉じる）。
    ///
    /// 区切りの後ろは進めない。呼び手が最後に受けた時刻のまま進める（時刻はずらさず、次 Tick を
    /// 待たない）。id の不一致・待っていない時・初回 Tick 前は、`warn!` で記録して状態を変えない。
    ///
    /// 前の選択待ちを引き継いだトークでは、どの状態で届いても捨てずに覚え、区切りの後始末
    /// （[`settle`](Self::settle)）で使う。kanade は送った時に待ちを終えているので、
    /// 捨てると終わらないトークになる。
    pub(crate) fn resolve_choice(&mut self, id: &str) {
        if self.carried.is_some() {
            tracing::debug!(event = "carried_choice_picked", choice_id = %id, "choice picked on a carried wait");
            self.picked = Some(id.to_string());
            return;
        }
        match &mut self.phase {
            TalkPhase::Driving { player, .. } => {
                if player.resolve_choice(id).is_none() {
                    tracing::warn!(
                        choice_id = %id,
                        "ResolveChoice: no matching pending choice (id mismatch or not waiting); continuing"
                    );
                }
            }
            TalkPhase::Armed { .. } | TalkPhase::Idle => {
                tracing::warn!(
                    choice_id = %id,
                    "ResolveChoice received before playback started (Armed); ignoring"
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
    pub(crate) fn release_wait(&mut self, talk_id: TalkId, at: TimePoint) {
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
    /// 終わり方から判定する）。自然終端では `false`。`break_position` も中断のときだけ在る。
    fn send_done(
        &self,
        talk_id: TalkId,
        reason: TalkEndReason,
        quit_reserved: bool,
        break_position: Option<usize>,
    ) {
        let done = TalkDone {
            break_position,
            ..TalkDone::new(talk_id, reason, quit_reserved)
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
pub(crate) mod strict_tests;
#[cfg(test)]
#[path = "drive_test_support.rs"]
pub(crate) mod test_support;
