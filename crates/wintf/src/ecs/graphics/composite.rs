//! 描画面ごとの入れ物。描画面 1 枚の合成の結果を持ち、合成と写しの
//! 手順を持つ（WUC と ECS を知らない）。本番の係（`render_surface`）と WARP のテストが同じ手順を呼ぶ。

use super::color::{
    ComposeMode, SurfaceTone, intermediate_format, pixel_bytes, prepare_dc, rows_to_bgra8,
};
use super::color_effects::PresentChain;
use super::damage::{ComposePlan, FullReason, PartialPlan, PlanInput, RegionShift, plan};
use super::visual::{DamageEntry, DrawCommand, GroupWork, PxRect, emit, emit_within, entries};
use crate::bindings::*;
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::error;
use windows_core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

/// 1 画素の読み戻しの写し先と控え（同じ錠の中に置く）。
struct PixelReadState {
    /// 1×1 の `CPU_READ | CANNOT_DRAW` の写し先。
    staging: ID2D1Bitmap1,
    /// 最後に GPU から読んで 8 ビットへ直した `(x, y, generation, 値)`。
    last: Option<(u32, u32, u64, [u8; 4])>,
}

/// 描画面 1 枚の入れ物（描画面の物理ピクセルの大きさ・合成の色空間の形式・α 掛け済み・96 DPI）。
pub(crate) struct SurfaceComposite {
    /// 入れ物を作った DC（合成の色空間が変わったときと、使い回しで絵を伸ばすときに作り直す）。
    dc: ID2D1DeviceContext,
    /// 縦横それぞれ `size` 以上（使い回しで縮めない）。`size` の外は読まない。
    bitmap: ID2D1Bitmap1,
    size: (u32, u32),
    /// 合成し終えた回数（0＝まだ）。
    generation: u64,
    /// 1×1 の写し先と控えを 1 つの錠に入れる（写し・Map・Unmap・控えの更新を錠を持ったまま行う）。
    pixel: Mutex<PixelReadState>,
    /// GPU から読んだ回数。
    gpu_reads: AtomicU64,
    /// 前の合成の項の列（無い＝比べられない）。入れ物と同じ寿命（捨てれば控えも消える）。
    prev_entries: Option<Vec<DamageEntry>>,
    /// 前の合成の根の命令の列（参照を持つので番地の使い回しで取り違えない）。
    prev_root: Option<ID2D1CommandList>,
    /// 前の合成の描画面の変換（拡大と裏返しのずらし）。
    prev_scale: Option<Matrix3x2>,
    /// 前の合成の入れ物を描画面へ写し終えた。
    presented: bool,
    /// まとめの作業用の絵と DC（入れ物と同じ寿命・装置の失いで入れ物ごと捨てる）。
    group_work: GroupWork,
    /// 写しの作業用の絵（縦横は今までの写しの最大・入れ物と同じ形式）。
    shift_work: Option<ID2D1Bitmap1>,
    tone: SurfaceTone,
    /// 写しの効果の列（初めの写しで `dc` の装置に作り、合成の色空間が変わるか、写しを失うか、描画面への写しの `EndDraw` が失敗するまで使い回す）。
    present_chain: RefCell<Option<PresentChain>>,
    /// 写しの効果を作れず、描画面の更新の範囲を透明のまま終えた。
    present_lost: Cell<bool>,
}

// SAFETY: SurfaceComposite は D2D の DC・絵（入れ物・写し先・まとめと写しの作業用）・命令の列・写しの効果の列と、`Sync` でない `Cell`・`RefCell` を持つ。
// 作る: UI スレッド（RenderSurface の `render_surface` が `SurfaceGraphics` の中に作る。`single_threaded_schedules` が
// 13 本のスケジュールを UI スレッドに固定する）。例外として `render_tree_offscreen` は呼んだスレッドで関数の中だけに作る。
// 使う: 作ったスレッドだけ（UI スレッドでは RenderSurface の `render_surface`、PreRenderSurface の `resolve_surface_tone`・
// `retry_lost_present`、`&World` から読む読み戻し `surface_alpha_at`・`enqueue_surface_read`・`SurfaceReadback`。
// どれも `par_iter`／`ComputeTaskPool` へ仕事を出さない）。控える: UI スレッド（共有の控え `SurfaceCompositePool` へ移す道は 2 つ:
// `SurfaceGraphics` の `on_discard` フックが World を書き換えた UI スレッドで移す道と、PreRenderSurface の
// `cleanup_surface_on_commandlist_removed` が描画面を空ける回に移す道。取り出すのは `render_surface`）。
// 捨てる: 作ったスレッド（UI スレッドでは `SurfaceGraphics` の入れ替え・`clear`、共有の控えの上限・DC の外れ・
// `invalidate_dependent_components` と `init_graphics_core` の空け、UI スレッドが持つ World と一緒に落ちる。
// `render_tree_offscreen` では関数の終わり）。
// 健全な理由: D2D の資源は MULTI_THREADED の工場の系列（`GraphicsCore` の装置）で、D2D が工場の中で呼び出しを直列化する。
// 写し先と控えは `Mutex` の中に置き、世代と読んだ回数とまとめの控えは `&mut self` か原子の値でだけ変わる。写しを失った印（`Cell`）は
// UI スレッドの `render_surface` の写し（`copy_to`・`copy_rect_to`）と読み（`presented`）と `retry_lost_present` の読みでだけ触り、
// 写しの効果の列（`RefCell`）は同じ写しの中でだけ借りる（借りたまま外へ出さない）。
unsafe impl Send for SurfaceComposite {}
// SAFETY: 共有の参照 `&SurfaceComposite` を持つのは作ったスレッドの係と読み手だけ（上と同じ）で、D2D の資源は工場が直列化し、`Cell` と `RefCell` は同じスレッドでしか触らない。
unsafe impl Sync for SurfaceComposite {}

impl std::fmt::Debug for SurfaceComposite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SurfaceComposite")
            .field("size", &self.size)
            .field("generation", &self.generation)
            .finish()
    }
}

fn pixel_size(bitmap: &ID2D1Bitmap1) -> (u32, u32) {
    // SAFETY: 生きている絵の大きさを読むだけ。
    let s = unsafe { bitmap.GetPixelSize() };
    (s.width, s.height)
}

fn covers(cap: (u32, u32), size: (u32, u32)) -> bool {
    size.0 <= cap.0 && size.1 <= cap.1
}

fn grown(cap: (u32, u32), size: (u32, u32)) -> (u32, u32) {
    (size.0.max(cap.0), size.1.max(cap.1))
}

/// 試験だけの数え口: このスレッドで作った D2D の絵・効果・色の文脈の数（Rust の確保に映らない作りを数える）。
#[cfg(test)]
pub(crate) mod made {
    use std::cell::Cell;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct Made {
        pub(crate) bitmaps: u32,
        pub(crate) effects: u32,
        pub(crate) color_contexts: u32,
    }

    thread_local! {
        static MADE: Cell<Made> = Cell::default();
    }

    pub(crate) fn add(f: impl FnOnce(&mut Made)) {
        MADE.with(|m| {
            let mut v = m.get();
            f(&mut v);
            m.set(v);
        });
    }

    /// `f` の間にこのスレッドで作った数。
    pub(crate) fn during<R>(f: impl FnOnce() -> R) -> (Made, R) {
        let before = MADE.with(Cell::get);
        let r = f();
        let after = MADE.with(Cell::get);
        let made = Made {
            bitmaps: after.bitmaps - before.bitmaps,
            effects: after.effects - before.effects,
            color_contexts: after.color_contexts - before.color_contexts,
        };
        (made, r)
    }
}

pub(crate) fn create_bitmap(
    dc: &ID2D1DeviceContext,
    (width, height): (u32, u32),
    format: DXGI_FORMAT,
    options: D2D1_BITMAP_OPTIONS,
) -> windows_core::Result<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        colorContext: ManuallyDrop::new(None),
    };
    #[cfg(test)]
    made::add(|m| m.bitmaps += 1);
    // SAFETY: Windows API 境界。初期の画素は渡さない。
    unsafe { dc.CreateBitmap(D2D_SIZE_U { width, height }, None, 0, &props) }
}

/// 置き場の入れ物への描き 1 回（`draw`）を走らせる（置き場が空なら何もしない）。失敗したら入れ物を
/// 控えごと捨てる（途中まで描いた絵を読ませない＝読みは `Unreadable`。次の回に作り直す）。
pub(crate) fn compose_or_drop(
    slot: &mut Option<SurfaceComposite>,
    draw: impl FnOnce(&mut SurfaceComposite) -> windows_core::Result<()>,
) -> windows_core::Result<()> {
    let Some(composite) = slot.as_mut() else {
        return Ok(());
    };
    let result = draw(composite);
    if result.is_err() {
        *slot = None;
    }
    result
}

/// 描画面 1 枚の、この回の計画を立てて入れ物へ合成する。`fresh` は入れ物を今
/// 作った回の理由。全部・範囲だけは失敗なら入れ物と控えを捨てて `Err`、写すだけ・何もしないは合成しない。
/// 成功で控えを今の項の列（項にできなければ空）に置き換える。返すのは計画と今の項の列。置き場が空なら
/// 何もしない（`Skip`）。本番の係と WARP のテストが同じこの関数を呼ぶ。
pub(crate) fn compose_planned(
    slot: &mut Option<SurfaceComposite>,
    dc: &ID2D1DeviceContext,
    fresh: Option<FullReason>,
    scale: Matrix3x2,
    root_list: Option<&ID2D1CommandList>,
    tree: &[DrawCommand],
    size: (u32, u32),
) -> windows_core::Result<(ComposePlan, Option<Vec<DamageEntry>>)> {
    let now = entries(tree, scale, size);
    let Some(composite) = slot.as_ref() else {
        return Ok((ComposePlan::Skip, now));
    };
    let planned = plan(&PlanInput {
        fresh,
        same_root: composite.same_root(root_list),
        same_scale: composite.same_scale(scale),
        root_present: root_list.is_some(),
        prev: composite.prev_entries(),
        now: now.as_deref(),
        presented: composite.presented(),
        surface: size,
    });
    let composed = match &planned {
        ComposePlan::Full(_) => {
            compose_or_drop(slot, |c| c.compose(dc, scale, root_list, tree))?;
            true
        }
        ComposePlan::Partial(p) => {
            // `plan` は `now` が在るときだけ範囲だけを返す。
            let list = now.as_deref().unwrap_or_default();
            compose_or_drop(slot, |c| {
                c.compose_partial(dc, scale, root_list, tree, list, p)
            })?;
            true
        }
        ComposePlan::PresentOnly | ComposePlan::Skip => false,
    };
    if let Some(c) = slot.as_mut() {
        // 控えと呼び手（記録）の両方が列を使う。
        c.remember(now.clone(), root_list, scale, composed);
    }
    Ok((planned, now))
}

impl SurfaceComposite {
    /// `dc` で既定の合成の色空間の入れ物と 1×1 の写し先を作る。
    pub(crate) fn new(dc: &ID2D1DeviceContext, size: (u32, u32)) -> windows_core::Result<Self> {
        let tone = SurfaceTone::default();
        let (bitmap, staging) = Self::storage(dc, size, tone.mode)?;
        Ok(Self {
            dc: dc.clone(),
            bitmap,
            size,
            generation: 0,
            pixel: Mutex::new(PixelReadState {
                staging,
                last: None,
            }),
            gpu_reads: AtomicU64::new(0),
            prev_entries: None,
            prev_root: None,
            prev_scale: None,
            presented: false,
            group_work: GroupWork::new(tone.mode),
            shift_work: None,
            tone,
            present_chain: RefCell::new(None),
            present_lost: Cell::new(false),
        })
    }

    /// 入れ物と 1×1 の写し先を合成の色空間 `mode` の形式で作る。
    fn storage(
        dc: &ID2D1DeviceContext,
        size: (u32, u32),
        mode: ComposeMode,
    ) -> windows_core::Result<(ID2D1Bitmap1, ID2D1Bitmap1)> {
        let format = intermediate_format(mode);
        let bitmap = create_bitmap(dc, size, format, D2D1_BITMAP_OPTIONS_TARGET)?;
        let staging = create_bitmap(
            dc,
            (1, 1),
            format,
            D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        )?;
        Ok((bitmap, staging))
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.size
    }

    fn capacity(&self) -> (u32, u32) {
        pixel_size(&self.bitmap)
    }

    /// 絵を作り直さずに大きさ `size` にできるか。
    pub(crate) fn fits(&self, size: (u32, u32)) -> bool {
        covers(self.capacity(), size)
    }

    /// `dc` で作った入れ物か（装置を作り直した後の入れ物は使い回さない）。
    pub(crate) fn made_by(&self, dc: &ID2D1DeviceContext) -> bool {
        self.dc == *dc
    }

    /// 大きさ `size` の、まだ合成していない入れ物にする。絵に収まらないときだけ縦横それぞれ大きい方へ
    /// 伸ばした絵を作り直し、1×1 の写し先とまとめの控えはそのまま使う。作れなければ `Err` で、呼び手が入れ物を捨てる。
    pub(crate) fn reuse(&mut self, size: (u32, u32)) -> windows_core::Result<()> {
        let cap = self.capacity();
        if !covers(cap, size) {
            let format = intermediate_format(self.tone.mode);
            self.bitmap = create_bitmap(
                &self.dc,
                grown(cap, size),
                format,
                D2D1_BITMAP_OPTIONS_TARGET,
            )?;
        }
        self.size = size;
        self.generation = 0;
        self.pixel.get_mut().unwrap_or_else(|e| e.into_inner()).last = None;
        *self.gpu_reads.get_mut() = 0;
        self.prev_entries = None;
        self.prev_root = None;
        self.prev_scale = None;
        self.presented = false;
        self.present_lost.set(false);
        Ok(())
    }

    /// 入れ物の絵のうち描画面に当たる範囲。
    fn visible(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: self.size.0 as f32,
            bottom: self.size.1 as f32,
        }
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// 前の合成の項の列（新しい入れ物は無い）。
    pub(crate) fn prev_entries(&self) -> Option<&[DamageEntry]> {
        self.prev_entries.as_deref()
    }

    /// 根の命令の列が前の合成と同じ参照か（COM の参照の同一性・両方無いも同じ）。
    pub(crate) fn same_root(&self, root_list: Option<&ID2D1CommandList>) -> bool {
        self.prev_root.as_ref() == root_list
    }

    /// 描画面の変換が前の合成とビットで同じか。
    pub(crate) fn same_scale(&self, scale: Matrix3x2) -> bool {
        let bits = |m: Matrix3x2| [m.m11, m.m12, m.m21, m.m22, m.m31, m.m32].map(f32::to_bits);
        self.prev_scale.is_some_and(|p| bits(p) == bits(scale))
    }

    /// 前の合成の入れ物を描画面へ写し終えたか（新しい入れ物と、写しを失った入れ物は偽）。
    pub(crate) fn presented(&self) -> bool {
        self.presented && !self.present_lost.get()
    }

    /// 前の写しで効果を作れず、描画面を透明のまま終えたか。
    pub(crate) fn present_lost(&self) -> bool {
        self.present_lost.get()
    }

    /// 合成か Skip・PresentOnly を終えた回に控えを置き換える。`composed` なら `presented` を偽にする。
    pub(crate) fn remember(
        &mut self,
        entries: Option<Vec<DamageEntry>>,
        root_list: Option<&ID2D1CommandList>,
        scale: Matrix3x2,
        composed: bool,
    ) {
        self.prev_entries = entries;
        self.prev_root = root_list.cloned();
        self.prev_scale = Some(scale);
        if composed {
            self.presented = false;
        }
    }

    /// 入れ物を描画面へ写し終えた印を付ける。
    pub(crate) fn mark_presented(&mut self) {
        self.presented = true;
    }

    pub(crate) fn tone(&self) -> SurfaceTone {
        self.tone
    }

    /// 合成の色空間が変わるなら入れ物と 1×1 の写し先とまとめの控えをその形式で作り直し（写しの作業用の絵と効果の列は捨てる）、
    /// まだ合成していない入れ物にする（尺度の違う値を混ぜない）。作れなければ `Err` で、呼び手が入れ物を捨てる。
    pub(crate) fn set_tone(&mut self, tone: SurfaceTone) -> windows_core::Result<()> {
        if tone.mode != self.tone.mode {
            let (bitmap, staging) = Self::storage(&self.dc, self.capacity(), tone.mode)?;
            self.bitmap = bitmap;
            *self.pixel.get_mut().unwrap_or_else(|e| e.into_inner()) = PixelReadState {
                staging,
                last: None,
            };
            self.group_work = GroupWork::new(tone.mode);
            self.shift_work = None;
            *self.present_chain.get_mut() = None;
            self.generation = 0;
            self.prev_entries = None;
            self.prev_root = None;
            self.presented = false;
        }
        self.tone = tone;
        Ok(())
    }

    /// 合成し直さずに次の回で写し直す（白の倍率だけが変わったとき）。
    pub(crate) fn request_present(&mut self) {
        self.presented = false;
    }

    /// 入れ物を透明に塗り、根の命令の列を `SOURCE_OVER` で、木の列を `emit` で描く。
    /// `scale` は描画面の変換（`GlobalArrangement` の拡大と裏返しのずらし・atlas の offset なし）。成功したら世代を 1 上げる。
    /// 戻るとき `dc` は結果に依らず的なし・変換は恒等。
    pub(crate) fn compose(
        &mut self,
        dc: &ID2D1DeviceContext,
        scale: Matrix3x2,
        root_list: Option<&ID2D1CommandList>,
        tree: &[DrawCommand],
    ) -> windows_core::Result<()> {
        prepare_dc(dc, self.tone.mode);
        // SAFETY: Windows API 境界。`dc` は UI スレッドの係だけが使う共有の DC（呼び手の約束）。
        let result = unsafe {
            dc.SetTarget(&self.bitmap);
            dc.SetDpi(96.0, 96.0);
            dc.BeginDraw();
            dc.SetTransform(&scale);
            dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            dc.Clear(Some(&D2D1_COLOR_F::default()));
            if let Some(list) = root_list {
                dc.DrawImage(
                    list,
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
            if !tree.is_empty() {
                let dc6 = dc.cast::<ID2D1DeviceContext6>().ok();
                emit(dc, dc6.as_ref(), scale, tree, &mut self.group_work);
            }
            let result = dc.EndDraw(None, None).ok();
            dc.SetTransform(&Matrix3x2::identity());
            dc.SetTarget(None::<&ID2D1Image>);
            result
        };
        if result.is_ok() {
            self.generation += 1;
        }
        result
    }

    /// 計画 `plan` の範囲だけを描き直す。先に各写しを作業用の絵を通して行い（重なる写しを
    /// 直接しない）、描く矩形ごとに軸に沿う切り抜きの中を透明に塗って根の命令の列と `emit_within`
    /// で描く。`entries` は `tree` から作った列。成功したら世代を 1 上げる。戻るとき `dc` は的なし・変換は
    /// 恒等（写しの失敗では `dc` に触っていない）。
    pub(crate) fn compose_partial(
        &mut self,
        dc: &ID2D1DeviceContext,
        scale: Matrix3x2,
        root_list: Option<&ID2D1CommandList>,
        tree: &[DrawCommand],
        entries: &[DamageEntry],
        plan: &PartialPlan,
    ) -> windows_core::Result<()> {
        // 写しは BeginDraw の前（入れ物が的に付いていない時点）に行う。
        for shift in &plan.shifts {
            self.shift(dc, shift)?;
        }
        prepare_dc(dc, self.tone.mode);
        let identity = Matrix3x2::identity();
        // SAFETY: Windows API 境界。`dc` は UI スレッドの係だけが使う共有の DC（呼び手の約束）。
        let result = unsafe {
            dc.SetTarget(&self.bitmap);
            dc.SetDpi(96.0, 96.0);
            dc.BeginDraw();
            dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            let dc6 = if tree.is_empty() {
                None
            } else {
                dc.cast::<ID2D1DeviceContext6>().ok()
            };
            for r in &plan.rects {
                dc.SetTransform(&identity);
                let clip = D2D_RECT_F {
                    left: r.left as f32,
                    top: r.top as f32,
                    right: r.right as f32,
                    bottom: r.bottom as f32,
                };
                // 整数の縁なので覆いは 0 か 1。
                dc.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                dc.SetTransform(&scale);
                dc.Clear(Some(&D2D1_COLOR_F::default()));
                if let Some(list) = root_list {
                    dc.DrawImage(
                        list,
                        None,
                        None,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    );
                }
                if !tree.is_empty() {
                    emit_within(
                        dc,
                        dc6.as_ref(),
                        scale,
                        tree,
                        entries,
                        *r,
                        &mut self.group_work,
                    );
                }
                dc.PopAxisAlignedClip();
            }
            let result = dc.EndDraw(None, None).ok();
            dc.SetTransform(&identity);
            dc.SetTarget(None::<&ID2D1Image>);
            result
        };
        if result.is_ok() {
            self.generation += 1;
        }
        result
    }

    /// 入れ物の `shift.src` を `shift.dst` へ作業用の絵を通して写す。作業用の絵は入れ物に 1 枚だけ持ち、
    /// `src` が収まらないときだけ縦横の最大へ伸ばして作り直す。
    fn shift(&mut self, dc: &ID2D1DeviceContext, shift: &RegionShift) -> windows_core::Result<()> {
        let src = shift.src;
        // 計画の写しは描画面の中（負でない・空でない）。
        let size = ((src.right - src.left) as u32, (src.bottom - src.top) as u32);
        let work = match self.shift_work.take() {
            Some(w) if covers(pixel_size(&w), size) => w,
            old => create_bitmap(
                dc,
                grown(old.as_ref().map_or((0, 0), pixel_size), size),
                intermediate_format(self.tone.mode),
                D2D1_BITMAP_OPTIONS_NONE,
            )?,
        };
        let work = &*self.shift_work.insert(work);
        let src_rect = D2D_RECT_U {
            left: src.left as u32,
            top: src.top as u32,
            right: src.right as u32,
            bottom: src.bottom as u32,
        };
        let work_rect = D2D_RECT_U {
            left: 0,
            top: 0,
            right: size.0,
            bottom: size.1,
        };
        let dst = D2D_POINT_2U {
            x: shift.dst.0,
            y: shift.dst.1,
        };
        // SAFETY: Windows API 境界。元と先はどちらの写しでも別の絵（重ならない）。
        unsafe {
            work.CopyFromBitmap(None, &self.bitmap, Some(&src_rect))
                .ok()?;
            self.bitmap
                .CopyFromBitmap(Some(&dst), work, Some(&work_rect))
                .ok()
        }
    }

    /// `dst`（`BeginDraw` の中の DC）を透明に塗り、入れ物を写しの効果の列に通して整数の `offset` に
    /// `NEAREST_NEIGHBOR`・`SOURCE_OVER` で 1 度描く。入れ物は読むだけ。描く失敗は `dst` の `EndDraw` に出る。
    pub(crate) fn copy_to(&self, dst: &ID2D1DeviceContext, offset: POINT) {
        prepare_dc(dst, ComposeMode::F16);
        // SAFETY: Windows API 境界。
        unsafe {
            dst.SetTransform(&Matrix3x2::identity());
            dst.Clear(Some(&D2D1_COLOR_F::default()));
        }
        self.present(dst, offset, &self.visible());
    }

    /// 透明に塗った後の `dst` へ、入れ物の `src` の範囲を写しの効果の列に通して `offset` へ描く。
    /// 効果を作れなければ塗った透明のまま終え、写しを失った印を立てる。
    fn present(&self, dst: &ID2D1DeviceContext, offset: POINT, src: &D2D_RECT_F) {
        match self.draw_present(dst, offset, src) {
            Ok(()) => self.present_lost.set(false),
            Err(err) => self.lose_present(&err),
        }
    }

    fn draw_present(
        &self,
        dst: &ID2D1DeviceContext,
        offset: POINT,
        src: &D2D_RECT_F,
    ) -> windows_core::Result<()> {
        let mut slot = self.present_chain.borrow_mut();
        let chain = match &mut *slot {
            Some(chain) => chain,
            None => slot.insert(PresentChain::new(&self.dc, self.tone.mode)?),
        };
        let image = chain.image(&self.bitmap, self.tone.white_scale)?;
        // SAFETY: Windows API 境界。
        unsafe {
            dst.DrawImage(
                image,
                Some(&Vector2 {
                    x: offset.x as f32,
                    y: offset.y as f32,
                }),
                Some(src),
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
        }
        Ok(())
    }

    /// 控えた写しの効果の列を捨てる（次の写しで作り直す）。写しの失敗が `dst` の `EndDraw` に出た回に呼ぶ。
    pub(crate) fn drop_present_chain(&self) {
        *self.present_chain.borrow_mut() = None;
    }

    /// 写しを失った印を立て、効果の列を捨てる（次の写しで作り直す）。
    pub(super) fn lose_present(&self, err: &windows_core::Error) {
        self.drop_present_chain();
        error!(
            size = ?self.size,
            generation = self.generation,
            stage = "present_image",
            error = ?err,
            hresult = format_args!("0x{:08X}", err.code().0),
            "copy to drawing surface failed: cleared to transparent"
        );
        self.present_lost.set(true);
        // 描き直しを頼む係（`retry_lost_present`）は回った tick でしか見ないので、次の画面更新を起こす。
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::GRAPHICS);
    }

    /// [`Self::copy_to`] と同じ置き方で、色を変えずに描く（読み戻し用）。
    pub(crate) fn draw_intermediate(&self, dst: &ID2D1DeviceContext, offset: POINT) {
        // SAFETY: Windows API 境界。
        unsafe {
            dst.SetTransform(&Matrix3x2::identity());
            dst.Clear(Some(&D2D1_COLOR_F::default()));
            dst.DrawImage(
                &self.bitmap,
                Some(&Vector2 {
                    x: offset.x as f32,
                    y: offset.y as f32,
                }),
                Some(&self.visible()),
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
        }
    }

    /// `dst`（部分の矩形 `rect` で `BeginDraw` した DC）の `offset` から `rect` の大きさを透明に塗り、
    /// 入れ物の `rect` を写しの効果の列に通して `offset` へ `NEAREST_NEIGHBOR`・`SOURCE_OVER` で 1 度描く。
    /// `offset` は `rect` の左上が来る位置。入れ物は読むだけ。効果を作れないときは [`Self::copy_to`] と同じ。
    pub(crate) fn copy_rect_to(&self, dst: &ID2D1DeviceContext, rect: PxRect, offset: POINT) {
        let (x, y) = (offset.x as f32, offset.y as f32);
        let (w, h) = (
            (rect.right - rect.left) as f32,
            (rect.bottom - rect.top) as f32,
        );
        prepare_dc(dst, ComposeMode::F16);
        // SAFETY: Windows API 境界。
        unsafe {
            dst.SetTransform(&Matrix3x2::identity());
            // 塗りを写す矩形の中に閉じる（Clear は切り抜きの中だけを塗る）。
            dst.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            dst.Clear(Some(&D2D1_COLOR_F::default()));
        }
        self.present(
            dst,
            offset,
            &D2D_RECT_F {
                left: rect.left as f32,
                top: rect.top as f32,
                right: rect.right as f32,
                bottom: rect.bottom as f32,
            },
        );
        // SAFETY: Windows API 境界。上で積んだ切り抜きを外す。
        unsafe { dst.PopAxisAlignedClip() };
    }

    #[cfg(test)]
    pub(crate) fn staging_format(&self) -> crate::bindings::DXGI_FORMAT {
        let state = self.pixel.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: 生きている絵の形式を読むだけ。
        unsafe { state.staging.GetPixelFormat() }.format
    }

    /// 1 画素（座標は呼び手が範囲の内と確かめ済み・世代は 1 以上）。`(x, y, 世代)` が控えと同じなら
    /// GPU から読まない。`Map(READ)` は GPU が合成を終えるまで待つ。
    pub(crate) fn read_pixel(&self, x: u32, y: u32) -> windows_core::Result<[u8; 4]> {
        // 錠を持ったまま写し・Map・Unmap・控えの更新を行う（2 つの読みが写し先を取り合わない）。
        let mut state = self.pixel.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((lx, ly, lg, value)) = state.last
            && (lx, ly, lg) == (x, y, self.generation)
        {
            return Ok(value);
        }
        let src = D2D_RECT_U {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
        };
        let mode = self.tone.mode;
        // SAFETY: Windows API 境界。`Map(READ)` の `bits` は少なくとも合成の色空間の 1 画素のバイトを指す。
        let value = unsafe {
            state
                .staging
                .CopyFromBitmap(None, &self.bitmap, Some(&src))
                .ok()?;
            let mut mapped = D2D1_MAPPED_RECT::default();
            state.staging.Map(D2D1_MAP_OPTIONS_READ, &mut mapped).ok()?;
            let bytes = std::slice::from_raw_parts(mapped.bits, pixel_bytes(mode));
            let pixel = rows_to_bgra8(bytes, mapped.pitch, (1, 1), mode);
            state.staging.Unmap().ok()?;
            [pixel[0], pixel[1], pixel[2], pixel[3]]
        };
        self.gpu_reads.fetch_add(1, Ordering::Relaxed);
        state.last = Some((x, y, self.generation, value));
        Ok(value)
    }

    /// 全体（1 行＝幅×4 バイトに詰めた BGRA のガンマの値）。写し先は `device` の新しい DC で作って捨てる
    /// （共有の DC と 1 画素の写し先に触らないので錠を要らない）。
    pub(crate) fn read_all(&self, device: &ID2D1Device) -> windows_core::Result<Vec<u8>> {
        let (width, height) = self.size;
        let mode = self.tone.mode;
        // SAFETY: Windows API 境界。`Map(READ)` の `bits` は `pitch` 刻みの `height` 行を指し、
        // 最後の行は少なくとも幅×合成の色空間の 1 画素のバイト。
        unsafe {
            let dc = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            prepare_dc(&dc, mode);
            let staging = create_bitmap(
                &dc,
                self.size,
                intermediate_format(mode),
                D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            )?;
            let src = D2D_RECT_U {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            staging
                .CopyFromBitmap(None, &self.bitmap, Some(&src))
                .ok()?;
            let mut mapped = D2D1_MAPPED_RECT::default();
            staging.Map(D2D1_MAP_OPTIONS_READ, &mut mapped).ok()?;
            let rows: &[u8] = match height {
                0 => &[],
                h => std::slice::from_raw_parts(
                    mapped.bits,
                    (h as usize - 1) * mapped.pitch as usize + width as usize * pixel_bytes(mode),
                ),
            };
            let bytes = rows_to_bgra8(rows, mapped.pitch, self.size, mode);
            staging.Unmap().ok()?;
            Ok(bytes)
        }
    }

    #[cfg(test)]
    pub(crate) fn bitmap(&self) -> &ID2D1Bitmap1 {
        &self.bitmap
    }

    #[cfg(test)]
    pub(crate) fn staging(&self) -> ID2D1Bitmap1 {
        let state = self.pixel.lock().unwrap_or_else(|e| e.into_inner());
        state.staging.clone()
    }

    #[cfg(test)]
    pub(crate) fn group_work(&self) -> &GroupWork {
        &self.group_work
    }

    #[cfg(test)]
    pub(crate) fn has_present_chain(&self) -> bool {
        self.present_chain.borrow().is_some()
    }

    #[cfg(test)]
    pub(crate) fn shift_work(&self) -> Option<&ID2D1Bitmap1> {
        self.shift_work.as_ref()
    }

    /// GPU から読んだ回数。
    #[cfg(test)]
    pub(crate) fn gpu_reads(&self) -> u64 {
        self.gpu_reads.load(Ordering::Relaxed)
    }
}
