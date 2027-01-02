//! `EmoPresenter`（presenter.rs）: 提示段の統括ハブ（合成・キャッシュ・表示・当たりの一点結線）。
//!
//! 上流が組んだ部品（`ComposeCache`・`GpuAtlas`・`DrawNodes`・`VisualMount`・emo-compose の
//! `Composer`）を target ごとに束ね、指令 [`PresentCommand`] を UI スレッド上で適用する。計画と合成
//! そのものは emo-compose、計画 → 節の写しは `draw_nodes.rs`、面の生成・変換・描画は wintf の描画の木、
//! クリックの透過は wintf hit-test が描画面の入れ物の α で担い、本型は「指令を受けて、キャッシュ引き当て or 計画＋合成 →
//! 頁と葉の用意 → 節の写し・配置の書き込み → 可視制御 → 当たりの描き先の塗り」を
//! **一続きの UI スレッド呼び出し**として結線する。
//!
//! # UI スレッドアフィニティ（型で強制）
//!
//! `EmoPresenter` は COM/GPU 資源（`GpuAtlas` が保持する頁の絵と葉の D2D コマンドリスト）を
//! 内包するため **`!Send`**（NonSend）である。`unsafe impl Send` は置かず、`PhantomData<*const ()>` を
//! 併せ持つことで「他スレッドへ移動できない」ことを**構造（型）で**担保する。wintf World へ NonSend
//! 資源として登録するか example が直接所有し、`apply`/`attach_target`/`read_back` は必ず UI スレッド
//! （NonSend 到達可能スレッド）から呼ばれる。
//!
//! # 原子入替
//!
//! 節の写し（`DrawNodes::sync`）・配置（`set_layout`）と当たりの描き先の塗り（`paint_hit`）は
//! **同一 `apply` 呼び出し内**で連続して起き、hit-test も同一 UI スレッドで走るため中間状態は観測不能である。
//! クリックの透過と名前の解決はどちらも描画面の入れ物の同じ 1 画素を読むので、2 つは食い違わない。
//!
//! # 失敗経路のログ規律（silent failure 禁止）
//!
//! 全失敗分岐は返す前に `tracing::error!`/`warn!` を出す。`ComposeError::SurfaceNotFound`（解決不能 id）は
//! **error! ＋ 表示不変 ＋ reply `Err`**、`ComposeError::EmptyComposition`（全透明退化）は
//! **warn! ＋ Hide 縮退 ＋ reply `Ok`**（許容される正常退化・skip 解釈は採らない）、
//! デバイス層失敗は `PresentError::Device`（HRESULT ＋文脈）で `Err`。panic は用いない。
//!
//! # 表示スケール k の適用漏斗
//!
//! DPI 追従表示の係数 k は **`ShowSurface` の適用ごと**に導出する——target へ焼き付けず、`attach` でも
//! 決めない。これにより「照会値＝実適用 k」の不変条件を維持する点が経路上の 1 箇所（表示成立点）に閉じる。
//!
//! 経路は `world.get::<DPI>(target.window)` → [`derive_scale`]（政策＝[`ScalePolicy`]・縮退は log-first）
//! → `cache.touch(surface, binds, pattern)`（**k はキーでない**）→ ミス時のみ `plan_into`・`compose`
//! （**native 原寸**）→ `cache.insert(..)` → `DrawNodes::sync` である。k は
//! `VisualMount::set_layout` が surface entity の `Arrangement.scale` へ書く**変換の係数**としてだけ
//! 現れ、拡大は wintf の `render_surface`（`SetTransform`）が行う。ゆえに k=1 と k≠1 で通る手順は同じで、
//! k だけが変わった再適用は再合成なしのヒットになる。

// 責務単位のサブモジュール。すべて私有 `mod` で、公開項目は下の `pub use` で `presenter::<Name>` に再輸出する。
mod budget;
mod hit;
mod hit_picture;
mod hub;
mod looks;
mod motion_subject;
mod overflow;
mod picture_changed;
mod read;
mod refresh;
mod replace;
mod scale_change;
mod show;
mod snapshot;
mod target;
mod timing;
mod transition_record;
mod visibility;

// `use` 一式はここに置く。テストファイルは `use super::*;` で本モジュールの束縛から外部クレート型を
// 拾い、子モジュールも同じ束縛を `use super::{…};` 経由で引く。子へ分配するとテストが壊れ、非 test
// ビルドでも全 import が消費されるので、未使用インポートの抑止指示は要らない。

use std::collections::HashMap;
use std::marker::PhantomData;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use areka_actor::ReplySender;
// 本番の漏斗は戻り値で結果を返す。応答の口を作るのはテストだけ（`use super::*;` で拾う）。
#[cfg(test)]
use areka_actor::reply_channel;
use areka_emo_atlas::AtlasTable;
use areka_emo_compose::{
    BindSet, ComposeError, ComposedSurface, Composer, EmoWorld, PatternState, ScaleRatio,
};
use wintf::ecs::{DPI, GraphicsCore};

use crate::cache::ComposeCache;
use crate::command::{PresentCommand, PresentError, PresentOutcome, TargetId};
use crate::mount::VisualMount;
use crate::scale::{ScalePolicy, derive_scale};
use crate::tag_scale::TagScale;

/// 最初の面を表示しないまま決まった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeverShown {
    /// 最初の面の前に隠した。
    Hidden,
    /// 最初の面を出せなかった。
    Failed,
    /// 面の指令を一度も受けていない（未登録の target を含む）。
    NotRequested,
}

pub use self::hit::ClientHit;
pub use self::hub::EmoPresenter;
pub use self::motion_subject::MotionSubject;
pub use self::overflow::OverflowMargin;
pub use self::picture_changed::ShownPictureChanged;
pub use self::read::{ShownOsuwariPoint, TextSlotView};
pub use self::replace::DetachedState;
pub use self::scale_change::{AppliedScale, ScaleChange};
use self::target::PresentTarget;
pub use self::target::{NativeExtent, ShownSurface, VisibilityOwnership};
// 遷移観測のサーフェス記録の**語彙**。判定側（`areka-runtime` の
// `transition_judge`）は文字列リテラルを二重定義せずここを参照する。レコード型と純関数は
// 発行点の内部事情ゆえ再輸出しない（語だけを公開面へ出す）。
pub use self::transition_record::{
    KIND_SURFACE, SURFACE_FIELD_H, SURFACE_FIELD_REASON, SURFACE_FIELD_RESIZED,
    SURFACE_FIELD_TARGET_ID, SURFACE_FIELD_W, SURFACE_FIELDS, SURFACE_REASON_INVISIBLE,
    SURFACE_REASON_K_UNCHANGED, SURFACE_STAGE_ALL, SURFACE_STAGE_SKIPPED, SURFACE_STAGE_UPLOAD,
    SURFACE_STAGE_VISUALIZE,
};

#[cfg(test)]
#[path = "presenter_blink_stop_tests.rs"]
mod blink_stop_tests;
#[cfg(test)]
#[path = "presenter_budget_steady_state_tests.rs"]
mod budget_steady_state_tests;
#[cfg(test)]
#[path = "presenter_compose_input_tests.rs"]
mod compose_input_tests;
#[cfg(test)]
#[path = "presenter_compose_mode_tests.rs"]
mod compose_mode_tests;
#[cfg(test)]
#[path = "presenter_display_failure_tests.rs"]
mod display_failure_tests;
#[cfg(test)]
#[path = "presenter_display_tests.rs"]
mod display_tests;
#[cfg(test)]
#[path = "presenter_dpi_scale_tests.rs"]
mod dpi_scale_tests;
#[cfg(test)]
#[path = "presenter_failure_note_tests.rs"]
mod failure_note_tests;
#[cfg(test)]
#[path = "presenter_fractional_scale_tests.rs"]
mod fractional_scale_tests;
#[cfg(test)]
#[path = "presenter_frame_log_tests.rs"]
mod frame_log_tests;
#[cfg(test)]
#[path = "presenter_hide_contract_tests.rs"]
mod hide_contract_tests;
#[cfg(test)]
#[path = "presenter_hit_test_support.rs"]
mod hit_test_support;
#[cfg(test)]
#[path = "presenter_never_shown_tests.rs"]
mod never_shown_tests;
#[cfg(test)]
#[path = "presenter_perf_log_tests.rs"]
mod perf_log_tests;
#[cfg(test)]
#[path = "presenter_picture_changed_tests.rs"]
mod picture_changed_tests;
#[cfg(test)]
#[path = "presenter_read_accessor_tests.rs"]
mod read_accessor_tests;
#[cfg(test)]
#[path = "presenter_refresh_and_log_tests.rs"]
mod refresh_and_log_tests;
#[cfg(test)]
#[path = "presenter_replace_tests.rs"]
mod replace_tests;
#[cfg(test)]
#[path = "presenter_resize_report_tests.rs"]
mod resize_report_tests;
#[cfg(test)]
#[path = "presenter_scale_change_tests.rs"]
mod scale_change_tests;
#[cfg(test)]
#[path = "screen_offscreen_gpu_tests.rs"]
mod screen_offscreen_gpu_tests;
#[cfg(test)]
#[path = "presenter_shown_surface_tests.rs"]
mod shown_surface_tests;
#[cfg(test)]
#[path = "presenter_test_support.rs"]
pub(crate) mod test_support;
#[cfg(test)]
#[path = "presenter_visibility_tests.rs"]
mod visibility_tests;
#[cfg(test)]
#[path = "presenter_zoom_tests.rs"]
mod zoom_tests;

#[cfg(test)]
#[path = "presenter_budget_equivalence_tests.rs"]
mod budget_equivalence_tests;

#[cfg(test)]
#[path = "presenter_cache_capacity_tests.rs"]
mod cache_capacity_tests;

#[cfg(test)]
#[path = "presenter_keycolor_clickthrough_tests.rs"]
mod keycolor_clickthrough_tests;

#[cfg(test)]
#[path = "presenter_film_tests.rs"]
mod film_tests;

#[cfg(test)]
#[path = "presenter_stage_generation_tests.rs"]
mod stage_generation_tests;

#[cfg(test)]
#[path = "presenter_stage_tests.rs"]
mod stage_tests;

#[cfg(test)]
#[path = "presenter_hit_shape_tests.rs"]
mod hit_shape_tests;

#[cfg(test)]
#[path = "presenter_hit_region_tests.rs"]
mod hit_region_tests;

#[cfg(test)]
#[path = "presenter_surface_alpha_hit_tests.rs"]
mod surface_alpha_hit_tests;

#[cfg(test)]
#[path = "presenter_valued_click_tests.rs"]
mod valued_click_tests;

#[cfg(test)]
#[path = "presenter_hit_scale_tests.rs"]
mod hit_scale_tests;

#[cfg(test)]
#[path = "presenter_tag_scale_tests.rs"]
mod tag_scale_tests;

#[cfg(test)]
#[path = "presenter_drawn_extent_tests.rs"]
mod drawn_extent_tests;

#[cfg(test)]
#[path = "presenter_opacity_hit_tests.rs"]
mod opacity_hit_tests;

#[cfg(test)]
#[path = "presenter_hit_picture_tests.rs"]
mod hit_picture_tests;

#[cfg(test)]
mod show_alloc_tests;
