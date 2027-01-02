//! # areka-kanade — kanade（奏でる）エンジン
//!
//! kanade は areka の**運行表（scheduling state machine）の正本**であり、
//! ghost の boot / steady / close 各フェーズの運行判断を担うエンジンである。
//! アーキテクチャは **純粋状態機械＋アクターシェル＋メッセージ境界差し替え**の
//! 三層構造をとる（純粋な運行判断・副作用実行のアクターシェル・差し替え可能な
//! SHIORI 境界）。
//!
//! ## 本クレートが持つ正本（canonical source）
//!
//! - **運行表の正本**: 運行状態機械（`schedule/`）が ukadoc
//!   Reference 表に基づく遷移判断を一手に担う。mock fixture・状態機械の期待列・
//!   ハーネスの assert はすべてこの正本から導出される。
//! - **talk 契約**: talk 起動契約型（[`TalkId`](areka_talk::TalkId) / [`StartTalk`](areka_talk::StartTalk) /
//!   [`TalkDone`](areka_talk::TalkDone) / [`TalkEndReason`](areka_talk::TalkEndReason)）の定義は
//!   `areka-talk` クレートにあり、使う側はそこから直接引く。
//!
//! ## 依存規律
//!
//! talk 契約の物理正本（`areka-talk`）は `std` のみに依存し、areka-shiori-client 型・areka-actor 型に
//! 一切依存しない。

pub mod actor;
pub mod anchor_input;
mod answer;
#[cfg(test)]
mod answer_test_support;
pub mod change;
pub mod host_post;
// 殻で答えるリソース照会（`KanadeMsg::ResourceQuery`・`ReferencedResourceQuery`）。`actor.rs` を薄く保つための分室。
mod actor_resources;
// 殻が片付けのときに溜まった通知を捨てる。
mod actor_backlog;
// 殻が SHIORI からの post を運行表の入力へ写す。
mod actor_host_post;
// 殻の移動の終わりの知らせの口（入力への写し・往復の後に区切りを解く）。
mod actor_move_complete;
// 殻の他のゴーストから届いたイベントの口（入力への写し・結果の返信）。
mod actor_other_ghost;
// 殻の SSTP の 3 つの入口の返事（返事の控え・最初の往復の写し・返事の送り）。
mod actor_sstp;
// 殻の停止と通知の手 4 つ（`actor.rs` を薄く保つための分室・殻は同じ名前で使う）。
mod actor_stop;
// 殻が再生の側へトークの指示を送る口。
mod actor_talk;
// 殻が翻訳の依頼（`Action::Translate`）を実行する 1 関数（呼び手は `actor` の `execute_batch` の腕）。
mod actor_translate;
pub mod msg;
pub mod online;
pub mod other_ghost;
pub mod pass_thru;
mod private_event;
pub mod request_origin;
// schedule の消費者はランタイム層の actor.rs シェル（[`crate::actor::spawn_kanade`]）。
pub(crate) mod schedule;
pub mod shiori;
// SSTP の入口の外向けの型と検査（MCP の側と送出の檻が使う正本・std だけ）。
pub mod sstp;
pub mod status;
pub mod status_query;
pub mod translate;

pub use actor::{spawn_kanade, spawn_kanade_translating, spawn_kanade_with_stop_sink};
pub use anchor_input::AnchorInput;
pub use answer::{AcceptedAnswer, AnswerKind, AnswerOutlet, install_answer_outlet};
pub use change::{
    BootOrigin, CancelReason, ChangeHandoff, ChangeOrigin, ChangeRequest, ChangeTarget,
    ChangedFrom, GapLeft, GapRaise, KanadeNotice, MarkedEnd, RaiseOutcome, ReloadScope,
    ShioriMethod, TalkGap,
};
pub use msg::{
    ChoiceInput, ClickButton, CloseReason, EventId, HoverEdge, KanadeConfig, KanadeMsg,
    KanadeStopCause, KanadeStopped, MouseButton, MouseEventKind, MouseInput, MoveCompleteNotice,
    MoveFinished, MoveResult, ReferencedResourceQuery, ScriptRaise, ShioriCall, ShioriDownKind,
    ShioriFailure, ShioriFault, ShioriFaultKind, ShioriMsg, ShioriOutcome, SstpQuery,
};
pub use online::OnlineCounter;
pub use other_ghost::{OtherGhostEvent, OtherGhostId, OtherGhostOutcome};
pub use schedule::choice::script_body;
pub use shiori::{
    ShioriBackend, ShioriBusy, ShioriConnection, ShioriCut, ShioriProbe, ShioriUnblock, WaitBudget,
    spawn_shiori_actor,
};
pub use status::{BalloonBinding, ExecutionSnapshot, ExecutionStateUpdate, ExecutionStatus};
pub use status_query::{SCRIPT_BUSY, StatusQueryReply};
pub use translate::{ScriptExpander, TranslateSeams};

/// ukadoc Reference 表の実装正本（純粋関数群）を露出する公開ファサード。
///
/// `schedule/` は `pub(crate)` に閉じるが、`tests/` 配下の統合テストクレートは
/// `pub(crate)` を参照できない。fixture・検証・実装が単一の正本を共有することを
/// 成立させる唯一の経路として、外（`tests/`・`areka`・`areka-ghost`）が使う Reference 表構成関数
/// だけを本ファサード経由でクレート公開面に露出する（`areka_kanade::events::on_boot(&config)` 等）。
/// 運行状態機械の内部（Phase／State／Action／Input／step 本体・遷移ロジック）は
/// `pub(crate)` のまま非公開に保つ。
pub mod events {
    pub use crate::schedule::events::{
        ALLOWED_EVENT_IDS, SourceEvent, baseware_version, is_allowed_event_id, on_boot,
        on_choice_named, on_choice_select, on_choice_select_ex, on_choice_timeout, on_close,
        on_close_notify, on_first_boot, on_ghost_changing, on_initialize, on_mouse_double_click,
        on_mouse_drag_end, on_mouse_drag_start, on_mouse_move, on_second_change, on_translate,
        raise,
    };
    pub use crate::schedule::events_close_all::{on_close_all, on_close_all_notify};
}

/// SHIORI Resource 照会増分の公開ファサード（[`events`] と同じ露出規律）。
///
/// boot 系列の username prefetch（`schedule/boot.rs`・OnInitialize 後・OnFirstBoot 前）で使う
/// リソース照会構築関数・結果語彙・注入シームを、クレート公開面へ露出する。ghost が
/// [`spawn_kanade`] へ [`resources::ResourceSink`] を注入し、`tests/` がハーネスの期待値導出
/// （`expected_call(resources::resource_get("username", ..))`）に用いる唯一の経路。
/// 運行状態機械の内部（Phase／State／Action／step 本体）は `pub(crate)` のまま非公開に保つ。
pub mod resources {
    pub use crate::schedule::resource_id::{
        BOOT_DEFAULT_POSITION_IDS, NumberedResource, ResourceId,
    };
    pub use crate::schedule::resources::{
        ALLOWED_RESOURCE_IDS, ResourceOutcome, ResourceSink, is_allowed_resource_id, resource_get,
    };
}

/// script 種別のログの公開ファサード（[`events`] と同じ露出規律）。
///
/// 運行表の出口が出す記録の target・表示の語・1 件を出す手を、MCP の側（`areka` の `get_log` の
/// 読み口のテスト）が同じ正本で使うための唯一の経路。
pub mod script_log {
    pub use crate::schedule::script_log::{
        PLAIN_LABEL, SSTP_SEND_LABEL, TARGET, emit, event_label,
    };
}
