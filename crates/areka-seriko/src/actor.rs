//! アクター駆動モジュール — inbox メッセージ・CueSink ブリッジ・停止経路・アクター本体。
//!
//! 受け口（単一の出力契約 [`dola::cue::CueSink`] を実装する [`SerikoSink`] ブリッジ）と inbox
//! メッセージ列挙（[`SerikoMsg`]）・停止経路（容量を保つ受け口）に加え、アクター本体の spawn
//! （[`spawn_seriko`]）・inbox ハンドラ（解釈→状態更新→発行を一本の経路で結ぶ）・
//! 単一発行点（[`emit_display`]）を持つ。
//!
//! # 一本の経路（解釈→状態→発行）
//!
//! [`spawn_seriko`] は解決テーブル・静的 bind 集合・出力先を受け、独立スレッド上で
//! 受信ループを回す。各発火は到着順（FIFO・単一スレッド）に
//! `cue_target_of` で分類され、Shell 系 `Emote{key}`（と別名を通さない `ShowSurface{id}`）が
//! 「解決（[`SurfaceResolver`]）→状態確定（[`ScopeStates::apply`]）→発行（[`emit_display`]）」の
//! 一本経路を通る。状態確定から表示指令発行までは単一関数 [`emit_display`] に集約され、時間駆動ループ（`seriko-loop`）の刻みも
//! 同じ発行点を使う。broadcast で seriko は全 cue を受け取るため、担当外
//! （非 Shell）・純粋 Wait の受信は「正常な担当外受信」＝良性 `debug!`＋skip（action を無視し
//! duration を honor）、名前形バルーン key（NameForm）は文字の層が読むので `debug!`＋skip、
//! 破損入力（Unresolved/Invalid=`error!`）などが真の異常（着せ替えの腕の記録は
//! `actor_bind.rs`）。いずれもループは継続する。停止は Close 受領・全 Sender drop の 2 経路。
//!
//! # 結線契約（受け口＝単一の出力契約）
//!
//! 演者非依存の**単一の出力契約** [`dola::cue::CueSink`] を実装する [`SerikoSink`] が
//! 差し込み口となる。`emit` は届いた [`TalkCue`] を [`SerikoMsg::Cue`] として専用 inbox（[`areka_actor::RetainedSender`]）
//! へ橋渡しする。ghost live-path も `CueSink` 注入で結線する（受け口は `CueSink` 1 つ・
//! broadcast＋演者側 relevance ゆえ役割別トレイトは要らない）。
//!
//! # 停止経路の形
//!
//! inbox は容量を保つ受け口（[`areka_actor::retained_channel`]）。停止は 2 経路——(1) [`SerikoMsg::Close`] 受領、(2) 全 [`SerikoSink`]
//! （＝全 `Sender`）drop による受信端の `RecvError`——で、受信ループを
//! 正常終了させる。
//!
//! # 失敗経路のログ規律（infallible・silent failure 禁止）
//!
//! 単一の出力契約 [`dola::cue::CueSink`] の `emit` は infallible（`()` 返し）で送出本体
//! [`SerikoSink::deliver`] を用いる。inbox 全受信端が消失した後の送出は `send` が `Err`
//! を返すが、`unwrap`／`expect` で panic させず [`tracing::error!`] で観測して戻る
//! （log-first／通常入力で panic しない）。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::sync::{Arc, PoisonError, RwLock};

use areka_sakura::strict::DetectionPoint;
use areka_sakura::{ActorKey, CueCommand, CueTarget, SCOPE_TAG_CARRIER, TalkCue, cue_target_of};
use dola::TimePoint;
use dola::cue::OriginNotice;

use crate::bind::BindResolver;
use crate::looper::{LoopRuntime, SerikoLoopConfig};
use crate::output::{DisplayCommand, RebaseKind, RebasedShow, SurfaceOutput};
use crate::resolve::{BalloonResolve, SurfaceResolver, SurfaceTarget, resolve_balloon_key};
use crate::skin_facts::{SkinFacts, SkinLookup, balloon_missing, surface_missing};
use crate::state::{ApplyOutcome, ScopeStates, Slot, StageFace, StageNote};
use crate::stop_log::StopCause;
use crate::table::AnimationTable;

/// seriko が名前自己選別で消費するキャリアの命令名（`\![bind,...]`）。areka の受け取り手の台帳も
/// これを引き、綴りを 1 か所に保つ。
pub const BIND_COMMAND: &str = "bind";

/// `\![bind-noevent,...]` の命令名。`bind` と同じに当て、記録の `name` の欄だけで分かれる
/// （SHIORI へ送るイベントは 0）。
pub const BIND_NOEVENT_COMMAND: &str = "bind-noevent";

/// seriko アクターの inbox メッセージ（areka-actor inbox 規約・投函経路は inbox 一貫）。
///
/// 共有 Close 型は無い規約に従い、`SakuraMsg::Close` を先例に自前 `Close` を持つ。
#[derive(Debug)]
pub enum SerikoMsg {
    /// broadcast された 1 発火（`SerikoSink::emit` が橋渡しする・到着順に適用）。
    Cue(TalkCue),
    /// 時間駆動ループの 1 tick（絶対の時刻）。
    ///
    /// cue と同一 inbox を FIFO 共有し、`SerikoSink::send_tick` が橋渡しする。`handle_message` の
    /// Tick 腕が `LoopRuntime::tick_into` を回し、単一発行点 `emit_display` から発行する。
    Tick { now: TimePoint },
    /// 定義の差し替えの依頼。
    ///
    /// [`spawn_seriko`] の受信の閉包が `handle_message` より先に捌く（定義を所有する殻の仕事）。
    Replace(Box<SerikoReplace>),
    /// 表示層からの窓の知らせ。
    ///
    /// `at` は送り手がその事実を見た時刻で、出来事の時刻になる。[`SerikoSink::send_stage`] が橋渡しする。
    Stage { note: StageNote, at: TimePoint },
    /// 置き直しの知らせ（[`dola::cue::CueSink::origin_set`] の、前の起点が在る物だけ）。
    ///
    /// 合図と同じ口を通るので、届いた順のまま、届いた時に文字の時刻の列へ当てる。
    OriginSet(OriginNotice),
    /// 文字の層が新しいシェルの箱の表を受けた時刻 `at`（[`SerikoSink::send_text_routing_applied`]）。
    ///
    /// シェルの差し替えで預かった箱の材料をこの時刻で入れ替える。
    TextRoutingApplied { at: TimePoint },
    /// 足したスコープのバルーンのアニメ表（[`SerikoSink::send_scope_added`]）。
    ScopeAdded {
        actor: ActorKey,
        balloon_table: Box<AnimationTable>,
    },
    /// 外して作り直したスコープの今の面の出し直しの依頼（[`SerikoSink::send_reshow`]）。
    Reshow { actor: ActorKey },
    /// 明示の停止の口（[`SerikoSink::close`]・今はテストが使う）。本番は送り手を全部 drop して止める。
    Close,
    /// トークの終わり（合図か置き直しの知らせを送った複製が落ちるときに 1 回・その後に届く）。
    ///
    /// 受信ループはこれを受けて inbox のトークの列の容量を返す。
    TalkEnded,
}

/// 定義の差し替えの依頼の中身。
///
/// `epoch` は UI の差し替えの世代で、出力の合図 [`DisplayCommand::Rebased`] にそのまま載る。
#[expect(
    clippy::large_enum_variant,
    reason = "シェルの差し替えのときだけ 1 回送る依頼で、大きくても困らない"
)]
pub enum SerikoReplace {
    /// シェルの定義（別名表・静的な着せ替え・着せ替えの名前表・シェルのアニメ表）。
    Shell {
        epoch: u64,
        /// 差し替えの相が依頼を渡したフレームの時刻。
        at: TimePoint,
        resolver: SurfaceResolver,
        static_binds: crate::bind::DefaultBinds,
        bind_resolver: BindResolver,
        shell_table: AnimationTable,
        /// 今の面が新しいシェルに無いときの戻り先。
        fallback: crate::ShellSurfaceFallback,
        /// 新しいシェルの箱の材料（[`SerikoMsg::TextRoutingApplied`] が届いたときに効く）。
        text_routing: crate::TextRouting,
        /// 差し替えの後も残すスコープ（残さないスコープの状態は `Rebased` の前に忘れる）。
        keep: BTreeSet<ActorKey>,
    },
    /// バルーンの定義（スコープごとのバルーンのアニメ表）。
    Balloon {
        epoch: u64,
        /// 差し替えの相が依頼を渡したフレームの時刻。
        at: TimePoint,
        balloon_tables: BTreeMap<ActorKey, AnimationTable>,
        /// 差し替えの後も残すスコープ（`Shell` の同名の欄と同じ）。
        keep: BTreeSet<ActorKey>,
    },
}

/// 表は大きいので種別と世代と時刻だけを出す（ログ用）。
impl std::fmt::Debug for SerikoReplace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shell { epoch, at, .. } => {
                write!(f, "SerikoReplace::Shell {{ epoch: {epoch}, at: {at} }}")
            }
            Self::Balloon { epoch, at, .. } => {
                write!(f, "SerikoReplace::Balloon {{ epoch: {epoch}, at: {at} }}")
            }
        }
    }
}

/// 単一の出力契約 [`dola::cue::CueSink`] を実装する送出ブリッジ（cue 再生ランタイムが保持する結線契約）。
///
/// inbox の送り口（[`areka_actor::RetainedSender`]）を内包し、届いた発火を [`SerikoMsg::Cue`] として橋渡しする。
/// トークの物（合図・置き直しの知らせ・トークの終わり）は inbox のトークの列へ、ほかは定常の列へ積む
/// （届く順はどちらも合わせて送った順）。
/// broadcast された全 cue が本 sink へ届き、担当（Shell）選別は `handle_message` の演者側
/// relevance（`cue_target_of`）が行う。
///
/// `Clone` を実装する（内側の送り口は常に `Clone`）。全 clone は単一の
/// seriko アクター inbox への送信端であり配送意味は同一（cue 再生ランタイム・`areka_ghost::boot`
/// が要求する `dola::cue::CueSink + Clone + Send + 'static` を満たし、dispatcher が talk ごとに
/// sink を clone しても全 cue が同一 inbox へ FIFO 到着する）。
pub struct SerikoSink {
    tx: areka_actor::RetainedSender<SerikoMsg>,
    /// 今のシェルとバルーンの事実（複製はみな同じ置き場を指す・装着の前は `None`）。
    /// 差し替えの依頼は書き込みの鍵の中で、知らせ付きの合図は読みの鍵の中で送るので、
    /// どの合図も seriko の本体が使う定義と同じ事実で判定される。
    facts: Arc<RwLock<Option<SkinFacts>>>,
    /// この複製がトークの物を 1 つ以上送った（＝落ちるときに [`SerikoMsg::TalkEnded`] を送る）。
    started: bool,
}

/// 複製＝トークの境界: 複製は「トークの物を送った」の印を偽から始める（`EmoTextSink` と同じ手口）。
impl Clone for SerikoSink {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            facts: Arc::clone(&self.facts),
            started: false,
        }
    }
}

/// トークの終わり——トークの物を送った複製が落ちるときに [`SerikoMsg::TalkEnded`] を 1 回送る。
///
/// 送れないのはアクターが止まった後だけなので、[`SerikoSink::send_tick`] と同じく `debug!` で戻る。
impl Drop for SerikoSink {
    fn drop(&mut self) {
        if self.started && self.tx.send_burst(SerikoMsg::TalkEnded).is_err() {
            tracing::debug!(
                "seriko: inbox が消失; トークの終わりを配送できず破棄した（shutdown 中の期待事象）"
            );
        }
    }
}

impl SerikoSink {
    /// inbox の `Sender` からブリッジを組む。
    ///
    /// `spawn_seriko` がアクター inbox の送信端から構築する。複製した sink はどれも同じ inbox へ届く
    /// （型の doc の `Clone` の節）。
    pub(crate) fn new(tx: areka_actor::RetainedSender<SerikoMsg>) -> Self {
        Self {
            tx,
            facts: Arc::default(),
            started: false,
        }
    }

    /// アクターへ [`SerikoMsg::Close`] を送り、正常停止を要求する。
    ///
    /// 明示の停止の口（今はテストが使い、`ActorHandle::join` と対にする）。本番は送り手を全部 drop
    /// して止める。受信端消失時は `send` が `Err` を返すが、
    /// アクターは既に停止済み（＝目的達成）ゆえ `error!` は不要——`Ok`/`Err` を呼び手へ返す。
    pub fn close(&self) -> Result<(), std::sync::mpsc::SendError<SerikoMsg>> {
        self.tx.send(SerikoMsg::Close)
    }

    /// 時間駆動ループの 1 tick（絶対の時刻）を inbox へ橋渡しする。
    ///
    /// loop ticker（本番）／テストの直接注入がアクターへ tick を届ける最小 API。cue と同一 inbox を
    /// FIFO 共有するため、tick と cue は構造的に直列化され状態競合しない。受信端消失時（アクター
    /// 停止後）は `send` が `Err` を返すが、それは **shutdown 中の期待事象**（PresentBridge 先例）
    /// ゆえ `error!` でなく [`tracing::debug!`] で観測して戻る（silent failure 禁止・panic しない）。
    pub fn send_tick(&self, now: TimePoint) {
        if self.tx.send(SerikoMsg::Tick { now }).is_err() {
            tracing::debug!(
                now = %now,
                "seriko: inbox が消失; tick を配送できず破棄した（shutdown 中の期待事象・PresentBridge 先例・R7.5）"
            );
        }
    }

    /// 窓の知らせ（`at` はその事実を見た時刻）を inbox へ送る。
    ///
    /// 受信端消失（アクター停止後）は shutdown 中の期待事象ゆえ [`SerikoSink::send_tick`] と同じく
    /// `debug!` で観測して戻る。
    pub fn send_stage(&self, note: StageNote, at: TimePoint) {
        if let Err(err) = self.tx.send(SerikoMsg::Stage { note, at }) {
            tracing::debug!(
                msg = ?err.0,
                "seriko: inbox が消失; 窓の知らせを配送できず破棄した（shutdown 中の期待事象）"
            );
        }
    }

    /// 文字の層が新しいシェルの箱の表を受けた時刻 `at` を inbox へ送る。
    ///
    /// 受信端消失（アクター停止後）は shutdown 中の期待事象ゆえ [`SerikoSink::send_tick`] と同じく
    /// `debug!` で観測して戻る。
    pub fn send_text_routing_applied(&self, at: TimePoint) {
        if self.tx.send(SerikoMsg::TextRoutingApplied { at }).is_err() {
            tracing::debug!(
                at = %at,
                "seriko: inbox が消失; 箱の表が効いた知らせを配送できず破棄した（shutdown 中の期待事象）"
            );
        }
    }

    /// 装着の時に、判定に使う事実を入れる。
    pub fn set_facts(&self, facts: SkinFacts) {
        // 毒は前の持ち主の panic で、置き場そのものは壊れていない。
        *self.facts.write().unwrap_or_else(PoisonError::into_inner) = Some(facts);
    }

    /// 定義の差し替えの依頼を inbox へ送る。
    ///
    /// 書き込みの鍵の中で事実を `facts` へ替えてから送る。
    /// 受信端が消えていれば `false` を返す（呼び手が `error!` を残す）。
    pub fn send_replace(&self, replace: SerikoReplace, facts: SkinFacts) -> bool {
        let mut cell = self.facts.write().unwrap_or_else(PoisonError::into_inner);
        *cell = Some(facts);
        self.tx.send(SerikoMsg::Replace(Box::new(replace))).is_ok()
    }

    /// 足したスコープのバルーンのアニメ表を inbox へ送る。受信端が消えていれば `false` を返す
    /// （呼び手が `error!` を残す）。
    pub fn send_scope_added(&self, actor: ActorKey, balloon_table: AnimationTable) -> bool {
        self.tx
            .send(SerikoMsg::ScopeAdded {
                actor,
                balloon_table: Box::new(balloon_table),
            })
            .is_ok()
    }

    /// 1 発火を inbox へ橋渡しする送出本体（infallible）——単一の出力契約
    /// [`dola::cue::CueSink`] の `emit` が用いる。
    ///
    /// 受信端（inbox／アクター）が消失していると `send` は `Err` を返すが、`unwrap`／`expect`
    /// では panic するため用いず、[`tracing::error!`] で落とした発火を記録して戻る
    /// （silent failure 禁止／通常運転で panic しない）。
    fn deliver(&mut self, cue: TalkCue) {
        self.started = true;
        if let Err(err) = self.tx.send_burst(SerikoMsg::Cue(cue)) {
            // Err の内側に move された SerikoMsg::Cue から発火の識別情報を復元してログへ載せる。
            let SerikoMsg::Cue(dropped) = err.0 else {
                unreachable!("emit が送るのは常に SerikoMsg::Cue");
            };
            tracing::error!(
                at = %dropped.at,
                fire_time = %dropped.fire_time,
                scope = %dropped.actor,
                command = ?dropped.command,
                "seriko inbox が消失: surface 発火を配送できず破棄した（受信端全消失）"
            );
        }
    }
}

/// **単一の出力契約**: 演者非依存の [`dola::cue::CueSink`] を実装する。
///
/// `CuePlayer` は登録された全 sink へ全 cue を **broadcast** し、seriko は担当（Shell）か否かを
/// 演者側 relevance（`cue_target_of`）で選別する——action を無視しても duration は honor する
/// （担当外 cue も本 sink 経由で inbox へ届き、`handle_message` が良性に読み飛ばす）。
/// 配送先は broadcast＋演者側 relevance で選ぶので、出力の契約は `CueSink` 1 つで、役割ごとの
/// 受け口は持たない。
impl dola::cue::CueSink for SerikoSink {
    fn emit(&mut self, cue: TalkCue) {
        self.deliver(cue);
    }

    /// 読みの鍵の中で、事実が在れば `\s`・数の `\b` を判定して知らせてから `deliver` で送る。
    fn emit_with(&mut self, cue: TalkCue, probe: &dola::cue::CueProbe) {
        let cell = Arc::clone(&self.facts);
        let facts = cell.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(point) = facts.as_ref().and_then(|f| judge(f, &cue)) {
            probe.report(point.finding());
        }
        self.deliver(cue);
    }

    /// 置き直しの知らせだけを [`SerikoMsg::OriginSet`] として合図と同じ口へ積む。最初の起点の知らせは
    /// 送らない（seriko は起点を持たない）。積めなかったときは `deliver` と同じく `error!` 1 行のみ。
    fn origin_set(&mut self, notice: OriginNotice) {
        if notice.previous.is_none() {
            return;
        }
        self.started = true;
        if self.tx.send_burst(SerikoMsg::OriginSet(notice)).is_err() {
            tracing::error!(
                effective_at = %notice.effective_at,
                "seriko inbox が消失: 置き直しの知らせを配送できず破棄した（受信端全消失）"
            );
        }
    }
}

/// 合図 1 つを事実で判定する。話し手のスコープが数でなければ判定しない。
fn judge(facts: &SkinFacts, cue: &TalkCue) -> Option<DetectionPoint> {
    let scope = cue.actor.as_str().parse::<u32>().ok()?;
    match &cue.command {
        CueCommand::Emote { key } => surface_missing(facts, scope, key),
        CueCommand::ShowSurface { id } => {
            (facts.shell_has(scope, *id) == Some(false)).then_some(DetectionPoint::SurfaceAbsent)
        }
        CueCommand::BalloonSurface { key } => balloon_missing(facts, scope, key),
        _ => None,
    }
}

/// 単一発行点 — 状態確定結果 [`DisplayCommand`] を発行先へ渡す**唯一**の関数。
///
/// `SurfaceOutput::send` を呼ぶのはこの関数だけであり、cue 適用駆動でも
/// 時間駆動ループ（`seriko-loop`）の刻みでも、状態確定→表示指令発行はこの一点を通す。分岐ごとに
/// `out.send` を散らさないことで、発行の観測点・不変条件を一箇所に集約する。
fn emit_display<O: SurfaceOutput>(out: &mut O, command: DisplayCommand) {
    out.send(command);
}

/// トークの物（合図・置き直しの知らせ）を捌く間の出口: 出る指令を [`SurfaceOutput::send_talk`] へ回す。
struct TalkLane<'a, O>(&'a mut O);

impl<O: SurfaceOutput> SurfaceOutput for TalkLane<'_, O> {
    fn send(&mut self, command: DisplayCommand) {
        self.0.send_talk(command);
    }
}

/// アクター起動: 解決テーブル＋静的 bind 集合＋bind 名前解決層＋出力先を受け、独立スレッドで
/// 稼働させる。
///
/// [`areka_actor::spawn_actor_retained`]`::<SerikoMsg, _>("seriko", body)` で名前付きスレッドを起動し
/// （span `actor="seriko"` は spawn 原語が付与する）、返した `Sender` から組んだ [`SerikoSink`] を
/// 第 1 要素に、[`areka_actor::ActorHandle`] を第 2 要素に返す。`body` は `resolver`・
/// `static_binds`（[`ScopeStates::new`] へ move）・`bind_resolver`（`\![bind]` の名前解決層・
/// `handle_message` へ `&` 手渡し）・`out` を単独所有し、受信ループで発火を
/// 到着順（FIFO）に処理する。
///
/// bind 名前表を供給しない経路は [`BindResolver::empty`] を渡せば、着せ替えの合図は表示の指令を
/// 出さない。その根拠は宣言集合が空であることではなく、
/// **名前表が空＝[`BindResolver::resolve`] が常に `None`** であること——空リゾルバは
/// 全カテゴリが正典の既定（[`BindChoicePolicy::Default`](crate::BindChoicePolicy::Default)＝着衣は排他置換）になるが、そもそも
/// 着せ替え ID を解決できず適用へ到達しないため発行に影響しない。
///
/// # 停止
///
/// [`SerikoMsg::Close`] 受領（handler が `Break`）または全 `Sender` drop（inbox 切断）の
/// 2 経路で正常終了する。前者は [`SerikoSink::close`]、後者は全 [`SerikoSink`] drop で駆動する。
///
/// # 失敗経路・担当外受信
///
/// 真の異常——解決不能（[`SurfaceTarget::Unresolved`]）・破損バルーン数値（`Invalid`）は
/// `error!`＋skip など（着せ替えの腕の記録は `actor_bind.rs`）。名前形バルーン key（`NameForm`）は文字の層が
/// 読むので `debug!`＋skip。
/// 対して broadcast の担当外受信——非 Shell（Balloon 系）・純粋 Wait は「正常経路」ゆえ良性
/// `debug!`＋skip（action 無視・duration honor・新ローカル遅延なし）。いずれも
/// ループを殺さず継続する（silent failure 禁止・入力起因では panic しない）。
pub fn spawn_seriko<O>(
    resolver: SurfaceResolver,
    static_binds: crate::bind::DefaultBinds,
    bind_resolver: BindResolver,
    loop_config: SerikoLoopConfig,
    out: O,
) -> (SerikoSink, areka_actor::ActorHandle)
where
    O: SurfaceOutput + Send + 'static,
{
    let (tx, actor) = areka_actor::spawn_actor_retained::<SerikoMsg, _>("seriko", move |rx| {
        let mut states = ScopeStates::new(static_binds);
        let mut out = out;
        // 定義（別名表・着せ替えの名前表）は差し替えの依頼でだけ替わる。
        let mut resolver = resolver;
        let mut bind_resolver = bind_resolver;
        // アクター本体が SERIKO ループ統括器を単独所有する（スレッド内・ロック不要）。
        let mut loop_runtime = LoopRuntime::new(loop_config);
        // 最後のシェルの差し替えで預かり、文字の層が箱の表を受けた知らせで効く箱の材料。進行中の切替は
        // 1 つだけなので、知らせはいつも最後の差し替えの物（届かずに終わった切替の材料は次の差し替えが
        // 上書きする）。
        let mut next_routing = None;
        let on_msg = move |msg: SerikoMsg| -> ControlFlow<()> {
            // 差し替えの依頼は定義を所有するこの殻が先に捌く（handle_message の署名は不変）。
            if let SerikoMsg::TextRoutingApplied { at } = msg {
                match next_routing.take() {
                    Some((routing, fallback)) => {
                        loop_runtime.replace_text_routing(at, routing, &fallback);
                    }
                    None => tracing::error!(
                        at = %at,
                        "seriko: シェルの差し替えを経ずに箱の表が効いた知らせが届いたので捨てる（箱の材料は不変）"
                    ),
                }
                return ControlFlow::Continue(());
            }
            if let SerikoMsg::Replace(replace) = msg {
                let keep = match &*replace {
                    SerikoReplace::Shell { keep, .. } | SerikoReplace::Balloon { keep, .. } => {
                        keep.clone()
                    }
                };
                scope_arm::forget_unkept(&keep, &mut states, &mut loop_runtime);
                // `extra` は合図に必ず載せるスコープ（バルーンは新しい表の鍵＝装着の全スコープ）。
                let (epoch, at, kind, extra) = match *replace {
                    SerikoReplace::Shell {
                        epoch,
                        at,
                        resolver: new_resolver,
                        static_binds,
                        bind_resolver: new_bind_resolver,
                        shell_table,
                        fallback,
                        text_routing,
                        keep: _,
                    } => {
                        loop_runtime.stop_slot_kind(Slot::Shell, &states);
                        resolver = new_resolver;
                        bind_resolver = new_bind_resolver;
                        states.rebase_shell(static_binds);
                        // 合図の前に今の面を戻り先へ替える＝最初から戻り先の面を出す。
                        for outcome in states.fall_back_shell_surfaces(&fallback) {
                            log_shell_fallback(&outcome);
                        }
                        states.fall_back_text_surfaces(&fallback);
                        if loop_runtime.replace_shell_table(shell_table) {
                            loop_runtime.seed_talk_routes(&states);
                        }
                        next_routing = Some((text_routing, fallback));
                        (epoch, at, RebaseKind::Shell, Vec::new())
                    }
                    SerikoReplace::Balloon {
                        epoch,
                        at,
                        mut balloon_tables,
                        keep: _,
                    } => {
                        balloon_tables.retain(|scope, _| keep.contains(scope));
                        loop_runtime.stop_slot_kind(Slot::Balloon, &states);
                        let scopes: Vec<ActorKey> = balloon_tables.keys().cloned().collect();
                        states.rebase_balloon();
                        if loop_runtime.replace_balloon_tables(balloon_tables) {
                            loop_runtime.seed_talk_routes(&states);
                        }
                        (epoch, at, RebaseKind::Balloon, scopes)
                    }
                };
                tracing::info!(epoch, ?kind, "seriko: 定義を差し替えた");
                let command = rebased(epoch, kind, &states, extra);
                let scopes: Vec<ActorKey> = match &command {
                    DisplayCommand::Rebased { shows, .. } => {
                        shows.iter().map(|show| show.scope.clone()).collect()
                    }
                    _ => Vec::new(),
                };
                emit_display(&mut out, command);
                // 差し替えも面を出す合図: 合図の後に、面ごとに依頼の時刻で新しい表の面に入る。
                let slot = match kind {
                    RebaseKind::Shell => Slot::Shell,
                    RebaseKind::Balloon => Slot::Balloon,
                };
                for scope in &scopes {
                    loop_runtime.on_surface_shown(scope, slot);
                    if let Some(command) =
                        loop_runtime.refresh_replaced(scope, slot, at, &mut states)
                    {
                        emit_display(&mut out, command);
                    }
                }
                // 面を出したので戻したずれ（(0, 0)）を合図の後に出す。
                loop_runtime.drain_shifts(&mut |shift| emit_display(&mut out, shift));
                return ControlFlow::Continue(());
            }
            if matches!(msg, SerikoMsg::Cue(_) | SerikoMsg::OriginSet(_)) {
                return handle_message(
                    &resolver,
                    &bind_resolver,
                    &mut states,
                    &mut loop_runtime,
                    &mut TalkLane(&mut out),
                    msg,
                );
            }
            handle_message(
                &resolver,
                &bind_resolver,
                &mut states,
                &mut loop_runtime,
                &mut out,
                msg,
            )
        };
        run_inbox(&rx, on_msg);
    });

    (SerikoSink::new(tx), actor)
}

/// 受信ループ（`areka_actor::run_inbox` と同じ終わり方: Break か全送り口の切断）。
///
/// トークの終わりを受けたら inbox のトークの列の容量を返す。別のトークの物が積み残っていれば返さず、
/// そのトークの終わりで返る。
fn run_inbox(
    rx: &areka_actor::RetainedReceiver<SerikoMsg>,
    mut on_msg: impl FnMut(SerikoMsg) -> ControlFlow<()>,
) {
    while let Ok(msg) = rx.recv() {
        if matches!(msg, SerikoMsg::TalkEnded) {
            rx.release_burst();
        }
        if on_msg(msg).is_break() {
            break;
        }
    }
}

/// シェルの差し替えで今の面を替えたスコープ 1 つぶんの記録。
fn log_shell_fallback(outcome: &crate::ShellFallbackOutcome) {
    match outcome {
        crate::ShellFallbackOutcome::FellBack { scope, missing, to } => tracing::warn!(
            event = "shell_switch_surface_fell_back",
            scope = %scope,
            missing,
            to,
            "シェルの切替で今の面が新しいシェルに無い——戻り先の面へ替えた"
        ),
        crate::ShellFallbackOutcome::Hidden {
            scope,
            missing,
            tried,
        } => tracing::warn!(
            event = "shell_switch_surface_hidden",
            scope = %scope,
            missing,
            ?tried,
            "シェルの切替で今の面も戻り先の面も新しいシェルに無い——面を出さない"
        ),
    }
}

/// 差し替えの後の最初の表示を載せた合図。
///
/// シェルは各スコープの今の面（無ければ `None`）と新しい既定の着せ替え、バルーンは各スコープの
/// バルーンの今の面（無ければ既定の 0）と空の着せ替えを載せる。スコープは seriko が見た
/// スコープと `extra` の和（`\s`・`\b` の届いていないスコープも起動時に面 0 で確立されている）。
fn rebased(
    epoch: u64,
    kind: RebaseKind,
    states: &ScopeStates,
    extra: Vec<ActorKey>,
) -> DisplayCommand {
    let (slot, binds) = match kind {
        RebaseKind::Shell => (Slot::Shell, Some(states.binds())),
        RebaseKind::Balloon => (Slot::Balloon, None),
    };
    let mut surfaces: BTreeMap<ActorKey, Option<u32>> =
        states.current_surfaces(slot).into_iter().collect();
    for scope in extra {
        surfaces.entry(scope).or_insert(None);
    }
    let shows = surfaces
        .into_iter()
        .map(|(scope, surface_id)| RebasedShow {
            // シェルはスコープで引いた新しい既定・バルーンは空。
            binds: binds
                .map(|defaults| defaults.for_scope(&scope).clone())
                .unwrap_or_default(),
            scope,
            surface_id: match kind {
                RebaseKind::Shell => surface_id,
                RebaseKind::Balloon => surface_id.or(Some(0)),
            },
        })
        .collect();
    DisplayCommand::Rebased { epoch, kind, shows }
}

/// 窓の知らせ。
///
/// 順に: ①世代が覚えている値より新しければ合図 `StageAck` を先に 1 件出し、閉じて開いたのと同じに扱う
/// （閉じた知らせを見ていなくても新しい出番＝[`LoopRuntime::on_new_stage`]）②`note_stage`（面の番号が
/// 替わったら面を離れた扱い＝[`LoopRuntime::on_surface_changed`]）③`refresh`（閉じた知らせなら
/// ここで回数つきを捨てる＝[`LoopRuntime::refresh`] の閉じた窓の決まり）④返った指令を出す。発行はどれも [`emit_display`] から（出口は 1 つ）。
fn on_stage<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    note: StageNote,
    at: TimePoint,
) {
    let StageNote::Balloon {
        scope, generation, ..
    } = &note;
    if *generation > states.stage_generation(scope) {
        emit_display(
            out,
            DisplayCommand::StageAck {
                scope: scope.clone(),
                generation: *generation,
            },
        );
        loop_runtime.on_new_stage(scope);
    }
    if let StageFace::Changed { left } = states.note_stage(&note) {
        loop_runtime.on_surface_changed(scope, Slot::Balloon, left, StopCause::StageFace);
    }
    if let Some(command) = loop_runtime.refresh(scope, Slot::Balloon, at, states) {
        emit_display(out, command);
    }
}

/// 面を出す合図を解いた後に、ずれを 0 へ戻し、止めた `always` の印を消す（変わった・同じ面の出し直しの
/// どちらでも）。同じ面の出し直しでは、印を消したら合図の発火時刻 `at` で始め直した絵を、消さなければ
/// 替える前に発火時刻まで進めた絵 `caught`（[`LoopRuntime::catch_up`]）を出す（変わったときは続く
/// [`LoopRuntime::refresh`] が出す）。
fn on_surface_shown<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    (scope, slot, at): (&ActorKey, Slot, TimePoint),
    outcome: &ApplyOutcome,
    caught: Option<DisplayCommand>,
) {
    let restart = loop_runtime.on_surface_shown(scope, slot);
    if !matches!(outcome, ApplyOutcome::Unchanged) {
        return;
    }
    let restarted = if restart {
        loop_runtime.refresh(scope, slot, at, states)
    } else {
        None
    };
    if let Some(command) = restarted.or(caught) {
        emit_display(out, command);
    }
}

/// inbox メッセージ 1 件を処理し、受信ループ用の [`ControlFlow`] を返す。処理の中で変わったずれの
/// 命令は、その後にまとめて出す（同じ合図の `Show` の後）。
pub(crate) fn handle_message<O: SurfaceOutput>(
    resolver: &SurfaceResolver,
    bind_resolver: &BindResolver,
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    msg: SerikoMsg,
) -> ControlFlow<()> {
    let flow = dispatch_message(resolver, bind_resolver, states, loop_runtime, out, msg);
    loop_runtime.drain_shifts(&mut |shift| emit_display(out, shift));
    flow
}

/// inbox メッセージ 1 件の振り分け（[`handle_message`] の本体）。
///
/// - [`SerikoMsg::Close`] → `Break`（正常終了）。
/// - [`SerikoMsg::Cue`] → 演者側 relevance（`cue_target_of`・単一権威）で担当（Shell）を選別し、
///   `Emote{key}`／`ShowSurface{id}`／`BalloonSurface` のみが解決層へ進む一本経路。担当外（非 Shell・純粋 Wait）は
///   良性 `debug!`＋skip（正常経路・duration honor）、破損入力は `warn!`/`error!`＋skip。常に `Continue`。
///   `cue_target_of == None` 枝の内側（Wait 判定より前）に `\![bind]` 名前自己選別分岐を持ち、
///   名前が `bind` か `bind-noevent` のキャリアだけを着せ替えの腕（`actor_bind.rs`）へ渡す。
fn dispatch_message<O: SurfaceOutput>(
    resolver: &SurfaceResolver,
    bind_resolver: &BindResolver,
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    msg: SerikoMsg,
) -> ControlFlow<()> {
    let cue = match msg {
        // 積み残しは受信ループを抜けて受け口が drop される時に破棄される。
        SerikoMsg::Close => return ControlFlow::Break(()),
        // 容量を返すのは受信ループの仕事で、状態は変わらない。
        SerikoMsg::TalkEnded => return ControlFlow::Continue(()),
        // 時間駆動ループの 1 tick: LoopRuntime へ委譲し、出る指令を単一発行点 `emit_display`
        // だけで発行する。表示中 slot が 1 つもない tick は何も出さない＝完全 no-op。
        SerikoMsg::Tick { now } => {
            crate::cost_diag::measure_seriko_tick(|| {
                loop_runtime.tick_into(now, states, &mut |cmd| emit_display(out, cmd));
            });
            return ControlFlow::Continue(());
        }
        // 差し替えの依頼は spawn_seriko の殻が先に捌く。ここへ届くのは殻を経ない誤配だけ。
        SerikoMsg::Replace(replace) => {
            tracing::error!(
                ?replace,
                "seriko: 差し替えの依頼が殻を経ずに届いたので捨てる（定義は不変）"
            );
            return ControlFlow::Continue(());
        }
        SerikoMsg::TextRoutingApplied { at } => {
            tracing::error!(
                at = %at,
                "seriko: 箱の表が効いた知らせが殻を経ずに届いたので捨てる（箱の材料は不変）"
            );
            return ControlFlow::Continue(());
        }
        SerikoMsg::Stage { note, at } => {
            on_stage(states, loop_runtime, out, note, at);
            return ControlFlow::Continue(());
        }
        SerikoMsg::ScopeAdded {
            actor,
            balloon_table,
        } => {
            scope_arm::on_scope_added(states, loop_runtime, actor, *balloon_table);
            return ControlFlow::Continue(());
        }
        SerikoMsg::Reshow { actor } => {
            scope_arm::on_reshow(states, out, actor);
            return ControlFlow::Continue(());
        }
        SerikoMsg::OriginSet(notice) => {
            loop_runtime.apply_origin_notice(&notice);
            return ControlFlow::Continue(());
        }
        SerikoMsg::Cue(cue) => cue,
    };

    // 文字の時刻の列へ、種類で振り分ける前に 1 回だけ渡す（表に `talk` が無ければ真偽 1 つで戻る）。
    loop_runtime.observe_cue(&cue, resolver);

    // Shell 系のみ本アクターが action する。broadcast で seriko は全 cue を受け取るため、
    // 担当外（非 Shell）・純粋 Wait の受信は「異常」でなく「正常な担当外受信」——action を無視
    // しつつ duration を honor（seriko は自前 reveal/timeline を持たずタイミングは焼き込み
    // 絶対時刻が担うので、skip が新ローカル遅延を生まない）。ゆえに良性 debug!＋skip。
    // genuine anomaly（Unresolved/Invalid=error!）は下流で severity を維持する。
    match cue_target_of(&cue.command) {
        Some(CueTarget::Shell) => {}
        Some(other) => {
            // Balloon 系（Text/NewLine/Clear/ClearAll/Choice→emo-text の担当）。
            tracing::debug!(
                target = ?other,
                command = ?cue.command,
                "seriko: 担当外（非 Shell）cue を broadcast 受信; action を無視し duration を honor して読み飛ばす（正常経路・R2.2/2.3）"
            );
            return ControlFlow::Continue(());
        }
        None => {
            // `cue_target_of==None` は Wait（純粋な待ち・action なし）と Custom（`\!` 汎用キャリア）。
            // bind 消費分岐: Wait 判定より前に `\![bind]` を名前自己選別で捌く。キャリアを
            // 開封し `name` が `bind` か `bind-noevent` のキャリアだけが着せ替えの腕へ入る。非該当・非キャリアは
            // 良性 skip へフォールスルーする。
            match cue.command.as_command_carrier() {
                // 非キャリア（純粋 Wait・非正準 params の Custom・その他）。
                None => {
                    if matches!(cue.command, CueCommand::Wait) {
                        // Wait は「分類不能」でなく「どの演者の担当でもない」ゆえ文言を分ける。
                        tracing::debug!(
                            command = ?cue.command,
                            "seriko: 純粋 Wait cue を broadcast 受信; どの演者の担当でもない待ち＝action なし・duration は焼き込み絶対時刻が担うため読み飛ばす（正常経路・R5.4）"
                        );
                    } else if let CueCommand::Custom { command, .. } = &cue.command {
                        // 非正準 params の Custom: 宛名で severity を峻別する。`Custom{command}`
                        // フィールドは開封失敗でも読めるため宛名で判断する——宛名 `bind`＝自分宛の壊れ物
                        // ゆえ warn!（ワイヤ破損は宛名の担当者が報告）・他人宛/未知名＝担当外ゆえ debug!。
                        if command == BIND_COMMAND || command == BIND_NOEVENT_COMMAND {
                            tracing::warn!(
                                name = command.as_str(),
                                command = ?cue.command,
                                "seriko: 自分宛（bind）の非正準 Custom params を読み飛ばす（ワイヤ破損・D8④）"
                            );
                        } else {
                            tracing::debug!(
                                command = ?cue.command,
                                "seriko: 他人宛/未知名の非正準 Custom params を読み飛ばす（担当外・報告責任は宛名の担当者・D8④）"
                            );
                        }
                    } else {
                        // dola に variant が増えたときの防御（今 `cue_target_of` が None を返すのは Wait と
                        // Custom だけで、どちらも上で捌く）。broadcast 下では一律良性ゆえ debug!。
                        tracing::debug!(
                            command = ?cue.command,
                            "seriko: 担当の演者がいない cue を broadcast 受信; 読み飛ばす（正常経路）"
                        );
                    }
                    return ControlFlow::Continue(());
                }
                // 正準キャリア（`Custom` の String Array）。名前自己選別で `\p`（名指し）と bind を消費する。
                Some((name, tokens)) => {
                    if name == SCOPE_TAG_CARRIER {
                        scope_arm::on_scope_named(states, loop_runtime, out, &cue, &tokens);
                        return ControlFlow::Continue(());
                    }
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bbind_2c_30ab_30c6_30b4_30ea_540d_2c_30d1_30fc_30c4_540d_2c_6570_5024_5d:1
                    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bbind-noevent_2c_30ab_30c6_30b4_30ea_540d_2c_30d1_30fc_30c4_540d_2c_6570_5024_5d:1
                    if name != BIND_COMMAND && name != BIND_NOEVENT_COMMAND {
                        // 未登記/他担当名（move 等）は静かに読み流す。2 つの名前のどちらかに限り、
                        // 前置きの一致では選ばない（名前自己選別・一意性は areka 消費者台帳が保証）。
                        tracing::debug!(
                            name,
                            command = ?cue.command,
                            "seriko: 担当外コマンド名のキャリア cue を読み飛ばす（名前自己選別・R2.5）"
                        );
                        return ControlFlow::Continue(());
                    }
                    bind_arm::on_bind(
                        bind_resolver,
                        states,
                        loop_runtime,
                        out,
                        &cue,
                        name,
                        &tokens,
                    );
                    return ControlFlow::Continue(());
                }
            }
        }
    }

    // バルーン面切替は早期分岐で処理する（Emote の経路とは別の腕）。
    // 解決→適用→発行を arm 内で完結し値を返さないため、値を返す key 抽出 match には混ぜず早期 return する。
    if let CueCommand::BalloonSurface { key } = &cue.command {
        let target = match resolve_balloon_key(key) {
            BalloonResolve::Show(id) => SurfaceTarget::Show(id),
            BalloonResolve::Hide => SurfaceTarget::Hide,
            BalloonResolve::NameForm => {
                // 名前形（\b[バルーン１]）: 行き先は文字の層（emo-text）が箱の名前で決める正当構文。
                // seriko は debug!＋skip・発行なし・状態不変。名前形についての警告は文字の層だけが出す。
                tracing::debug!(
                    key = %key,
                    scope = %cue.actor,
                    "seriko: 名前の形の `\\b` は文字の層が読む"
                );
                return ControlFlow::Continue(());
            }
            BalloonResolve::Invalid => {
                // 破損数値（-2・範囲外・u32 超過）: 作者入力の破損＝error!＋skip・発行なし（シェル経路と同水準）。
                tracing::error!(
                    key = %key,
                    scope = %cue.actor,
                    "seriko: バルーン面 key が不正な数値で読み飛ばす（破損入力・R4.5）"
                );
                return ControlFlow::Continue(());
            }
        };
        // 出来事の時刻は合図の発火時刻。そこまでの区切りを今の面で判定してから替える。
        let at = cue.fire_time;
        let caught = loop_runtime.catch_up(&cue.actor, Slot::Balloon, at, states);
        let (left, cause) = leaving(states, &cue.actor, Slot::Balloon, &target);
        // 状態更新＋発行: 状態が実際に変化したときだけ単一発行点から発行する（冪等）。
        let outcome = states.apply_balloon(&cue.actor, target);
        on_surface_shown(
            states,
            loop_runtime,
            out,
            (&cue.actor, Slot::Balloon, at),
            &outcome,
            caught,
        );
        if let ApplyOutcome::Changed(command) = outcome {
            // バルーン面切替／Hide でループ再生をリセット（当該 slot の playback 全除去）。
            // PatternState クリアは apply_balloon の責務、playback クリアはループ統括器の責務。
            loop_runtime.on_surface_changed(&cue.actor, Slot::Balloon, left, cause);
            // 一番上の `always` を出来事の時刻で始めた絵が在ればそれを、無ければ apply の指令を 1 件だけ
            // 出す。
            let command = loop_runtime
                .refresh(&cue.actor, Slot::Balloon, at, states)
                .unwrap_or(command);
            emit_display(out, command);
        }
        return ControlFlow::Continue(());
    }

    // Shell 系の command 内訳。BalloonSurface は上で処理済み。
    let target = match &cue.command {
        CueCommand::Emote { key } => {
            let target = resolver.resolve(&cue.actor, key);
            if target == SurfaceTarget::Unresolved {
                tracing::error!(
                    key = %key,
                    scope = %cue.actor,
                    "seriko: surface を解決できず読み飛ばす（未知 alias／範囲外など・R6.1）"
                );
                return ControlFlow::Continue(());
            }
            target
        }
        CueCommand::ShowSurface { id } => SurfaceTarget::Show(*id),
        // 万一新 variant が Shell 分類されたら記録して skip（panic しない）。
        other => {
            tracing::warn!(
                command = ?other,
                "seriko: 未知の Shell 系 command を受領; 読み飛ばす（R6.2）"
            );
            return ControlFlow::Continue(());
        }
    };

    states.note_text_surface(
        &cue.actor,
        target.for_text(&loop_runtime.text_routing().surface_ids),
    );

    show_shell(states, loop_runtime, out, &cue.actor, cue.fire_time, target);

    ControlFlow::Continue(())
}

/// シェルの面を `target` へ替え、変わったら出す（`\s` と名指しの既定の面の共通の道）。出来事の時刻は `at`。
fn show_shell<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    scope: &ActorKey,
    at: TimePoint,
    target: SurfaceTarget,
) {
    // `at` までの区切りを今の面で判定してから替える。
    let caught = loop_runtime.catch_up(scope, Slot::Shell, at, states);
    let (left, cause) = leaving(states, scope, Slot::Shell, &target);
    // 状態更新＋発行: 状態が実際に変化したときだけ単一発行点から発行する（冪等ガード）。
    let outcome = states.apply(scope, target);
    on_surface_shown(
        states,
        loop_runtime,
        out,
        (scope, Slot::Shell, at),
        &outcome,
        caught,
    );
    if let ApplyOutcome::Changed(command) = outcome {
        // シェル面切替／Hide でループ再生をリセット（当該 slot の playback 全除去）。
        // PatternState クリアは apply の責務、playback クリアはループ統括器の責務。部品の時計は捨てない。
        loop_runtime.on_surface_changed(scope, Slot::Shell, left, cause);
        // 部品のコマが在ればそれを載せた Show に差し替えて、切り替えの発行は 1 件だけ。
        let command = loop_runtime
            .refresh(scope, Slot::Shell, at, states)
            .unwrap_or(command);
        emit_display(out, command);
    }
}

/// `target` へ替える前の面の番号と、離れる理由。
fn leaving(
    states: &ScopeStates,
    scope: &ActorKey,
    slot: Slot,
    target: &SurfaceTarget,
) -> (u32, StopCause) {
    let cause = if *target == SurfaceTarget::Hide {
        StopCause::Hidden
    } else {
        StopCause::SurfaceChanged
    };
    // 面が無かったなら捨てる再生も無く、番号は記録の表引きにしか使わない。
    (states.surface_of(scope, slot).unwrap_or_default(), cause)
}

#[path = "actor_bind.rs"]
mod bind_arm;

#[path = "actor_scope.rs"]
mod scope_arm;
pub use scope_arm::NamingDefaults;
#[cfg(test)]
#[path = "actor_bind_loop_tests.rs"]
mod bind_loop_tests;
#[cfg(test)]
#[path = "actor_bind_noevent_tests.rs"]
mod bind_noevent_tests;
#[cfg(test)]
#[path = "actor_calls_tests.rs"]
mod calls_tests;
#[cfg(test)]
#[path = "actor_dispatch_tests.rs"]
mod dispatch_tests;
#[cfg(test)]
#[path = "actor_event_time_tests.rs"]
mod event_time_tests;
#[cfg(test)]
#[path = "actor_inbox_capacity_tests.rs"]
mod inbox_capacity_tests;
#[cfg(test)]
#[path = "actor_origin_tests.rs"]
mod origin_tests;
#[cfg(test)]
#[path = "actor_parts_tests.rs"]
mod parts_tests;
#[cfg(test)]
#[path = "actor_replace_tests.rs"]
mod replace_tests;
#[cfg(test)]
#[path = "actor_scope_tests.rs"]
mod scope_tests;
#[cfg(test)]
#[path = "actor_stage_close_tests.rs"]
mod stage_close_tests;
#[cfg(test)]
#[path = "actor_stage_tests.rs"]
mod stage_tests;
#[cfg(test)]
#[path = "actor_stop_log_tests.rs"]
mod stop_log_tests;
#[cfg(test)]
#[path = "actor_strict_tests.rs"]
mod strict_tests;
#[cfg(test)]
#[path = "actor_talk_tests.rs"]
mod talk_tests;
#[cfg(test)]
#[path = "actor_test_support.rs"]
mod test_support;
#[cfg(test)]
#[path = "actor_tick_tests.rs"]
mod tick_tests;
#[cfg(test)]
#[path = "actor_trigger_fixture_tests.rs"]
mod trigger_fixture_tests;
