//! 契約層（contract）— 再生の受け箱の型・システム変数の凍結像・cue の運搬名。
//!
//! - kanade との授受型（[`TalkId`](areka_talk::TalkId)/[`StartTalk`](areka_talk::StartTalk)/
//!   [`TalkDone`](areka_talk::TalkDone) ほか）の定義は `areka-talk` にある。
//! - 出力契約と cue の型（[`CueSink`](dola::cue::CueSink)・[`TalkCue`](dola::cue::TalkCue)・
//!   担当の分類 [`cue_target_of`](dola::cue::cue_target_of)）の定義は `dola::cue` にある。
//! - `SakuraMsg`/`TalkHandle` は sakura 固有（kanade↔sakura 契約の外）ゆえ本層に定義を置く。

use areka_talk::{StartTalk, TalkId};
use dola::TimePoint;

// ── sakura 固有（kanade↔sakura 契約の外・本層に物理定義） ──

/// トーク 1 本だけを回す包み（`spawn_talk`・`talk_handler`）の inbox メッセージ。
///
/// 本番の配送（areka-ghost の dispatcher）は使わず、`Playback` を直に呼ぶ。
#[non_exhaustive]
pub enum SakuraMsg {
    /// talk 起動（spawn_talk が spawn 直後に自己投函する。外部からは送らない）。
    Start(StartTalk),
    /// 時刻前進（注入式）。最初の刻みの時刻が台本の起点になる。
    Tick(TimePoint),
    /// 中断（単一 Close funnel）。areka-actor 停止規約の Close 相当。
    Close,
    /// 選択解決。選択待ち（barrier）で止まった talk へ、選ばれた選択肢 id を渡す。
    /// 前の選択待ちを引き継いだ talk では、区切りより先に届いても覚えておき、区切りで使う。
    ResolveChoice { id: String },
    /// 知らせの処理を待つ区切りを時刻 `at` に解く。`talk_id` が今のトークと違えば捨てる。
    ReleaseWait { talk_id: TalkId, at: TimePoint },
}

/// spawn_talk の返り値: 中断/時刻注入の投函端＋join ハンドル。
pub struct TalkHandle {
    /// Tick / Close の投函端（Start は spawn_talk が投函済み）。
    pub inbox: std::sync::mpsc::Sender<SakuraMsg>,
    /// 非 RAII join ハンドル（終了の同期）。
    pub actor: areka_actor::ActorHandle,
}

// システム変数展開の消費側契約型（定義は `crate::sysvar`）。下流は安定パス
// `areka_sakura::contract::*`（＝lib.rs で glob 再輸出）から参照できる（値源非所有・凍結像消費）。
pub use crate::sysvar::SystemVarSnapshot;

// ── `\C` 追記の運搬名 ──

/// 追記の始まりを運ぶ `CueCommand::Custom` のコマンド名（引数は空）。
pub const APPEND_TAG_CARRIER: &str = "\\C";

// ── `\f` 文字装飾の運搬名 ──

/// `\f` 装飾を運ぶ `CueCommand::Custom` のコマンド名（消費側はこの名前で自己選別する）。
///
/// キーごとに typed な cue を新設せず、`\!` コマンドと同じ 1 本の汎用キャリア
/// （[`CueCommand::command_carrier`](dola::cue::CueCommand::command_carrier)）へ載せる。名前が合わない消費者
/// （ghost・seriko）は既存の `\!` の規約どおり無視する。
pub const FONT_TAG_CARRIER: &str = "\\f";

// ── `\p[n]`（n≧2）の名指しの運搬名 ──

/// スコープ 2 以降の名指し `\p[n]` を運ぶ `CueCommand::Custom` のコマンド名（対象のスコープは `actor`）。
///
/// `\f` と同じ再生時間 0 の汎用キャリアで、引数は空か [`SURFACE_FOLLOWS_MARK`] 1 つ。
pub const SCOPE_TAG_CARRIER: &str = "\\p";

/// 名指しのキャリアの引数の印: 時間を使う命令や次のスコープの切り替えより前に、そのスコープへの
/// シェルの面の指令が続く。
pub const SURFACE_FOLLOWS_MARK: &str = "surface";
