//! # areka-sakura — さくらスクリプト再生エンジン ④ sakura
//!
//! ## 責務
//!
//! SHIORI が返す Value（さくらスクリプト）を時間軸上で再生するエンジン。
//! 上流 [`areka_parsers::sakura::parse`] が生成する `Instruction` 列を
//! dola cue ドメインの `CueSheet` へ**純粋コンパイル**し、`TimedSchedule` を注入時刻で
//! 駆動して 2 系統——`CueTarget::Shell`→seriko（⑤）／`CueTarget::Balloon`→emo
//! text-layer（⑥）——へ発火を届け、終端で `TalkDone` を kanade（③）へ返す。
//!
//! ## 二層構成（compile / drive）
//!
//! - **compile**（純粋コンパイル）: `&[Instruction]` → `CompiledTalk{sheet, end, sections}`。
//!   clock・sink・talk_id・アクターを知らない決定的な写像層。
//! - **drive**（主のトーク 1 本の駆動）: 刻印済み `CueSheet` から dola の受動ランタイム
//!   [`dola::cue::CuePlayer`] を構築し、注入時刻（`Tick(TimePoint)`）で駆動して全 cue を演者 sink 群へ
//!   **broadcast** し、`TalkDone` を返す。配送・状態機械・完了判定は dola へ委譲する。
//!
//! 出力契約は演者非依存の**単一トレイト** [`dola::cue::CueSink`]で、
//! 演者側が relevance を判定するため、`SurfaceSink`/`TextSink` の 2 分割は持たない。
//!
//! 本番の入口は [`Playback`]（主のトークとパラレルの流れを 1 本のスレッドの上で時刻の順に配る置き場）で、
//! 配送（areka-ghost の dispatcher）が自分のスレッドで呼ぶ。
//!
//! 依存方向（左が上流・右向き import のみ許可）: `contract` → `compile` → `drive` → `playback`。
//! 例外は `drive` の `spawn_talk`・`talk_handler` だけで、[`Playback`] に主のトーク 1 本を渡して回す。
//!
//! ## 写像の正本
//!
//! 本クレートは `Instruction` → cue ドメインの**写像（マッピング）の正本**である
//! （scope→`ActorKey`・`Surface`→`Emote`・テキスト系→`Text`/`NewLine`/`Clear`・`at`＝台本の起点からの隔たり）。
//! **cue の型自体の正本は dola** が所有し、本クレートは消費する。
//!
//! wintf には依存しない（headless）。再生の時刻に `std::time::Instant` は使わない
//! （使うのは、台本の読みと組み立ての所要を測る所だけ）。

pub mod anchor_pair;
pub mod append;
pub(crate) mod break_position;
pub mod cluster;
pub mod compile;
pub mod contract;
pub mod drive;
pub mod duration;
pub mod held;
pub mod parallel;
pub(crate) mod parallel_flow;
pub mod playback;
pub mod reveal;
pub mod strict;
pub(crate) mod strict_tap;
pub mod sysvar;
pub mod talk_path;
pub mod timed;

pub use anchor_pair::{AnchorFinding, AnchorIssue, pair_anchors};
pub use compile::{
    ChoiceTimeoutDirective, CompiledTalk, compile, compile_parallel, parse_choice_timeout,
};
pub use drive::{spawn_talk, spawn_talk_on, talk_handler};
pub use parallel::{ParallelFault, ParallelRead, read_all};
pub use playback::{MainStart, ParallelStart, Playback, SectionSinks};
pub use sysvar::expand_system_vars;
pub use timed::{EasingChoice, TimedKind, TimedNote, TimedTiming, timed_directive_of};

// 下流は `areka_sakura::contract::*` 経由で参照する。
pub use contract::*;
