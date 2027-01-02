//! SHIORI の helper を起こして話す親の側の transport lib。
//!
//! 本クレートは x64/arm64 ネイティブで動作するホスト側の transport を提供する
//! （helper は別クレート `areka-shiori-host`）。共有ワイヤ規約は
//! `areka-shiori-host-ipc`（proto）を cargo 依存で共有する。
//!
//! # モジュール構成
//! - [`process_host`] — `ProcessHost`（helper spawn / 非ブロッキング生存監視 /
//!   終了分類）。判定の純ロジックは `std::process` の上だけで組み、Win32 の束縛は起こし方
//!   （`CREATE_NO_WINDOW`・Job Object）と待ち方・標準エラーの読みに使う。
//! - [`parent_window`] — `ParentMessageWindow`（HELLO ハンドシェイク観測 /
//!   `pump_until_hello_or`）。`wintf-winmsg-executor` の message-only 窓。
//! - [`charset`] — `Charset`（任意の文字コードを列挙せず表す newtype）と `LabelError`、
//!   セッションの交渉状態 `CharsetNegotiator`／復号方針 `CharsetPolicy`。ラベル解決・
//!   符号化・復号を `encoding_rs` へ委ねる。純粋・決定的（副作用はログのみ）。
//! - [`shiori3`] — SHIORI/3.0 ワイヤコーデック（`build_request` / `parse_response`）。純粋・決定的。
//! - [`shiori2`] — SHIORI/2.x の書き方（版の型 `ShioriVersion`・確かめの要求と判定 `VersionVerdict`）。純粋・決定的。
//! - [`makoto`] — MAKOTO/2.0 の書き方（`build_execute` / `parse_reply`）。純粋・決定的。
//! - [`client`] — `Shiori3Client`（`get`/`notify` の出口 API）。codec build → `send_request` →
//!   parse → `RequestError` 統合を結線する。
//! - [`error`] — 構造化エラー型（`thiserror`）。
//! - [`lifecycle`] — helper のライフサイクル管理（`HelperLifecycle` による生存の観測と正常終了要求 /
//!   `ShutdownError` shutdown 失敗語彙）。クレート直下に公開 re-export。

// 単体テストが `#[path]` で引く結合テストの道具（`tests/common`）は自分を `areka_shiori_client` と呼ぶ。
#[cfg(test)]
extern crate self as areka_shiori_client;

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
/// 通信の文字コード（`Charset`）・ラベル解決の失敗理由（`LabelError`）・
/// セッションの交渉状態（`CharsetNegotiator`）と復号方針（`CharsetPolicy`）。
pub mod charset;
pub mod client;
pub mod error;
/// DLL と helper の選び分け（機械の種類の読み手・候補の並び・helper の置き場）。
pub mod helper_select;
/// SHIORI からの札の受信窓（`HostInbox`）。
pub mod host_inbox;
/// 本体の受け側の口（`HostRequestSink`）と既定の受け側（`RejectingHostSink`）。
pub mod host_sink;
/// helper 孤児化防止（Job Object・KILL_ON_JOB_CLOSE）。Job Object の呼び出しをここへまとめる。
mod job;
pub mod lifecycle;
pub mod makoto;
pub mod parent_window;
/// 要求と応答で運ぶ見出しの頭の一覧と、頭の一致。
pub mod pass_thru;
pub mod process_host;
/// 要求の追加のヘッダの入れ物（`RequestHeaders`・解釈しない wire 値）。
pub mod request_headers;
pub mod shiori2;
pub mod shiori3;
pub mod shiori4;
/// `Child` を持たないスレッドから helper を終わらせる取っ手（`TerminateProcess` の呼び出しをここへまとめる）。
mod terminator;

pub use charset::{Charset, CharsetNegotiator, CharsetPolicy, LabelError};
pub use client::{CarriedReply, Shiori3Client, map_get_reply};
pub use error::{HandshakeError, RequestError, ShioriError, SpawnError};
pub use host_inbox::{HostInbox, INBOX_STOP_TIMEOUT};
pub use host_sink::{HostAnswer, HostRequestSink, RejectingHostSink, log_to_tracing};
pub use lifecycle::{HelperLifecycle, HelperStatus, ShutdownError};
pub use parent_window::{ParentMessageWindow, SendError, WindowCreationError};
pub use pass_thru::{MCP_PASS_THRU, PASS_THRU_PREFIXES, SSTP_PASS_THRU, has_prefix};
pub use process_host::{
    ExitKind, HelperHandle, PARENT_HWND_ENV, REQUEST_TIMEOUT, poll_exit_kind, spawn,
};
pub use request_headers::{RequestHeaders, ValueReply, request_of};
pub use shiori2::{ShioriVersion, VersionVerdict};
pub use shiori3::{
    EncodedRequest, Method, ParsedResponse, ShioriRequest, build_request, parse_response,
};
pub use shiori4_host::protocol as host_protocol;
pub use terminator::HelperTerminator;
