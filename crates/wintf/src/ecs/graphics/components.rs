use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;

use crate::bindings::ICompositionTarget;
use crate::com::shared::{
    CompositionDrawingSurface, CompositionSurfaceBrush, DesktopWindowTarget, Visual,
};
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;

use super::color::SurfaceTone;
use super::composite::SurfaceComposite;
use super::damage::FullReason;

/// GPU 資源を使う窓の印（在ることだけに意味がある）
///
/// 変化の印は見ない。作り直しの合図は `Res<GraphicsCore>` の変化の印。
#[derive(Component, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HasGraphicsResources;

/// ウィンドウごとのグラフィックスリソース
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub struct WindowGraphics {
    inner: Option<DesktopWindowTarget>,
    composition_target: Option<ICompositionTarget>,
    generation: u32,
}

// SAFETY: WindowGraphics は `DesktopWindowTarget` と、同じ物の基のインターフェース `ICompositionTarget` を持つ。
// 2 つの欄は同時に作られ同時に放される。以下はどちらの欄にも当てはまる。
// 作る: UI スレッド（GraphicsSetup の `init_window_graphics`。`single_threaded_schedules` が 13 本のスケジュールを
// UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ（GraphicsSetup の `init_window_graphics`・
// `invalidate_dependent_components`、PreRenderSurface の `window_visual_integration_system`。
// 係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない。例外の PostLayout の `sync_simple_arrangements`・
// `propagate_global_arrangements`（`sync_simple_transforms`・`propagate_parent_transforms` の `par_iter_mut`）は COM を持たない
// `Arrangement` の系だけを触る）。
// 捨てる: UI スレッド（`invalidate_dependent_components` が `invalidate` で放すか、`init_window_graphics` が作り直すか、
// 窓の実体の despawn か UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: WUC のオブジェクトは UI スレッドに結び付き中で同期しないが、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for WindowGraphics {}
// SAFETY: 共有の参照 `&WindowGraphics` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for WindowGraphics {}

impl WindowGraphics {
    /// `composition_target` は `target` の基のインターフェース（`SetRoot` はそちらにだけ在る）。
    /// `generation` は作り直しの回数。初回は 0、作り直しでは前の番号 + 1 を渡す。
    pub(crate) fn new(
        target: DesktopWindowTarget,
        composition_target: ICompositionTarget,
        generation: u32,
    ) -> Self {
        Self {
            inner: Some(target),
            composition_target: Some(composition_target),
            generation,
        }
    }

    pub fn invalidate(&mut self) {
        self.inner = None;
        self.composition_target = None;
    }

    pub fn is_valid(&self) -> bool {
        self.inner.is_some()
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }

    pub fn get_target(&self) -> Option<&DesktopWindowTarget> {
        self.inner.as_ref()
    }

    pub(crate) fn composition_target(&self) -> Option<&ICompositionTarget> {
        self.composition_target.as_ref()
    }
}

/// ウィンドウのルートビジュアルノード
#[derive(Component)]
#[component(on_remove = on_visual_graphics_remove)]
pub struct VisualGraphics {
    inner: Option<Visual>,
    /// 親Visual参照（子削除用にキャッシュ）
    /// 階層同期時に子挿入と同時に設定される
    parent_visual: Option<Visual>,
    /// 最後に当てた切り抜きの鍵（物理の幅・高さ・拡大率・形）。同じなら作り直さない。
    /// 見た目を作り直すと空に戻り、新しい見た目へ当て直す
    clip_key: Option<ClipKey>,
}

/// 切り抜きの鍵: (物理の幅, 物理の高さ, 拡大率, 形, 置き場の切り抜き, 自動で上げた持ち主か)。
/// 解除は形 `None` かつ置き場の切り抜き `None`。自動で上げた持ち主は常に解除。
pub(crate) type ClipKey = (
    f32,
    f32,
    f32,
    Option<crate::ecs::graphics::clip::ClipShape>,
    Option<PlacedClip>,
    bool,
);

/// 置き場の切り抜き（DIP）: 逆行列が無ければ局所の矩形、有れば親の持ち主の矩形と、
/// それを局所へ移す逆行列（親の DIP → 局所の DIP）。自分の切り抜きの代わりに当てる。
pub(crate) type PlacedClip = (crate::numerics::Aabb, Option<windows_numerics::Matrix3x2>);

// on_remove フック: 親Visualから自分を削除
fn on_visual_graphics_remove(world: DeferredWorld, hook: HookContext) {
    // DComp の `parent.remove_visual(visual)` は WUC では `parent.Children()?.Remove(visual)` に対応。
    // 基底 Visual は Children を持たないため ContainerVisual へ cast してから Children を得る。
    if let Some(vg) = world.get::<VisualGraphics>(hook.entity)
        && let (Some(parent), Some(visual)) = (&vg.parent_visual, &vg.inner)
    {
        use windows_core::Interface;
        // フックには Err を返す先が無いので記録だけ。親が先に消えた場合があるので debug!
        if let Err(e) = parent
            .get()
            .cast::<crate::bindings::ContainerVisual>()
            .and_then(|cv| cv.Children())
            .and_then(|c| c.Remove(visual.get()))
        {
            tracing::debug!(entity = ?hook.entity, error = ?e, "[on_visual_graphics_remove] Remove from parent failed");
        }
    }
}

// SAFETY: VisualGraphics は WUC の `Visual`（自分と親）を持つ。
// 作る: UI スレッド（hook の `on_visual_add` と PreRenderSurface の `sync_surface_owner_parts` が `insert_graphics_parts` で
// 空で入れ、PreRenderSurface の `visual_resource_management_system` が `Visual` を作って据える。`single_threaded_schedules` が
// 13 本のスケジュールを UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ（PreRenderSurface の
// `window_visual_integration_system`・`deferred_surface_creation_system`・`cleanup_surface_on_commandlist_removed`・
// `update_draw_trees`、Composition の `visual_hierarchy_sync_system`・`visual_property_sync_system`・`clip_sync_system`、
// GraphicsSetup の `invalidate_dependent_components`。
// 係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない。例外の PostLayout の `sync_simple_arrangements`・
// `propagate_global_arrangements`（`sync_simple_transforms`・`propagate_parent_transforms` の `par_iter_mut`）は COM を持たない
// `Arrangement` の系だけを触る）。
// 捨てる: UI スレッド（`sync_surface_owner_parts` が commands で外し hook の `on_visual_graphics_remove` が親から外すか、
// `invalidate_dependent_components` が `invalidate` で放すか、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: WUC のオブジェクトは UI スレッドに結び付き中で同期しないが、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for VisualGraphics {}
// SAFETY: 共有の参照 `&VisualGraphics` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for VisualGraphics {}

impl std::fmt::Debug for VisualGraphics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VisualGraphics")
            .field("inner", &self.inner.is_some())
            .field("parent_visual", &self.parent_visual.is_some())
            .finish()
    }
}

impl Default for VisualGraphics {
    /// 空のVisualGraphicsを作成（GPUリソースなし）
    /// Changed<VisualGraphics> + !is_valid() でシステムが検知してGPUリソースを作成
    fn default() -> Self {
        Self {
            inner: None,
            parent_visual: None,
            clip_key: None,
        }
    }
}

impl VisualGraphics {
    pub fn new(visual: Visual) -> Self {
        Self {
            inner: Some(visual),
            parent_visual: None,
            clip_key: None,
        }
    }

    /// 親Visualを指定してVisualGraphicsを作成
    pub fn new_with_parent(visual: Visual, parent_visual: Option<Visual>) -> Self {
        Self {
            inner: Some(visual),
            parent_visual,
            clip_key: None,
        }
    }

    pub fn invalidate(&mut self) {
        self.inner = None;
        self.parent_visual = None;
        self.clip_key = None;
    }

    pub fn is_valid(&self) -> bool {
        self.inner.is_some()
    }

    /// WUC Visual への参照を取得する
    pub fn visual(&self) -> Option<&Visual> {
        self.inner.as_ref()
    }

    /// 親Visualへの参照を取得する
    pub fn parent_visual(&self) -> Option<&Visual> {
        self.parent_visual.as_ref()
    }

    /// 親Visualを設定/更新する
    pub fn set_parent_visual(&mut self, parent: Option<Visual>) {
        self.parent_visual = parent;
    }

    pub(crate) fn clip_key(&self) -> Option<&ClipKey> {
        self.clip_key.as_ref()
    }

    pub(crate) fn set_clip_key(&mut self, key: ClipKey) {
        self.clip_key = Some(key);
    }
}

/// ウィンドウの描画サーフェス
///
/// `Added<SurfaceGraphics>` は mark_dirty_surfaces システムが検出する。
#[derive(Component, Debug, Default)]
#[component(on_discard = on_surface_graphics_discard)]
pub struct SurfaceGraphics {
    inner: Option<CompositionDrawingSurface>,
    /// surface を束ねる SurfaceBrush。
    /// DComp は visual.SetContent(surface) 一段だったが、WUC は brush が一段挟まる。
    /// brush を保持し損ねると surface が解放され黒画像化するため、寿命をここで固定する。
    brush: Option<CompositionSurfaceBrush>,
    pub size: (u32, u32),
    /// 描画面ごとの入れ物。描画面の入れ替えで控えへ移し、放しで一緒に放す。
    composite: Option<SurfaceComposite>,
    /// 描画面を入れ替えたときに外した入れ物。次に作る回に大きさを直して使う（絵を作る回を減らす）。
    spare: Option<SurfaceComposite>,
    /// 入れ物を持ったことがあるか（全部の理由の「初めて」と「作り直し」の見分け）。
    /// 入れ物を捨てても `set_surface`・`clear` でも戻さない。
    composed_before: bool,
    /// 入れ物の α が読めないと `error!` を残したか（読めない間に 1 回だけ）。`&World` の当たり判定から書く。
    pub(crate) alpha_unreadable_reported: AtomicBool,
    /// 作った入れ物へ写す尺度と白の倍率。
    tone: SurfaceTone,
}

// SAFETY: SurfaceGraphics は `CompositionDrawingSurface`・`CompositionSurfaceBrush` と入れ物 `SurfaceComposite` を持つ。
// 作る: UI スレッド（hook の `on_visual_add` と PreRenderSurface の `sync_surface_owner_parts` が `insert_graphics_parts` で
// 空で入れ、PreRenderSurface の `deferred_surface_creation_system` が描画面と brush を据え、RenderSurface の `render_surface` が
// 入れ物を作る。`single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定する）。使う: 同じ UI スレッドだけ
// （PreRenderSurface の `mark_dirty_surfaces`・`cleanup_surface_on_commandlist_removed`・`resolve_surface_tone`・
// `retry_lost_present`・`update_draw_trees`、RenderSurface の `render_surface`、GraphicsSetup の `invalidate_dependent_components`、
// UI スレッドで `&World` から読む読み戻しと当たり判定 `surface_alpha_at`・`surface_alpha_hits`・`enqueue_surface_read`。
// 係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない。例外の PostLayout の `sync_simple_arrangements`・
// `propagate_global_arrangements`（`sync_simple_transforms`・`propagate_parent_transforms` の `par_iter_mut`）は COM を持たない
// `Arrangement` の系だけを触る）。
// 捨てる: UI スレッド（`sync_surface_owner_parts` が commands で外すか、`invalidate_dependent_components` が `clear` で欄を放すか、
// UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: WUC のオブジェクトは UI スレッドに結び付き中で同期しないが、欄は作った UI スレッドの外へ出ず、別のスレッドから
// 同時に触られない。入れ物は自分の impl の理由で安全で、`&self` から書く印は `AtomicBool`。
unsafe impl Send for SurfaceGraphics {}
// SAFETY: 共有の参照 `&SurfaceGraphics` を持つのは UI スレッドの係と読み手だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for SurfaceGraphics {}

impl SurfaceGraphics {
    pub fn new(
        surface: CompositionDrawingSurface,
        brush: CompositionSurfaceBrush,
        size: (u32, u32),
    ) -> Self {
        Self {
            inner: Some(surface),
            brush: Some(brush),
            size,
            composite: None,
            spare: None,
            composed_before: false,
            alpha_unreadable_reported: AtomicBool::new(false),
            tone: SurfaceTone::default(),
        }
    }

    /// 入れ物を作る回に呼ぶ: 初めてなら `First`、前に持ったことがあれば `Recreated`。
    /// 作りたての入れ物があれば描画面の尺度と白の倍率を写す（その回の写しから効く）。
    pub(crate) fn note_composite_created(&mut self) -> FullReason {
        if let Some(c) = self.composite.as_mut()
            && let Err(err) = c.set_tone(self.tone)
        {
            tracing::error!(
                size = ?self.size,
                mode = ?self.tone.mode,
                error = ?err,
                hresult = format_args!("0x{:08X}", err.code().0),
                "composite container could not be recreated in the compose mode: dropped"
            );
            self.composite = None;
        }
        let before = std::mem::replace(&mut self.composed_before, true);
        if before {
            FullReason::Recreated
        } else {
            FullReason::First
        }
    }

    /// 今の合成の色空間と白の倍率。
    pub fn tone(&self) -> SurfaceTone {
        self.tone
    }

    /// 次に作る入れ物の尺度と白の倍率（今の入れ物は呼び手が替えるか捨てる）。
    pub(crate) fn set_tone(&mut self, tone: SurfaceTone) {
        self.tone = tone;
    }

    /// 入れ物への参照を取得（まだ合成していない・放した後は `None`）
    pub(crate) fn composite(&self) -> Option<&SurfaceComposite> {
        self.composite.as_ref()
    }

    /// 今の入れ物か、無ければ控えの入れ物を抜き出す（係が大きさを直して使い回す）。
    pub(crate) fn take_composite(&mut self) -> Option<SurfaceComposite> {
        self.composite.take().or_else(|| self.spare.take())
    }

    /// 入れ物の置き場（係だけが `bypass_change_detection` の下で使う）
    pub(crate) fn composite_slot(&mut self) -> &mut Option<SurfaceComposite> {
        &mut self.composite
    }

    pub fn is_valid(&self) -> bool {
        self.inner.is_some()
    }

    /// CompositionDrawingSurface への参照を取得
    pub fn surface(&self) -> Option<&CompositionDrawingSurface> {
        self.inner.as_ref()
    }

    /// SurfaceBrush への参照を取得
    pub fn brush(&self) -> Option<&CompositionSurfaceBrush> {
        self.brush.as_ref()
    }

    /// Surface と brush を設定（既存のコンポーネントを直接更新・入れ物は控えへ移す）
    ///
    /// commands.insert()の代わりにこのメソッドを使用することで、
    /// 同一フレーム内で変更が即座に反映される。
    /// 呼ぶたびに無条件で入れ替える（同じ大きさなら呼ばないのは呼ぶ側の判断）。
    pub fn set_surface(
        &mut self,
        surface: CompositionDrawingSurface,
        brush: CompositionSurfaceBrush,
        size: (u32, u32),
    ) {
        self.inner = Some(surface);
        self.brush = Some(brush);
        self.size = size;
        if let Some(c) = self.composite.take() {
            self.spare = Some(c);
        }
    }

    /// Surface と brush と入れ物をクリア（装置の失いでの無効化もこの口を使う）
    ///
    /// commands.remove()の代わりにこのメソッドを使用することで、
    /// コンポーネント自体は残したまま内容だけをクリアする。
    pub fn clear(&mut self) {
        self.inner = None;
        self.brush = None;
        self.size = (0, 0);
        self.composite = None;
        self.spare = None;
    }

    /// 描画面を放し、入れ物と控えを共有の控えへ移す（`pool` が無ければ捨てる）
    pub(crate) fn release_into(&mut self, pool: Option<&mut SurfaceCompositePool>) {
        let parts = self.take_parts();
        if let Some(pool) = pool {
            pool.put_all(parts);
        }
        self.clear();
    }

    fn take_parts(&mut self) -> [Option<SurfaceComposite>; 2] {
        [self.composite.take(), self.spare.take()]
    }
}

// on_discard フック: 外す・消す・上書きのどの道でも、入れ物と控えを共有の控えへ移す（装置に触らない）
fn on_surface_graphics_discard(mut world: DeferredWorld, hook: HookContext) {
    let Some(mut sg) = world.get_mut::<SurfaceGraphics>(hook.entity) else {
        return;
    };
    let parts = sg.take_parts();
    if let Some(mut pool) = world.get_resource_mut::<SurfaceCompositePool>() {
        pool.put_all(parts);
    }
}

/// 外れた・消えた描画面の入れ物の共有の控え。
///
/// 上限の数まで持ち、超えたら古い物から捨てる。装置の合いは取る側が決め、装置の失いと作り直しで空にする。
#[derive(Resource, Debug, Default)]
pub struct SurfaceCompositePool {
    items: VecDeque<SurfaceComposite>,
}

impl SurfaceCompositePool {
    /// 入れ物は絵を持ったままなので、この数が控えの持つ量の上限になる。
    pub(crate) const CAP: usize = 8;

    pub(crate) fn put(&mut self, composite: SurfaceComposite) {
        if self.items.len() == Self::CAP {
            self.items.pop_front();
        }
        self.items.push_back(composite);
    }

    fn put_all(&mut self, parts: [Option<SurfaceComposite>; 2]) {
        for c in parts.into_iter().flatten() {
            self.put(c);
        }
    }

    /// `dc` で作った入れ物を 1 つ取る（`size` が収まる物を先に）。ほかの DC の物はここで捨てる。
    pub(crate) fn take(
        &mut self,
        dc: &crate::bindings::ID2D1DeviceContext,
        size: (u32, u32),
    ) -> Option<SurfaceComposite> {
        self.items.retain(|c| c.made_by(dc));
        let i = self
            .items
            .iter()
            .rposition(|c| c.fits(size))
            .or(self.items.len().checked_sub(1))?;
        self.items.remove(i)
    }

    pub(crate) fn clear(&mut self) {
        self.items.clear();
    }

    #[cfg(test)]
    pub(crate) fn items(&self) -> &VecDeque<SurfaceComposite> {
        &self.items
    }
}

/// SurfaceGraphicsがダーティ（再描画が必要）であることを示すコンポーネント
///
/// `Changed<SurfaceGraphicsDirty>` パターンにより、アーキタイプ変更を排除し、
/// 同一スケジュール内での即時伝搬を実現する。
///
/// # メモリ戦略
/// - **Table戦略**: すべてのVisualに付与され、値更新でChanged検出する設計
/// - Visual.on_addで自動挿入、削除されない永続コンポーネント
/// - アーキタイプ変更を排除するための設計意図により、Table戦略が最適
#[derive(Component, Default, Debug, Clone, PartialEq)]
pub struct SurfaceGraphicsDirty {
    /// 最後に描画をリクエストしたフレーム番号
    pub requested_frame: u64,
    /// 最後に描き直しを求めたときの拡大率 (scale_x, scale_y)。位置だけの変化で描き直さないための控え
    pub drawn_scale: (f32, f32),
}

// ========== Surface Creation Statistics ==========

/// デバッグビルド時のSurface生成統計リソース
///
/// Surface生成の最適化状況を把握するための統計情報を収集する。
/// 開発者がパフォーマンスチューニングやデバッグを行う際に使用。
///
/// # Usage
/// ```ignore
/// let stats = world.resource::<SurfaceCreationStats>();
/// eprintln!("Created: {}, Skipped: {}", stats.created_count, stats.skipped_count);
/// ```
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct SurfaceCreationStats {
    /// 作成されたSurfaceの累計数
    pub created_count: u64,
    /// スキップされたSurface作成の累計数（GlobalArrangement の大きさが 0 以下）
    pub skipped_count: u64,
    /// 削除されたSurfaceの累計数
    pub deleted_count: u64,
    /// リサイズされたSurfaceの累計数
    pub resize_count: u64,
}

impl SurfaceCreationStats {
    /// Surface作成を記録
    pub fn record_created(&mut self) {
        self.created_count += 1;
    }

    /// スキップを記録
    pub fn record_skipped(&mut self) {
        self.skipped_count += 1;
    }

    /// 削除を記録
    pub fn record_deleted(&mut self) {
        self.deleted_count += 1;
    }

    /// リサイズを記録
    pub fn record_resized(&mut self) {
        self.resize_count += 1;
    }
}

#[cfg(test)]
#[path = "surface_composite_pool_tests.rs"]
mod surface_composite_pool_tests;
