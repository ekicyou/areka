//! 受け口の送り口（[`SerikoSink`]・合図を inbox へ橋渡しし、事実で判定する）。

use std::sync::{Arc, PoisonError, RwLock};

use areka_sakura::strict::DetectionPoint;
use areka_sakura::{ActorKey, CueCommand, TalkCue};
use dola::TimePoint;
use dola::cue::OriginNotice;

use super::SerikoMsg;
use crate::skin_facts::{SkinFacts, SkinLookup, balloon_missing, surface_missing};
use crate::state::{StageNote, WornBinds};
use crate::table::AnimationTable;

/// 単一の出力契約 [`dola::cue::CueSink`] を実装する送出ブリッジ（cue 再生ランタイムが保持する結線契約）。
///
/// inbox の送り口（[`areka_actor::RetainedSender`]）を内包し、届いた発火を [`SerikoMsg::Cue`]（流れ用は
/// [`SerikoMsg::ParallelCue`]）として橋渡しする。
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
    pub(super) tx: areka_actor::RetainedSender<SerikoMsg>,
    /// 今のシェルとバルーンの事実（複製はみな同じ置き場を指す・装着の前は `None`）。
    /// 差し替えの依頼は書き込みの鍵の中で、知らせ付きの合図は読みの鍵の中で送るので、
    /// どの合図も seriko の本体が使う定義と同じ事実で判定される。
    pub(super) facts: Arc<RwLock<Option<SkinFacts>>>,
    /// 着ている組の写し（seriko の状態と同じ置き場を指す）。
    pub(super) worn: WornBinds,
    /// この複製がトークの物を 1 つ以上送った（＝落ちるときに [`SerikoMsg::TalkEnded`] を送る）。
    started: bool,
    /// パラレルの流れ用（合図を [`SerikoMsg::ParallelCue`] で送り、置き直しの知らせを送らない）。
    parallel: bool,
}

/// 複製＝トークの境界: 複製は「トークの物を送った」の印を偽から始める（`EmoTextSink` と同じ手口）。
impl Clone for SerikoSink {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            facts: Arc::clone(&self.facts),
            worn: self.worn.clone(),
            started: false,
            parallel: self.parallel,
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
    /// inbox の `Sender` と着ている組の写し `worn` からブリッジを組む。
    ///
    /// `spawn_seriko` がアクター inbox の送信端から構築する。複製した sink はどれも同じ inbox へ届く
    /// （型の doc の `Clone` の節）。
    pub(crate) fn new(tx: areka_actor::RetainedSender<SerikoMsg>, worn: WornBinds) -> Self {
        Self {
            tx,
            facts: Arc::default(),
            worn,
            started: false,
            parallel: false,
        }
    }

    /// パラレルの流れ用の受け口（複製しても流れ用のまま）。
    pub fn for_parallel(&self) -> Self {
        let mut sink = self.clone();
        sink.parallel = true;
        sink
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
        let msg = if self.parallel {
            SerikoMsg::ParallelCue(cue)
        } else {
            SerikoMsg::Cue(cue)
        };
        if let Err(err) = self.tx.send_burst(msg) {
            // Err の内側に move された合図から発火の識別情報を復元してログへ載せる。
            let (SerikoMsg::Cue(dropped) | SerikoMsg::ParallelCue(dropped)) = err.0 else {
                unreachable!("emit が送るのは合図だけ");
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
    /// 送らない（seriko は起点を持たない）。流れ用の受け口も送らない（全部のスコープの
    /// 字の時刻が動くため）。積めなかったときは `deliver` と同じく `error!` 1 行のみ。
    fn origin_set(&mut self, notice: OriginNotice) {
        if self.parallel || notice.previous.is_none() {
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
