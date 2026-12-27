//! # areka-emo-present — emo ⑥ render engine 提示段（三段直列チェーン 3/3）
//!
//! `areka-emo-atlas`（1/3・アトラス正本）→ `areka-emo-compose`（2/3・純粋合成）→
//! 本クレート `areka-emo-present`（3/3・提示段）と連なる emo track の最終段である。
//! 上流が生成した静的合成済みビットマップ `ComposedSurface` を、wintf の WUC
//! （Windows.UI.Composition）表示面へアップロード・提示する。当たりは描画面の入れ物の α を読む。
//! 合成そのものは上流の責務であり、本段は「表示の記録・キャッシュ・指令適用・当たり」を
//! UI スレッド上で統括する。
//!
//! ## 指令 API 契約正本（command-API contract source of truth）
//!
//! 指令 API（`PresentCommand`）の形は本クレートが定義し、下流の seriko-engine が消費する。指令は
//! `Send + 'static` 所有形（`areka-actor` の envelope 規約準拠）で、非表示への写像と alias → u32 解決は
//! 発行側（seriko）の責務。本段は解決済みの指令を受け取って適用する。
//!
//! ## 依存方向（強制）
//!
//! `areka-parsers → areka-emo-atlas → areka-emo-compose → areka-emo-present`
//! （＋ `wintf`・`areka-actor`）。逆方向（`wintf → emo-present` 等）の import は
//! 実装・レビューでエラーとして扱う。
//!
//! ## 構成
//!
//! 指令 API（[`command`]）・バルーン枠生成（[`balloon`]）・シェルの読み込み（[`shell_target`]）・
//! 合成キャッシュ（`cache`）・計画の節への写し（`draw_nodes`・`pub(crate)`）・窓装着（`mount`・`pub(crate)`）・
//! 提示統括（[`presenter`]）を備える。
//! [`presenter::EmoPresenter`] が上流部品を束ね、[`command::PresentCommand`] を UI スレッド上で適用する。

/// 素材の色空間の宣言の読み（`read_asset_space`）。シェルとバルーンの descript.txt の本文から `areka.colorspace` を読む。
pub(crate) mod asset_space;
/// scope 別バルーン系列解決の**単一権威**であり、解決した面画像を **シェルと同一の**
/// compose/present 経路へ載せる入力適合層。面 ID 単位の連鎖探索（`resolve_balloon_faces`）・scope 別バルーン定義の
/// 2 層マージ（`load_scope_balloon_model`）を公開し、`build_balloon_target` が
/// `attach_target` へ渡す `(EmoWorld, AtlasTable)` を組み上げる。
pub mod balloon;
/// スコープのバルーンの面ごとの定義の束（`ScopeBalloonDefinitions`・読み込みの時に作る）。
pub mod balloon_definitions;
/// 印の族（スクロールの矢印・クリック待ち）の表と名前の連鎖、番号ごとの絵の選び（`balloon_marker`）。
pub mod balloon_marker;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;
pub(crate) mod cache;
pub mod command;
/// 合成の色空間の宣言の読み（`read_compose_mode`）。ゴーストの descript.txt の本文から `areka.compose` を読む。
pub mod compose_mode;
/// 表示の段の装置の失敗の注入点（`DisplayFault`・テストビルドでだけ実体を持つ）。
pub(crate) mod display;
/// 計画を描画の木の節へ写す部品と、重ね方 → D2D の合成モードの写し（`mix_mode_of`）。
pub(crate) mod draw_nodes;
/// 装置ごとのアトラスの頁の GPU の絵と葉の命令の列の控え（`GpuAtlas`）。
pub(crate) mod gpu_atlas;
/// 当たり判定の並び → ID の形の列（`hit_shapes`）と、`region` のマスクの控え（`HitMasks`）。
pub(crate) mod hit_shapes;
/// 名前から絵のファイルを探す決まり（`face_digits_of`・`plain_image_rank`・拡張子の並びの定数）。
pub(crate) mod image_name;
/// 読み込みの記録を出すかどうかの口（`LoadRecords`）。読み込みの権威の入口が記録の行を切り替える。
pub(crate) mod load_records;
/// 窓装着・text 層スロット予約・非表示切替（`VisualMount`）。`pub(crate)` 内部モジュール（公開 API ではない）。
pub(crate) mod mount;
/// 画面の外の描き手（`OffscreenRenderer`）。使い捨ての描画の木に計画を写し、原寸の絵に描いて読む。
pub mod offscreen;
/// 提示統括（`EmoPresenter`）。計画・キャッシュ・節の写し・窓装着・当たり判定を UI スレッド上で結線する統括ハブ。
pub mod presenter;
/// k の政策（`ScalePolicy`・`derive_scale`）。author_dpi・表示倍率と合計の上限・DPI 不在縮退を
/// presenter の外で純関数化する層（k の**数学**は上流 `areka-emo-compose` の `scale` が担う）。
pub mod scale;
/// 透過の宣言の読み（`read_use_self_alpha`）。descript.txt の本文から `use_self_alpha` 系の値を読み、
/// 採った扱いを記録する。シェルとバルーンの入口が共用する `pub(crate)` 内部モジュール。
pub(crate) mod self_alpha;
/// 合成シェルが借りる相手のフォルダを探す口（`ShellLocator`）と、読み込みの対象（`ShellSource`）。
pub mod shell_locator;
/// シェルの読み込みの権威（`shell_target`）。シェルのフォルダから「焼いた絵＋面の表を必要な数だけ
/// 組める値」（`ShellTarget`）を作る入口（`load_shell_target`・記録を黙らせた `load_shell_target_quiet`）と、
/// fs を触らない核（`build_core`・テストは `build_shell_target` 経由）を持つ。「番号 → 面の画像」の
/// 名前の判定（`select_surface_images`）は、バルーンの系列解決と同じ実装（`image_name::face_digits_of`）を
/// 接頭辞 `surface` で共有する。
pub mod shell_target;
/// 合成シェルが借りる相手を読み、使うサーフェスをたどる段（`shell_weave`）。
#[allow(dead_code, reason = "読み込みの入口からまだ呼んでいない")]
pub(crate) mod shell_weave;
/// タグの倍率（`TagScale`）。横・縦・符号を持つ倍率の描く・大きさ・逆算・上限・文字の計算。
pub mod tag_scale;

/// 実適用 k の厳密型（上流 `areka-emo-compose` の正本を再輸出）。
///
/// [`EmoPresenter::applied_ratio`]・[`derive_scale`] の戻り型として公開署名に現れるため、消費側が上流
/// crate を直接依存に加えずとも型を名指しできるようにする（`areka_emo_compose::ScaleRatio` と同一型）。
pub use areka_emo_compose::ScaleRatio;
pub use balloon::{BalloonLoadError, build_balloon_target, build_balloon_target_from_faces};
pub use command::{PresentCommand, PresentError, PresentOutcome, TargetId};
pub use gpu_atlas::LeafTone;
pub use offscreen::OffscreenRenderer;
pub use presenter::{
    AppliedScale, ClientHit, EmoPresenter, NativeExtent, NeverShown, OverflowMargin, ScaleChange,
    TextSlotView,
};
pub use scale::{DEFAULT_AUTHOR_DPI, DisplayZoom, ScalePolicy, derive_scale};
pub use shell_target::{ShellLoadError, ShellTarget, load_shell_target, load_shell_target_quiet};
pub use tag_scale::TagScale;

#[cfg(test)]
#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

#[cfg(test)]
mod shell_load_transcript_tests;
