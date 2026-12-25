use super::draw::command::DrawCommand;
use crate::bindings::ID2D1Geometry;
use crate::numerics::Aabb;
use bevy_ecs::prelude::*;

/// 描画面の持ち主のうち、節の木を持つ根の印と、平らにした列の置き場。
///
/// 入れる・外すのは描画の木の係だけ（根に節が 1 つでも在れば入れ、無くなれば外す）。
/// `Changed<DrawTree>` が「木を描き直す」合図。
#[derive(Component, Default, Debug)]
pub struct DrawTree {
    /// 平らにした列（画家の順）。
    pub commands: Vec<DrawCommand>,
    /// (0,0)-(1,1) の矩形の図形。回転した矩形の切り抜きを図形へ上げるとき共有する。
    /// 装置の失いで空に戻り、次の組み直しで工場から作り直す。
    pub(crate) unit_rect: Option<ID2D1Geometry>,
    /// 列が既に自分の描画面の物理ピクセルにある（自動で上げた持ち主の部分の列）ので、恒等の根の変換で再生する。
    pub(crate) device_px: bool,
    /// 列を間引いた窓枠（部分の列は自分の描画面の矩形）。まだ組んでいなければ `None`。
    pub(crate) view: Option<Aabb>,
}

// SAFETY: DrawTree は `ID2D1Geometry`（単位矩形・切り抜きの図形）と `ID2D1CommandList`（描く 1 件の複製）を持つ。
// 作る: UI スレッド（PreRenderSurface の `update_draw_trees` が入れる。`single_threaded_schedules` が 13 本のスケジュールを
// UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ（PreRenderSurface の `update_draw_trees`・`mark_dirty_surfaces`・
// `cleanup_surface_on_commandlist_removed`、RenderSurface の `render_surface`、GraphicsSetup の `invalidate_dependent_components`。
// 係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない。例外の PostLayout の `sync_simple_arrangements`・
// `propagate_global_arrangements`（`sync_simple_transforms`・`propagate_parent_transforms` の `par_iter_mut`）は COM を持たない
// `Arrangement` の系だけを触る）。
// 捨てる: UI スレッド（`update_draw_trees`・`sync_surface_owner_parts` が commands で外すか、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: 欄は作った UI スレッドの外へ出ない。COM はどちらも MULTI_THREADED の工場（`create_d2d_factory`）の系列で、
// D2D が工場の中で呼び出しを直列化するので、別のスレッドから触られても安全。
unsafe impl Send for DrawTree {}
// SAFETY: 共有の参照 `&DrawTree` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、MULTI_THREADED の工場が直列化するので同時の読みも安全。
unsafe impl Sync for DrawTree {}
