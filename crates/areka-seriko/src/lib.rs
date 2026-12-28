//! SERIKO アニメーションエンジン (⑤)。
//!
//! サーフェスの解決・状態・発行・構築・アクターの各責務をモジュールへ分割する。
//! 各モジュールは非公開とし、クレートの公開 API はこの crate root からの `pub use`
//! re-export に集約する（唯一の公開面・idiomatic な re-export パターン）。
//!
//! - 解決層 [`SurfaceResolver`]／[`SurfaceTarget`]: `Emote{key}` を解決結果へ写す純粋層。
//! - 状態層 [`ScopeStates`]／[`ApplyOutcome`]／[`BindApplyOutcome`]: per-scope
//!   surface 状態・冪等ガードと、動的 bind 適用結果に応じた表示発行の判定。
//! - 発行層 [`DisplayCommand`]／[`SurfaceOutput`]／[`MockSurfaceOutput`]: emo への表示指令と発行先抽象。
//! - アクター層 [`SerikoMsg`]／[`SerikoReplace`]／[`SerikoSink`]／[`spawn_seriko`]: 独立スレッド稼働・単一発行点・定義の差し替え。
//! - 構築層 [`build_static_bindset`]: bindgroup default → 静的 `BindSet`（恒等写像）。
//! - アニメ定義表 [`AnimationTable`]／[`LoopAnimation`]／[`LoopTrigger`]／[`LoopFrame`]: `EmoWorld`
//!   からの boot 時不変スナップショット（[`LoopTrigger`] の 7 種を採る・method 構築時 1 回解決）。
//! - タイムラインの乱数 [`seeded_rng`]／[`LoopRng`]: 1/N 抽選に使う決定論の純粋 PRNG
//!   （現在コマの判定と抽選そのものは crate 内）。
//! - ループ統括層 [`SerikoLoopConfig`]／`LoopRuntime`（crate 内）: 二層時間（毎秒抽選×サブ秒進行）の
//!   統括・per-(scope, slot) 再生状態・`tick_into`（引き金と働きのコマを今の時刻まで当てる→抽選→進行→PatternState 差分）・`on_surface_changed`。
//! - bind 解決層 [`BindResolver`]／[`BindNamespace`]／[`scope_namespace`]: `(カテゴリ, パーツ)`
//!   → 着せ替え ID の名前解決と scope→名前空間写像を担う純関数群（descript の読み `BindGroupDefaults`
//!   から組む）。
//! - bind ポリシー層 [`BindChoicePolicy`]／[`BindResolver::policy`]:
//!   `bindoption` 宣言からカテゴリの 3 値ポリシー（mustselect／既定／複数可）を導く純関数群。
//! - 着せ替えの一覧 [`dress_list`]／[`DressItem`]: スコープの今の絵で操作できる着せ替えの値。

mod actor;
mod bind;
// 着せ替えの一覧の値。
mod bind_list;
// 働きのコマを時刻の順に当てる係。
mod calls;
mod cost_diag;
mod looper;
mod output;
mod pace;
// コマの状態を内容で引く表。
mod pattern_intern;
// 後から見えた部品の起点と時計の控え。
mod origin;
// 部品の時計。持ち主は looper。
mod parts;
mod resolve;
// 面 1 つを時点 T まで進める口。
mod settle;
// シェルの差し替えの戻り先。
mod shell_fallback;
// 今のシェルとバルーンの事実と `\s`・数の `\b` の判定。
mod skin_facts;
mod state;
// 止める・捨てる記録。
mod stop_log;
mod table;
mod table_calls;
// 再生表の `import` の行の展開。
mod table_import;
// 表の option の写し。
mod table_options;
// 文字が現れる時刻の写し。使うのは一番上の面の配線。
mod talk;
mod timeline;
// 引き金の判定。使うのは一番上と部品の配線。
mod trigger;

#[cfg(test)]
#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

// 検体を窓口から取得しプロセス寿命で保持する共有の受け口。
#[cfg(test)]
mod sample_test_support;
// 層をまたぐテストの道具の受け口。
#[cfg(test)]
#[path = "lib_test_support.rs"]
mod test_support;

pub use actor::{ACTOR_COMMAND, BIND_COMMAND, BIND_NOEVENT_COMMAND};
pub use actor::{NamingDefaults, SerikoMsg, SerikoReplace, SerikoSink, spawn_seriko};
pub use bind::{
    AppliedBind, BindChoicePolicy, BindNamespace, BindResolver, DefaultBinds, DressCarry,
    NamedBindResult, apply_named_bind, apply_named_category, build_static_bindset, scope_namespace,
};
pub use bind_list::{DressItem, dress_list};
pub use looper::SerikoLoopConfig;
pub use output::{DisplayCommand, MockSurfaceOutput, RebaseKind, RebasedShow, SurfaceOutput};
pub use resolve::{BalloonResolve, SurfaceResolver, SurfaceTarget, resolve_balloon_key};
pub use settle::{settle_surface, settle_time};
pub use shell_fallback::{ShellFallbackOutcome, ShellSurfaceFallback};
pub use skin_facts::{SkinFacts, SkinLookup, balloon_missing, surface_missing};
pub use state::{
    ApplyOutcome, BindApplyOutcome, DressNote, PatternApplyOutcome, ScopeStates, Slot, StageFace,
    StageNote,
};
pub use table::{
    AnimationTable, FrameAct, FrameWait, LapLength, LoopAnimation, LoopFrame, LoopTrigger,
};
pub use table_options::{ExclusiveTargets, LoopOptions};
pub use talk::TextRouting;
pub use timeline::{LoopRng, seeded_rng};
