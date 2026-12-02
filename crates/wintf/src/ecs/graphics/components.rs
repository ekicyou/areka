use std::sync::atomic::AtomicBool;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionSurfaceBrush, Visual};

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
    generation: u32,
}

// SAFETY 条件: 保持する WinRT ポインタの跨スレッド移動（Send）・参照共有（Sync）は
// 「同一オブジェクトへの呼び出しが同時に実行されない」ことを前提とする。
// target（WUC DesktopWindowTarget）は UI スレッドアフィニティを持ち、内部同期は無い。
// 安全性は ECS スケジュール構成（&mut 排他または同一コンポーネントへ並行アクセスしないシステム配置）が担う。
unsafe impl Send for WindowGraphics {}
unsafe impl Sync for WindowGraphics {}

impl WindowGraphics {
    /// `generation` は作り直しの回数。初回は 0、作り直しでは前の番号 + 1 を渡す。
    pub fn new(target: DesktopWindowTarget, generation: u32) -> Self {
        Self {
            inner: Some(target),
            generation,
        }
    }

    pub fn invalidate(&mut self) {
        self.inner = None;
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
        use windows::core::Interface;
        // フックには Err を返す先が無いので記録だけ。親が先に消えた場合があるので debug!
        if let Err(e) = parent
            .cast::<windows::UI::Composition::ContainerVisual>()
            .and_then(|cv| cv.Children())
            .and_then(|c| c.Remove(visual))
        {
            tracing::debug!(entity = ?hook.entity, error = ?e, "[on_visual_graphics_remove] Remove from parent failed");
        }
    }
}

// SAFETY 条件: WindowGraphics と同様。WUC Visual への呼び出しが
// 同時に実行されないことを ECS スケジュール構成が担保する前提（UI スレッドアフィニティ）。
unsafe impl Send for VisualGraphics {}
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
pub struct SurfaceGraphics {
    inner: Option<CompositionDrawingSurface>,
    /// surface を束ねる SurfaceBrush。
    /// DComp は visual.SetContent(surface) 一段だったが、WUC は brush が一段挟まる。
    /// brush を保持し損ねると surface が解放され黒画像化するため、寿命をここで固定する。
    brush: Option<CompositionSurfaceBrush>,
    pub size: (u32, u32),
    /// 描画面ごとの入れ物。描画面の入れ替えと放しで一緒に放す。
    composite: Option<SurfaceComposite>,
    /// 入れ物を持ったことがあるか（全部の理由の「初めて」と「作り直し」の見分け）。
    /// 入れ物を捨てても `set_surface`・`clear` でも戻さない。
    composed_before: bool,
    /// 入れ物の α が読めないと `error!` を残したか（読めない間に 1 回だけ）。`&World` の当たり判定から書く。
    pub(crate) alpha_unreadable_reported: AtomicBool,
    /// 作った入れ物へ写す尺度と白の倍率。
    tone: SurfaceTone,
}

// SAFETY 条件: WindowGraphics と同様。CompositionDrawingSurface / CompositionSurfaceBrush への
// 呼び出しが同時に実行されないことを ECS スケジュール構成が担保する前提（UI スレッドアフィニティ）。
// 入れ物は D2D1_FACTORY_TYPE_MULTI_THREADED の工場の系列の D2D の資源で、同じ系列への呼び出しは
// D2D が内部で直列化する。入れ物の 1 画素の写し先と控えは `Mutex` の中にある（`SurfaceComposite`）。
unsafe impl Send for SurfaceGraphics {}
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

    /// Surface と brush を設定（既存のコンポーネントを直接更新・入れ物は放す）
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
        self.composite = None;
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
