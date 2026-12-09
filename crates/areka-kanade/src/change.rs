//! 切替の語彙。
//!
//! ゴーストの切替の要求・停止通知に載せる切替の中身・運行の通知・起動の由来の型だけを置く。
//! 判断は持たない。どの型も `Debug, Clone, PartialEq, Eq` を持ち、決定論テストで丸ごと
//! 突き合わせられる。

use crate::msg::KanadeStopped;

/// 切替の要求（UI → kanade）。名前の突き合わせは UI 側で済んでいる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRequest {
    pub target: ChangeTarget,
    pub origin: ChangeOrigin,
    /// 真なら送り出す側へ `OnGhostChanging` を送る。
    pub raise_event: bool,
}

/// 切替先（`OnGhostChanging` の Ref0〜3 の材料）。`sakura_name` は無ければ空。`dir` は絶対パスの文字列。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeTarget {
    pub sakura_name: String,
    pub name: String,
    pub dir: String,
}

/// 切替の出どころ（`OnGhostChanging` の Ref1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeOrigin {
    /// 利用者がメニューから選んだ。
    Manual,
    /// 台本（`\![change,ghost,..]`）から求められた。
    Automatic,
}

impl ChangeOrigin {
    /// Reference に載せる綴り（`manual`／`automatic`）。
    pub fn as_ref_str(self) -> &'static str {
        match self {
            ChangeOrigin::Manual => "manual",
            ChangeOrigin::Automatic => "automatic",
        }
    }
}

/// 停止通知に載せる切替の中身（kanade が切替の相を経て止まったことの証）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeHandoff {
    /// `OnGhostChanging` が返した台本（送らなかった・204・失敗は `None`）。
    pub script: Option<String>,
}

/// 切替の中止の理由（記録の語彙）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    /// 利用者が中断した。
    UserBreak,
    /// 終了要求が来て切替を取りやめた。
    CloseRequest,
    /// kanade が受理しなかった（終了要求と競合）。
    Rejected,
}

/// 運行の通知（kanade → UI の 1 本の線）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KanadeNotice {
    /// 定常に入った。
    Steady,
    /// 切替を中止した（定常へ戻る。ただし終了要求・`\-` の予約が勝った場合は、このあと停止へ進む）。
    ChangeCancelled { reason: CancelReason },
    /// kanade が止まった。
    Stopped(KanadeStopped),
    /// 起動の台詞を終えた（起動ごとに 1 回・定常に入った後）。`script` は起動の台本（無ければ `None`）。
    BootTalkEnded { script: Option<String> },
    /// 起動の先読みで SHIORI が答えた既定位置の値（空でない `Value` だけ・`(語, 値)`・0 件でも送る）。
    DefaultPositions { values: Vec<(String, String)> },
}

/// 起動の由来（`KanadeConfig::boot_origin`）。起動の根を選ぶ表の入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootOrigin {
    /// ふつうの起動。
    Plain,
    /// 切替で来た。
    ChangedFrom(ChangedFrom),
    /// 他のゴーストから呼ばれた（`OnGhostCalled` の根・中身は呼んだゴーストの情報）。
    Called(ChangedFrom),
    /// 前回のゴーストが落ちて既定へ戻った（`OnBoot` の Ref6＝`halt`・Ref7＝落ちたゴースト名）。
    Halted { ghost_name: String },
    /// ネットワーク更新で読み直した。`id`（許可表の綴り）と Reference を起動の知らせとして送る
    /// （`OnGhostChanged`・`OnBoot` の代わり・204 でも `OnBoot` へ続けない）。
    Updated {
        id: &'static str,
        references: Vec<String>,
    },
    /// 読み直しで起こし直した。起動の知らせ（台詞を求める GET）を 1 つも送らない
    /// （`OnFirstBoot` も送らない・情報の通知は送る・3.4・4.3）。
    Reloaded { scope: ReloadScope },
}

/// 読み直しの対象（[`BootOrigin::Reloaded`] の中身）。`Shiori` のときだけ `OnInitialize` の
/// Ref0 に `reload` を載せる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadScope {
    /// ゴーストごと読み直した（`OnInitialize` は References なし）。
    Ghost,
    /// SHIORI だけ読み直した（`OnInitialize` の Ref0＝`reload`）。
    Shiori,
}

/// 直前のゴーストの情報（`OnGhostChanged` の Ref0〜3）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFrom {
    pub sakura_name: String,
    pub script: String,
    pub name: String,
    pub dir: String,
}

/// 汎用の入口の GET／NOTIFY の別（`ShioriCall` の `Get`／`Notify` に写す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShioriMethod {
    Get,
    Notify,
}

/// 汎用の通知の入口で送ったイベントの結果（kanade → 送り手・`KanadeMsg::RaiseEvent` の返信端）。
///
/// 写すのは最初の往復の結果だけで、運行表の判断（許可表・定常・置き換え）は変えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaiseOutcome {
    /// 許可表に無い名前（送っていない）。
    NotAllowed,
    /// 定常でないか、終了・切替の保留中（送っていない・積んでもいない）。
    NotSteady,
    /// 空でない台本が返った（空白だけも台本）。
    Script,
    /// 返事なし（204・空の台本・エラー応答・NOTIFY の完了）。
    NoReply,
    /// 往復が失敗した（kanade は終了系列へ進む）。
    Failed,
}

/// 台詞の切れ目の口に添える印のイベント（シェルの切替の `OnShellChanging` と shiori の読み直しの `OnDestroy`）。
///
/// 口（`KanadeMsg::AwaitTalkGap`）は印の有無で振る舞いを分ける。印が無ければ切れ目を待つだけで、
/// 印があれば先にこのイベントを送り、その応答の台詞を追う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapRaise {
    /// イベント名（許可表 `ALLOWED_EVENT_IDS` の要素）。
    pub id: String,
    /// Ref0〜Ref n（欠番は空文字列・詰めない）。
    pub references: Vec<String>,
    /// GET か NOTIFY か。
    pub method: ShioriMethod,
}

/// 台詞の切れ目の口の結果（kanade → 依頼した側・ちょうど 1 回）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TalkGap {
    /// 定常・再生中のトーク無し・終了とゴースト切替の保留無しに達した。
    /// `script` は印の台詞の台本（印の無い依頼・印が台詞を返さなかったときは `None`）。
    Reached {
        marked: Option<MarkedEnd>,
        script: Option<String>,
    },
    /// 印の台詞を利用者が中断した（終了系列へは進んでいない）。
    CancelledByUser,
    /// 切れ目に達しないと決まった。
    Left { reason: GapLeft },
    /// 印のイベントを送らなかった（許可表に無い）。
    NotSent { outcome: RaiseOutcome },
}

/// 印の台詞の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkedEnd {
    /// 印の台詞が最後まで流れた（選択肢の時間切れの解除を含む）。
    Completed,
    /// 別のトークに置き換わった。
    Replaced,
    /// 印のイベントが台詞を返さなかった。
    NoTalk,
}

/// 切れ目に達しないと決まった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapLeft {
    /// 依頼が届いたとき定常でなかった（起動系列・終了系列・終了の保留あり）。
    NotSteady,
    /// 待っている間に終了系列へ入った・終了の保留が立った。
    Closing,
    /// 待っている間にゴースト切替の相へ入った・ゴースト切替の保留が立った。
    GhostChange,
}

#[cfg(test)]
#[path = "change_tests.rs"]
mod tests;
