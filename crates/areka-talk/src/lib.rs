//! talk 授受契約の物理正本クレート（[`TalkId`] / [`StartTalk`] / [`StartKind`] / [`TalkDone`] / [`TalkEndReason`]
//! ／[`TalkCommand`] / [`ChoiceWaiting`] / [`ReleaseHandle`] / [`ReleaseLine`]）。
//!
//! kanade（③運行）と sakura（④再生）の間で交わす talk 起動〜完了契約の唯一の物理定義。
//! `dola` の時刻・選択肢の型と `std` のみに依存する（`areka-actor` 型・areka-shiori-client 型・エンジン知識を持ち込まない）。
//!
//! 中断理由（[`TalkEndReason`]）は通常終了・quit・中断の 3 値。選択待ちバリアの解決指示は
//! [`TalkCommand`]（再生層の正規入力経路）で運び、選択待ち成立の事実と表示完了時刻は
//! [`ChoiceWaiting`] で再生層から返す。変換アダプタによる二重定義は作らない。
//!
//! 台本とイベントの出どころの語彙（[`ScriptOrigin`] ほか）もここに置く。
//! パラレルの流れの識別（[`FlowId`] ほか）と先頭の印の判定（[`is_parallel_script`]）も同じ。

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::SendError;

use dola::{TimeDelta, TimePoint};

mod meta;
mod origin;
mod parallel;
mod spoken;

pub use meta::{AppendHead, ChoiceCarry, GhostPlace, TalkMeta, TalkRunner, TalkSender};
pub use origin::{ScriptOrigin, SecurityLevel, SenderHead, SenderType, SenderWord, SstpKind};
pub use parallel::{
    FlowId, PARALLEL_COMMAND, ParallelDone, ParallelEndReason, ParallelId, is_parallel_script,
};
pub use spoken::{HeardEvent, SpokenKinds, SpokenTalk};

/// talk の一意識別子（kanade が単調増番で採番・再利用しない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TalkId(pub u64);

/// 再生の開始の種類（決めるのは kanade・再生の層は運ぶだけで解釈しない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartKind {
    /// 再生中のトークが在れば置き換える。
    #[default]
    Replacing,
    /// 話していないときにだけ始める（置き換えない出どころの返事・1 体の中の待ちの列の先頭）。
    WhenIdle,
}

/// talk 起動要求（kanade → dispatcher → sakura）。reply を同梱しない。
///
/// `origin` は台本 1 つの出どころと実効のレベル。kanade が送った後は誰も書き換えず、
/// 再生の層は運ぶだけで解釈しない。
///
/// `strict` は MCP の `strict` 真で受け付けた台本の印。真のとき再生の層は
/// 落とした所・直した所を 1 件ずつ記録する。
#[derive(Debug, Clone)]
pub struct StartTalk {
    pub talk_id: TalkId,
    pub script: String,
    pub origin: ScriptOrigin,
    pub strict: bool,
    pub meta: TalkMeta,
    pub kind: StartKind,
}

impl StartTalk {
    /// 出どころはゴースト自身・strict は偽・種類は「置き換える」の従来形コンストラクタ。
    pub fn new(talk_id: TalkId, script: impl Into<String>) -> Self {
        Self {
            talk_id,
            script: script.into(),
            origin: ScriptOrigin::GHOST,
            strict: false,
            meta: TalkMeta::default(),
            kind: StartKind::default(),
        }
    }
}

/// kanade → talk 再生系への指示（**順序保存が契約**）。
///
/// # 順序保存（Ordering / delivery）
/// どの形も**単一型**であるため単一チャンネルを流れ、送出側が投函した順序が
/// relay ＋ dispatcher の単一 inbox を経て FIFO で保存される。
/// この順序保存は本型の**契約**であり、下流はこれに依存してよい。
/// 具体的には、カスケード完了後に同一バッチで
/// `[TalkCommand::ResolveChoice, TalkCommand::Start]` の順で投函されたとき、
/// 再生層は必ず「選択待ちの解決 → 新 talk の起動」の順に観測する。
/// 解決系と起動系を別チャンネルへ分離してはならない（順序保存が壊れる）。
#[derive(Debug, Clone)]
pub enum TalkCommand {
    /// talk 起動。
    Start(StartTalk),
    /// パラレルの 1 本の起動（今の talk を閉じない）。
    StartParallel(StartTalk),
    /// 選択待ちバリアの解決指示。
    ///
    /// `talk_id` は stale ガード用（現行 slot と不一致なら棄却される）、
    /// `id` は解決に用いる選択肢 ID。
    ResolveChoice { talk_id: TalkId, id: String },
    /// 選択待ちの解除＋トーク終了指示（下流では Close funnel へ写像される）。
    ///
    /// `talk_id` は stale ガード用。
    CancelChoice { talk_id: TalkId },
}

/// 区切りを解く指示を再生の側の受け箱（dispatcher）へ直に入れる送り口。
///
/// 中身は受け箱へ 1 件入れる関数で、入れられたかを返す。このクレートは受け箱の型を知らないので、
/// 受け箱を持つ側が作る。
#[derive(Clone)]
pub struct ReleaseLine(Arc<dyn Fn(FlowId, TimePoint) -> bool + Send + Sync>);

impl ReleaseLine {
    /// 受け箱へ 1 件入れる関数から送り口を作る。関数は入れられたかを返す。
    pub fn new(send: impl Fn(FlowId, TimePoint) -> bool + Send + Sync + 'static) -> Self {
        Self(Arc::new(send))
    }

    /// 流れ `flow` の区切りを `at` に解く指示を受け箱へ入れる。受け箱が止まっていれば `Err`。
    pub fn send(&self, flow: FlowId, at: TimePoint) -> Result<(), SendError<()>> {
        if (self.0)(flow, at) {
            Ok(())
        } else {
            Err(SendError(()))
        }
    }
}

impl fmt::Debug for ReleaseLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ReleaseLine")
    }
}

/// 区切りを解く責めの取っ手（流れの識別と再生の側の受け箱への送り口）。
///
/// 使い切りで、[`release`](Self::release) が解く指示を 1 つだけ送る。送り口は kanade の線を通らず
/// 受け箱へ直に入れるので、ほかの命令との順は約束しない。それで困らないのは、取っ手がその流れの
/// 開始を受け箱が扱った後にしか生まれず、再生していない流れの指示は再生の側が捨てる
/// （`release_wait_stale`）から。受け箱が止まった後の送りは `Err` を返すだけで、受け箱の停止を妨げない。
#[derive(Debug)]
pub struct ReleaseHandle {
    flow: FlowId,
    line: ReleaseLine,
}

impl ReleaseHandle {
    /// 流れの識別と受け箱への送り口から取っ手を作る。
    pub fn new(flow: FlowId, line: ReleaseLine) -> Self {
        Self { flow, line }
    }

    /// 解く区切りの流れ。
    pub fn flow(&self) -> FlowId {
        self.flow
    }

    /// 区切りを `at` に解く指示を受け箱へ送る。
    pub fn release(self, at: TimePoint) -> Result<(), SendError<()>> {
        self.line.send(self.flow, at)
    }
}

/// talk → kanade への選択待ち成立通知（[`TalkDone`] と同じ done ポートを流れる）。
///
/// 同一ポートを流れるため、同一 talk についての選択待ち成立と再生完了は
/// 因果順が保存される。
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceWaiting {
    /// 選択待ちに入った talk（stale ガード用）。
    pub talk_id: TalkId,
    /// 候補選択肢 ID 列（照合用・表示順を保存する）。
    pub choice_ids: Vec<String>,
    /// トーク表示完了の絶対の時刻（占有の終わり・duration 権威）。
    ///
    /// タイムアウト計測の起点はこの値であり、再生層以外の時間基準を導入しない。
    pub display_end: TimePoint,
    /// バリアのタイムアウト指令。語彙は 3 値:
    ///
    /// - `None` — 未指定。下流の既定値へ委譲する。
    /// - `Some(d)`（`d` が 0 以下）— 無効化。計測せず選択待ちを無期限に継続する。
    /// - `Some(d)`（`d` が正）— 明示の長さ指定。
    ///
    /// この層では写像も既定値の適用も行わない（指令をそのまま搬送する）。
    pub timeout_directive: Option<TimeDelta>,
}

/// 終端理由 3 値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkEndReason {
    /// `\e`／末尾到達／空列。
    Ended,
    /// `\-`（終了要求）。
    Quit,
    /// Close による中断（中断も ACK として通知される）。
    Interrupted,
}

/// 再生完了通知（sakura → dispatcher → `KanadeMsg::TalkDone`）。通算高々 1 回。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TalkDone {
    pub talk_id: TalkId,
    pub reason: TalkEndReason,
    /// 閉じ指示で止まった時点で、台本が終了（`\-`）を予約していたか。
    /// `reason == Interrupted` のときだけ意味を持つ。自然に終わったときは false。
    pub quit_reserved: bool,
    /// 中断位置（台本の先頭からの UTF-16 の単位の数）。分からないときと、中断でないときは `None`。
    pub break_position: Option<usize>,
}

impl TalkDone {
    /// 中断位置の無い完了を作る。
    pub fn new(talk_id: TalkId, reason: TalkEndReason, quit_reserved: bool) -> Self {
        Self {
            talk_id,
            reason,
            quit_reserved,
            break_position: None,
        }
    }
}

#[cfg(test)]
mod tests;
