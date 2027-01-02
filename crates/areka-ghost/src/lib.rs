//! `areka-ghost` — ⓪ghost 結線層。
//!
//! descript.txt 起点のマウント解決（`areka_parsers::package::resolve_with_shell`）を入力として、
//! shiori 通信層（`areka-shiori-client` 経由の kanade shiori actor）・kanade（③）・
//! sakura（④・per-talk dispatcher 経由）・ticker（時刻供給）を起動順に結線し、
//! 終了時は逆順で統括する。
//!
//! # このクレートの構成
//!
//! - [`runtime`] — boot 手順・`GhostRuntime`・終了統括（`shutdown`／`into_parts`）・起動失敗の器
//!   （`GhostBootError`）。
//! - [`catalog`] — ベースウェアの根の目録（ゴースト・シェル・バルーンの列挙と素性・同梱バルーン）。
//! - [`catalog_lender`] — 合成シェルが借りる相手（ほかのシェル）のフォルダを探す。
//! - [`catalog_roots`] — 根の並び（上ほど先に探す）と、フォルダ名・根の比べ方。
//! - [`catalog_shells`] — シェルを探す 3 段と、根の最上位の `shell/` のシェル。
//! - [`config`] — 運行設定の値源解決（`KanadeConfig` 値源・shell descript 読解）。
//! - [`dispatcher`] — 永続的な要求元と一時的な再生アクターの非対称吸収。
//! - `dispatcher_hold`（crate 内） — dispatcher が持っている開始の扱い。
//! - `helper_launch`（crate 内） — 補助のプロセスを起こして DLL を読ませるまでの手順。
//! - `makoto_chain`（crate 内） — MAKOTO の鎖の入れ物。台詞をゴースト側、シェル側の順に通す。
//! - `makoto_link`（crate 内） — MAKOTO の DLL 1 本を受け持つスレッドと状態、外から終わらせる手の置き場。
//! - `makoto_peer`（crate 内） — MAKOTO の DLL 1 本の相手の口と失敗の種類、補助のプロセスを使う相手。
//! - `makoto_wiring`（crate 内） — MAKOTO の鎖の材料と、起動での組み立て。
//! - `outside_writes`（crate 内） — 実行系の外からの書きを数え、記憶を閉じる前に待つ部品。
//! - [`prop_get_sink`] — `\![get,property,…]` の受け口（値を引いて kanade へ返す）。
//! - [`prop_sink`] — 汎用プロパティ SET キュー（`areka.prop.set`）の受け口。
//! - [`prop_set_script_sink`] — `\![set,property,名前,値]` の受け口（書きの列へ積む）。
//! - [`prop_write_queue`] — `\![set,property]` の書きを届いた順に書く書きの列。
//! - [`relay`] — 相互依存の循環を解く汎用転送コンポーネント。
//! - `runtime_gate`（crate 内） — バルーンのフォルダつき・再生の開始の門つき・差し込みつきの起こす入口（`runtime` から公開）。
//! - [`script_raise_sink`] — `\![raise]`・`\![notify]` の受け口（台本が名前を書いたイベントを kanade へ頼む）。
//! - [`shell_id`] — シェルの識別子と、シェルの層の記憶の置き場。
//! - [`shiori_wiring`] — 本番の SHIORI 接続手続き（i686 helper 経由）。
//! - [`sink`] — 本番既定の記録先コンポーネント（`LogSink`）。
//! - [`sylphya_wiring`] — 統一プロパティシステム sylphya の起動と結線。
//! - [`talk_gate`] — 再生の開始を通すか持つかを外へ問う門の口。
//! - [`ticker`] — 差し替え可能な時刻供給コンポーネント。
//! - `translate_wiring`（crate 内） — 翻訳（`OnTranslate`）のための写しの源の結線。
//!
//! 公開 facade: `boot`／`boot_with_kanade_stop`／`boot_with_origin`／`boot_with_balloon`／`boot_with_gate`／
//! `boot_with_hooks`／`BootShell`／`BootHooks`／`GhostRuntime`／
//! `GhostBootOptions`／`ShioriWiring`／`TickerMode`／`GhostBootError`／`GhostParts`／
//! `GhostHandles`／`GhostShutdownError`／`SystemVarSource`／`SystemVarWiring` を re-export する。

pub mod catalog;
pub mod catalog_lender;
pub mod catalog_roots;
pub mod catalog_shells;
pub mod config;
pub mod dispatcher;
mod dispatcher_hold;
mod helper_launch;
mod host_post_parse;
mod host_request_sink;
mod makoto_chain;
mod makoto_link;
mod makoto_peer;
mod makoto_wiring;
mod outside_writes;
pub mod prop_get_sink;
pub mod prop_set_script_sink;
pub mod prop_sink;
pub mod prop_write_queue;
pub mod relay;
pub mod runtime;
mod runtime_gate;
pub mod script_raise_sink;
pub mod shell_id;
pub mod shiori_wiring;
pub mod sink;
pub mod sylphya_wiring;
pub mod talk_gate;
pub mod ticker;
mod translate_wiring;

// ログ捕捉の共有基盤。捕捉窓は crate 内でここ 1 箇所（実体は共有 crate `log-capture-kit`）。
#[cfg(test)]
mod test_log_capture;

// 偽の MAKOTO の DLL。
#[cfg(test)]
mod makoto_test_support;

// src の単体テストが分け合う道具。
#[cfg(test)]
mod test_support;

// MAKOTO の鎖の入れ物と材料、DLL の相手の口。
pub use makoto_chain::{MakotoHost, RetiredLinks, TeardownBegun};
pub use makoto_link::{AlreadyAbandoned, KillSlot};
pub use makoto_peer::{
    ExchangeFailure, KillPeer, LoadStage, MakotoConnector, MakotoLoadFailure, MakotoPeer,
};
pub use makoto_wiring::{
    LinkPlan, MAKOTO_TEARDOWN_GRACE, MAKOTO_UNLOAD_LIMIT, MakotoLimits, MakotoSide, MakotoWiring,
    SideSource, plan_side,
};
pub use outside_writes::OutsideWriteTicket;
pub use runtime::{
    BootHooks, BootShell, GhostBootError, GhostBootOptions, GhostHandles, GhostParts, GhostRuntime,
    GhostShutdownError, ShioriWiring, SystemVarSource, SystemVarWiring, TickerMode, boot,
    boot_with_balloon, boot_with_gate, boot_with_hooks, boot_with_kanade_stop, boot_with_origin,
};
// 再生の開始の門。
pub use talk_gate::{Admission, TalkGate};
// 根の目録（列挙と素性）。
pub use catalog::{
    BalloonDescriptNames, BalloonEntry, BasewareRoot, GhostEntry, Identity, RootMark, ShellEntry,
    sakura_name,
};
// 根の並びと、フォルダ名・根の比べ方。
pub use catalog_roots::{
    AliasKind, AliasUnusable, Aliases, BasewareRoots, GhostBalloons, Hidden, InstallRoot,
    ShellAlias, StoreKind, Survey, fold_key, same_folder_name, same_root,
};
