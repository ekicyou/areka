//! 描く列を DC へ再生する係（COM を呼ぶのはここだけ）。

use super::super::MixMode;
use super::command::*;
use super::diff::{DamageEntry, PxRect};
use super::emit_dissolve::{DotUse, DotWork, dot_origin, draw_dissolve};
use super::emit_read::{draw_blend_atop, draw_layer_on_scratch, reads_destination};
use crate::bindings::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_BLEND_MODE, D2D1_BLEND_MODE_DISSOLVE, D2D1_COMPOSITE_MODE,
    D2D1_COMPOSITE_MODE_SOURCE_ATOP, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_INTERPOLATION_MODE,
    D2D1_LAYER_OPTIONS1_INITIALIZE_FROM_BACKGROUND, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_PIXEL_FORMAT, D2D1_PRIMITIVE_BLEND_COPY,
    D2D1_PRIMITIVE_BLEND_SOURCE_OVER, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext,
    ID2D1DeviceContext6, ID2D1Image, ID2D1Layer,
};
use crate::bindings::{E_INVALIDARG, E_POINTER};
use crate::ecs::graphics::color::{ComposeMode, intermediate_format, prepare_dc};
use crate::ecs::graphics::visual::placement::invert;
use crate::numerics::{Aabb, to_rect_f};
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::error;
use windows_core::Interface;
use windows_numerics::Matrix3x2;

/// 描く 1 件の描き方（`draw_method` の答え）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrawMethod {
    /// `DrawImage` をこの重ね方で。
    Image(D2D1_COMPOSITE_MODE),
    /// `BlendImage` をこのブレンドで。
    Blend(D2D1_BLEND_MODE),
    /// 下の画素とブレンドで混ぜ、`SOURCE_ATOP` で閉じる。
    BlendAtop(D2D1_BLEND_MODE),
    /// ブレンドの描き方（`ID2D1DeviceContext6`）が無い。この重ね方で描く
    /// （`Blend` は `SOURCE_OVER`・`BlendAtop` は `SOURCE_ATOP`）。
    BlendUnavailable(D2D1_COMPOSITE_MODE),
    /// 重ね方 0〜12・ブレンド 0〜25 の外。D2D へ渡さず `SOURCE_OVER` で描く。
    OutOfRange,
}

/// 混ぜ方と「ブレンドの描き方が在るか」から描き方を決める。範囲の確かめが先。
pub(crate) fn draw_method(mix: MixMode, blend_available: bool) -> DrawMethod {
    match mix {
        MixMode::Composite(c) if (0..=12).contains(&c) => DrawMethod::Image(c),
        MixMode::Blend(b) if (0..=25).contains(&b) => {
            if blend_available {
                DrawMethod::Blend(b)
            } else {
                DrawMethod::BlendUnavailable(D2D1_COMPOSITE_MODE_SOURCE_OVER)
            }
        }
        MixMode::BlendAtop(b) if (0..=25).contains(&b) => {
            if blend_available {
                DrawMethod::BlendAtop(b)
            } else {
                DrawMethod::BlendUnavailable(D2D1_COMPOSITE_MODE_SOURCE_ATOP)
            }
        }
        _ => DrawMethod::OutOfRange,
    }
}

/// その種類の誤りをプロセスで初めて見たときだけ `true`（`error!` を残す番）。
pub(crate) fn report_once(reported: &AtomicBool) -> bool {
    !reported.swap(true, Ordering::Relaxed)
}

static BLEND_UNAVAILABLE: AtomicBool = AtomicBool::new(false);
static MIX_OUT_OF_RANGE: AtomicBool = AtomicBool::new(false);

/// まとめの作業用の絵と DC の控え（描画面ごと）。
///
/// 節・装置・大きさが同じ間は前の回の絵と DC を使い回す（絵を毎回作るのが一番重いため）。
/// 再生 1 回（`emit`・`emit_within`）で描かなかった節の分は、その再生の終わりに放す。
#[derive(Default)]
pub(crate) struct GroupWork {
    /// 描き先の入れ物の合成の色空間（作業用の絵の形式と精度）。
    pub(super) mode: ComposeMode,
    slots: Vec<WorkSlot>,
    /// `DISSOLVE` の点を打つ作業用の DC と絵（`created`・`len` には数えない）。
    pub(super) dots: DotWork,
    /// 作った絵の数（使い回しの確かめ用）。
    created: u64,
    /// まとめを描くために積んだ層の数（層を省く道の確かめ用）。
    layers: u64,
}

/// 控えの用途。`BlendAtop` で重ねるまとめは同じ節で中身の絵と描き先の写しの両方を持ち、切り抜かれた
/// 半透明の節は不透明度の層と図形の切り抜きの層の中身を別々に持つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WorkUse {
    Group,
    Copy,
    /// 描き先を読む件を中に持つ不透明度の層の中身。
    Opacity,
    /// 描き先を読む件を中に持つ図形の切り抜きの層の中身。
    Clip,
}

pub(super) struct WorkSlot {
    key: (bevy_ecs::entity::Entity, WorkUse),
    device: ID2D1Device,
    size: D2D_SIZE_U,
    pub(super) dc: ID2D1DeviceContext,
    pub(super) bitmap: ID2D1Bitmap1,
    used: bool,
}

impl GroupWork {
    pub(crate) fn new(mode: ComposeMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    fn begin(&mut self) {
        for slot in &mut self.slots {
            slot.used = false;
        }
        self.dots.begin();
    }

    fn sweep(&mut self) {
        self.slots.retain(|slot| slot.used);
        self.dots.sweep();
    }

    /// 節と用途 `key` の控えを抜き出す。装置か大きさが違えば作り直す。
    pub(super) fn take(
        &mut self,
        dc: &ID2D1DeviceContext,
        key: (bevy_ecs::entity::Entity, WorkUse),
        size: D2D_SIZE_U,
    ) -> windows_core::Result<WorkSlot> {
        let mut device = None;
        // SAFETY: Windows API 境界。生きている DC から装置を取るだけ。
        unsafe { dc.GetDevice(&mut device) };
        let device = device.ok_or_else(|| windows_core::Error::from(E_POINTER))?;
        if let Some(i) = self.slots.iter().position(|s| s.key == key) {
            let slot = self.slots.swap_remove(i);
            if slot.device == device && slot.size == size {
                return Ok(slot);
            }
        }
        // SAFETY: Windows API 境界。生きている装置から DC を作るだけ。
        let work = unsafe { device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }?;
        prepare_dc(&work, self.mode);
        let bitmap = target_bitmap(&work, self.mode, size)?;
        self.created += 1;
        Ok(WorkSlot {
            key,
            device,
            size,
            dc: work,
            bitmap,
            used: true,
        })
    }

    pub(super) fn put(&mut self, mut slot: WorkSlot) {
        slot.used = true;
        self.slots.push(slot);
    }

    #[cfg(test)]
    pub(crate) fn mode(&self) -> ComposeMode {
        self.mode
    }

    /// 控えの作業用の絵の形式。
    #[cfg(test)]
    pub(super) fn formats(&self) -> Vec<crate::bindings::DXGI_FORMAT> {
        self.slots
            .iter()
            // SAFETY: 生きている絵の形式を読むだけ。
            .map(|s| unsafe { s.bitmap.GetPixelFormat() }.format)
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn created(&self) -> u64 {
        self.created
    }

    #[cfg(test)]
    pub(crate) fn layers(&self) -> u64 {
        self.layers
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.slots.len()
    }

    /// 用途 `use_` の控えを持つか。
    #[cfg(test)]
    pub(super) fn holds(&self, use_: WorkUse) -> bool {
        self.slots.iter().any(|s| s.key.1 == use_)
    }
}

/// 合成の色空間 `mode` の形式の、描き先にできる絵（1 DIP＝1 画素）。
pub(super) fn target_bitmap(
    dc: &ID2D1DeviceContext,
    mode: ComposeMode,
    size: D2D_SIZE_U,
) -> windows_core::Result<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: intermediate_format(mode),
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
        colorContext: ManuallyDrop::new(None),
    };
    // SAFETY: Windows API 境界。生きている DC から絵を作るだけ。
    unsafe { dc.CreateBitmap(size, None, 0, &props) }
}

/// 列 `commands` を `dc` へ画家の順に再生する。
///
/// - `root` は描画面の変換（`GlobalArrangement` の拡大＋`BeginDraw` の offset）。DIP→物理。
/// - `Draw` は `world_mat * root`・軸に沿う切り抜きは `root`（矩形は DIP のまま渡す）・
///   図形の切り抜きは DC を恒等にして局所→物理の全部を層の `maskTransform` で渡す。
/// - ブレンドは世界の変形を効かせたあと `BlendImage` で描き、絵の外を変えない。
///   ブレンドの描き方が無いときと範囲の外の値は、種類ごとにプロセスで 1 度だけ `error!` を残して
///   `SOURCE_OVER` で描く。
/// - `DISSOLVE` の点は、世界の (0, 0) が描き先に在る画素から数える（`emit_dissolve`）。まとめの中ではまとめの
///   1 枚での位置、まとめを閉じる絵では親の `root` での位置。
/// - `BlendAtop` は描き先の画素を作業用の絵へ写してその上でブレンドし、`SOURCE_ATOP` で閉じる
///   （`emit_read`）。まとめも 1 枚を同じ描き方で閉じる。
/// - 層はどれも変換を恒等にし、範囲を物理の整数の矩形へ外向きに丸めて積む。
/// - まとめ（`PushGroup`〜`PopGroup`）は中身を透明から始まる 1 枚に描き、節の変換を当てて `mix` で重ねる
///   （[`draw_group`]）。`emit_within` でも中身は全部描く。作業用の絵と DC は `work` の控えを使い回す。
/// - 不透明度の層は透明から始まり、降ろすとき `SOURCE_OVER` で不透明度を掛けて重なる。層の中の
///   重ね方とブレンドは、同じ層の中で先に描いた画素に効く。
/// - 図形の切り抜きの層は背景の写しから始まり（`INITIALIZE_FROM_BACKGROUND`）、積む時点だけ基本の
///   混ぜ方を `COPY` にする。降ろすとき覆いの割合で層と的を線形に補間するので、中の重ね方と
///   ブレンドは切り抜きの形に依らず下の画素に効き、外側は変わらない。基本の混ぜ方は
///   積む時点の値が効き、積んだ直後に `SOURCE_OVER` へ戻す（降ろす直前だけ `COPY` にすると誤る）。
/// - 層を積んだ間に描き先の絵から何を読めるかは D2D の層の作り方次第なので、描き先を読む件を中に
///   持つ不透明度の層・図形の切り抜きの層・近道のまとめは、層を使わず作業用の絵で描く（`emit_read`）。
/// - `dc6` はブレンドの描き方（`BlendImage`）を持つ同じ DC。持たない DC なら `None`。
///   呼び手が合成の回に 1 度 `dc.cast()` して渡す。
/// - 戻ってきたとき DC の変換は `root` に戻してある。D2D の描画の呼び出しは HRESULT を返さず、
///   失敗は呼び手の `EndDraw` の結果に出る。
pub(crate) fn emit(
    dc: &ID2D1DeviceContext,
    dc6: Option<&ID2D1DeviceContext6>,
    root: Matrix3x2,
    commands: &[DrawCommand],
    work: &mut GroupWork,
) {
    work.begin();
    play(dc, dc6, root, commands, None, work);
    work.sweep();
}

/// `emit` と同じ再生で、項の `bounds` が描く矩形 `rect` と交わらない件（`Draw`）を飛ばす。
///
/// 層の命令は全部そのまま積み降ろし、層の旗は変えない。範囲の外の画素は呼び手の切り抜きが守るので、
/// 飛ばすのは性能のためだけ。前提: `entries` は同じ `commands` から作った列（Pop 以外の命令と
/// 1 対 1）。項の無い件は飛ばさずに描く。
pub(crate) fn emit_within(
    dc: &ID2D1DeviceContext,
    dc6: Option<&ID2D1DeviceContext6>,
    root: Matrix3x2,
    commands: &[DrawCommand],
    entries: &[DamageEntry],
    rect: PxRect,
    work: &mut GroupWork,
) {
    // 列のずれは静かに画素を誤らせる（別の件の bounds で飛ばす）。
    debug_assert_eq!(
        entries.len(),
        commands.iter().filter(|c| !is_pop(c)).count(),
        "entries は同じ commands から作った列でない"
    );
    work.begin();
    play(dc, dc6, root, commands, Some((entries, rect)), work);
    work.sweep();
}

pub(super) fn play(
    dc: &ID2D1DeviceContext,
    dc6: Option<&ID2D1DeviceContext6>,
    root: Matrix3x2,
    commands: &[DrawCommand],
    within: Option<(&[DamageEntry], PxRect)>,
    work: &mut GroupWork,
) {
    let identity = Matrix3x2::identity();
    let mut index = 0usize;
    let mut next = 0usize;
    while let Some(command) = commands.get(next) {
        next += 1;
        let entry = index;
        if !is_pop(command) {
            index += 1;
        }
        if matches!(
            command,
            DrawCommand::PushOpacity(_) | DrawCommand::PushClipGeometry(_)
        ) {
            let end = pair_end(commands, next);
            let inner = &commands[next..end];
            // SAFETY: 呼び手が `BeginDraw` の中で呼ぶ。描き先を読む件のある層はほかに積まずに描く。
            if reads_destination(inner)
                && unsafe { draw_layer_on_scratch(dc, dc6, root, command, inner, work) }
            {
                next = end + 1;
                index += inner.iter().filter(|c| !is_pop(c)).count();
                continue;
            }
        }
        if let DrawCommand::PushGroup(group) = command {
            let inner = &commands[next..pair_end(commands, next)];
            next += inner.len() + 1;
            index += inner.iter().filter(|c| !is_pop(c)).count();
            draw_group(dc, dc6, root, group, inner, work);
            continue;
        }
        // SAFETY: Windows API 境界。呼び手が `BeginDraw` の中で呼ぶ。push と pop は `build` が対で出す。
        unsafe {
            match command {
                DrawCommand::Draw(item) => {
                    if let Some((entries, rect)) = within
                        && entries
                            .get(entry)
                            .is_some_and(|e| e.bounds.intersect(rect).is_empty())
                    {
                        continue;
                    }
                    dc.SetTransform(&(item.world_mat * root));
                    draw_image(
                        dc,
                        dc6,
                        item.command_list.get(),
                        item.entity,
                        item.mix_mode,
                        item.interpolation_mode,
                        (item.world_aabb, root),
                        (root, DotUse::Item),
                        work,
                    );
                }
                DrawCommand::PushClipRect(clip) => {
                    dc.SetTransform(&root);
                    dc.PushAxisAlignedClip(
                        &to_rect_f(clip.world_aabb.0),
                        D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    );
                }
                DrawCommand::PopClipRect => dc.PopAxisAlignedClip(),
                DrawCommand::PushClipGeometry(clip) => push_clip_geometry(dc, clip, root),
                DrawCommand::PopClipGeometry => dc.PopLayer(),
                DrawCommand::PushOpacity(layer) => {
                    dc.SetTransform(&identity);
                    let params = D2D1_LAYER_PARAMETERS1 {
                        contentBounds: outward_physical(layer.world_aabb, root),
                        geometricMask: ManuallyDrop::new(None),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        maskTransform: identity,
                        opacity: layer.opacity,
                        opacityBrush: ManuallyDrop::new(None),
                        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                    };
                    dc.PushLayer(&params, None::<&ID2D1Layer>);
                }
                DrawCommand::PopOpacity => dc.PopLayer(),
                // `PushGroup` は上で対の `PopGroup` まで進めている。
                DrawCommand::PushGroup(_) | DrawCommand::PopGroup => {}
            }
        }
    }
    // SAFETY: Windows API 境界。
    unsafe { dc.SetTransform(&root) };
}

/// 図形の切り抜きの層を、DC の変換を恒等にして積む。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼び、対の `PopLayer` を出す。
pub(super) unsafe fn push_clip_geometry(
    dc: &ID2D1DeviceContext,
    clip: &ClipGeometry,
    root: Matrix3x2,
) {
    let params = D2D1_LAYER_PARAMETERS1 {
        contentBounds: outward_physical(clip.world_aabb, root),
        geometricMask: ManuallyDrop::new(Some(clip.geometry.get().clone())),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: clip.world_mat * root,
        opacity: 1.0,
        opacityBrush: ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS1_INITIALIZE_FROM_BACKGROUND,
    };
    // SAFETY: 呼び手の約束（`BeginDraw` の中）。
    unsafe {
        dc.SetTransform(&Matrix3x2::identity());
        // 積む時点の基本の混ぜ方が降ろすときに効く。
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
        dc.PushLayer(&params, None::<&ID2D1Layer>);
        dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
    }
    // 層が自分で AddRef する。ここで持った複製を返す。
    drop(ManuallyDrop::into_inner(params.geometricMask));
}

fn is_pop(command: &DrawCommand) -> bool {
    matches!(
        command,
        DrawCommand::PopClipRect
            | DrawCommand::PopClipGeometry
            | DrawCommand::PopOpacity
            | DrawCommand::PopGroup
    )
}

/// `start` から始まる中身を閉じる Pop の位置（対が無ければ列の終わり）。push と pop は `build` が対で出す。
pub(super) fn pair_end(commands: &[DrawCommand], start: usize) -> usize {
    let mut depth = 0usize;
    for (i, command) in commands.iter().enumerate().skip(start) {
        if is_pop(command) {
            if depth == 0 {
                return i;
            }
            depth -= 1;
        } else if !matches!(command, DrawCommand::Draw(_)) {
            depth += 1;
        }
    }
    commands.len()
}

/// 絵 `image` を今の変換のまま混ぜ方 `mix` で描く。ブレンドの描き方が無いときは落とし先の重ね方で、
/// 範囲の外の値は `SOURCE_OVER` で、種類ごとにプロセスで 1 度だけ `error!` を残して描く。
/// `bounds` は絵の外接矩形とそれを物理へ写す変換（描き先を読む件と `DISSOLVE` の範囲に使う）。
/// `dots` は描き先の根の変換（`DISSOLVE` の点の原点）と用途。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼ぶ。`dc6` は `dc` と同じ DC。
#[allow(clippy::too_many_arguments)]
unsafe fn draw_image(
    dc: &ID2D1DeviceContext,
    dc6: Option<&ID2D1DeviceContext6>,
    image: &ID2D1Image,
    entity: bevy_ecs::entity::Entity,
    mix: MixMode,
    interpolation: D2D1_INTERPOLATION_MODE,
    bounds: (Aabb, Matrix3x2),
    dots: (Matrix3x2, DotUse),
    work: &mut GroupWork,
) {
    let composite = match draw_method(mix, dc6.is_some()) {
        DrawMethod::Image(c) => c,
        DrawMethod::Blend(D2D1_BLEND_MODE_DISSOLVE) => {
            if let Some(dc6) = dc6 {
                let (origin, exact) = (dot_origin(dots.0), bounds.0.transform(bounds.1));
                let key = (entity, dots.1);
                // SAFETY: 呼び手の約束（`BeginDraw` の中）。
                unsafe { draw_dissolve(dc, dc6, image, interpolation, origin, exact, key, work) };
            }
            return;
        }
        DrawMethod::Blend(b) => {
            if let Some(dc6) = dc6 {
                // SAFETY: 呼び手の約束（`BeginDraw` の中）。
                unsafe { dc6.BlendImage(image, b, None, None, interpolation) };
            }
            return;
        }
        DrawMethod::BlendAtop(b) => {
            let exact = bounds.0.transform(bounds.1);
            // SAFETY: 呼び手の約束（`BeginDraw` の中）。
            unsafe { draw_blend_atop(dc, image, interpolation, b, exact, work, entity) };
            return;
        }
        DrawMethod::BlendUnavailable(c) => {
            if report_once(&BLEND_UNAVAILABLE) {
                error!(
                    entity = ?entity,
                    mix_mode = ?mix,
                    composite_mode = ?c,
                    "[emit] BlendImage is unavailable (Windows 10 before 1903); drawing with the composite mode"
                );
            }
            c
        }
        DrawMethod::OutOfRange => {
            if report_once(&MIX_OUT_OF_RANGE) {
                error!(
                    entity = ?entity,
                    mix_mode = ?mix,
                    "[emit] mix mode out of range; drawing with SOURCE_OVER"
                );
            }
            D2D1_COMPOSITE_MODE_SOURCE_OVER
        }
    };
    // SAFETY: 呼び手の約束（`BeginDraw` の中）。
    unsafe { dc.DrawImage(image, None, None, interpolation, composite) };
}

/// 命令の列 `inner` が `SOURCE_OVER` で重ねるまとめ 1 つだけなら、そのまとめと中身。
/// ほかの重ね方とブレンドのまとめは、層の透明な画素にではなく下の画素に効いてしまうので数えない。
fn lone_group(inner: &[DrawCommand]) -> Option<(&GroupLayer, &[DrawCommand])> {
    let [
        DrawCommand::PushGroup(group),
        content @ ..,
        DrawCommand::PopGroup,
    ] = inner
    else {
        return None;
    };
    (group.mix == MixMode::default() && pair_end(inner, 1) == inner.len() - 1)
        .then_some((group, content))
}

/// まとめ 1 つを描く。`inner` は中身の命令（対の `PushGroup`・`PopGroup` を含まない）。
///
/// `SOURCE_OVER` で `crop` が無く、節の局所→物理の変換が整数の平行移動なら、透明から始まるまとめの不透明度の層で描く
/// （局所の画素の格子が的の格子と重なるので、作業用の絵を通す答えと同じ）。不透明度が 1 で、中身が `SOURCE_OVER` の
/// まとめ 1 つだけ（[`lone_group`]）なら、層を積まず、層の範囲で切ってそのまとめを描く（不透明度 1 の層は範囲で切る
/// だけなので、`U8` の画素は層を通す絵と同じ。`F16` の画素は、下に画素が在る所で、半精度の丸め 1 つ分まで違う）。
/// ほかは作業用の絵（[`group_image`]）を節の変換で `sampling`（無ければ `LINEAR`）・`mix` で描く。作業用の絵を
/// 作れなければ `error!` を残してまとめごと描かない。
fn draw_group(
    dc: &ID2D1DeviceContext,
    dc6: Option<&ID2D1DeviceContext6>,
    root: Matrix3x2,
    group: &GroupLayer,
    inner: &[DrawCommand],
    work: &mut GroupWork,
) {
    let to_px = group.world_mat * root;
    let on_grid = (to_px.m11, to_px.m12, to_px.m21, to_px.m22) == (1.0, 0.0, 0.0, 1.0)
        && to_px.m31.fract() == 0.0
        && to_px.m32.fract() == 0.0;
    if on_grid
        && group.crop.is_none()
        && group.mix == MixMode::default()
        && !reads_destination(inner)
    {
        let identity = Matrix3x2::identity();
        let bounds = outward_physical(group.world_aabb, root);
        if group.opacity == 1.0
            && let Some((lone, content)) = lone_group(inner)
        {
            // SAFETY: Windows API 境界。呼び手が `BeginDraw` の中で呼ぶ。切り抜きは内のまとめを描いた後に必ず降ろす。
            unsafe {
                dc.SetTransform(&identity);
                dc.PushAxisAlignedClip(&bounds, D2D1_ANTIALIAS_MODE_ALIASED);
                draw_group(dc, dc6, root, lone, content, work);
                dc.PopAxisAlignedClip();
            }
            return;
        }
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: bounds,
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: identity,
            opacity: group.opacity,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        work.layers += 1;
        // SAFETY: Windows API 境界。呼び手が `BeginDraw` の中で呼ぶ。層は中身を再生した後に必ず降ろす。
        unsafe {
            dc.SetTransform(&identity);
            dc.PushLayer(&params, None::<&ID2D1Layer>);
            play(dc, dc6, root, inner, None, work);
            dc.PopLayer();
        }
        return;
    }
    let image = match group_image(dc, dc6.is_some(), group, inner, work) {
        Ok(image) => image,
        Err(e) => {
            error!(
                entity = ?group.entity,
                width = group.local_aabb.width(),
                height = group.local_aabb.height(),
                error = ?e,
                hresult = format_args!("0x{:08X}", e.code().0),
                "[emit] まとめの作業用の絵を作れないので、まとめごと描かない"
            );
            return;
        }
    };
    let origin = Matrix3x2::translation(group.local_aabb.left(), group.local_aabb.top());
    // SAFETY: Windows API 境界。呼び手が `BeginDraw` の中で呼ぶ。絵は `EndDraw` を済ませた的。
    unsafe {
        dc.SetTransform(&(origin * to_px));
        draw_image(
            dc,
            dc6,
            &image,
            group.entity,
            group.mix,
            group.interpolation(),
            (group.local_aabb, to_px),
            (root, DotUse::Sheet),
            work,
        );
    }
}

/// まとめの中身を、同じ装置の別の DC で、透明に塗った `local_aabb` の大きさの絵（1 DIP＝1 画素）へ描く。
/// 不透明度が 1 未満か補間の指定が在れば、その絵を描く 1 件だけの命令の列に包んで返す（`DrawImage` は不透明度を
/// 受けず、絵の外の透明な画素を縁に混ぜるため）。絵と DC は `work` の控え。描けなければ控えを捨てる（次の回に作り直す）。
fn group_image(
    dc: &ID2D1DeviceContext,
    blend: bool,
    group: &GroupLayer,
    inner: &[DrawCommand],
    work: &mut GroupWork,
) -> windows_core::Result<ID2D1Image> {
    let b = group.local_aabb;
    let size = D2D_SIZE_U {
        width: b.width() as u32,
        height: b.height() as u32,
    };
    let inverse = invert(group.world_mat).ok_or_else(|| windows_core::Error::from(E_INVALIDARG))?;
    let root = inverse * Matrix3x2::translation(-b.left(), -b.top());
    let slot = work.take(dc, (group.entity, WorkUse::Group), size)?;
    let work6 = if blend { slot.dc.cast().ok() } else { None };
    // SAFETY: Windows API 境界。控えの DC と絵は同じ装置の生きている資源で、`BeginDraw` と `EndDraw` の対の中で描く。
    unsafe {
        slot.dc.SetTarget(&slot.bitmap);
        slot.dc.BeginDraw();
        slot.dc.Clear(None);
        play(&slot.dc, work6.as_ref(), root, inner, None, work);
        let ended = slot.dc.EndDraw(None, None);
        slot.dc.SetTarget(None);
        ended.ok()?;
    }
    let image = if group.opacity < 1.0 || group.sampling.is_some() {
        wrapped_image(&slot, group)?
    } else {
        slot.bitmap.cast()?
    };
    work.put(slot);
    Ok(image)
}

/// 控えの絵の `group.crop` の所を、`group` の不透明度と補間で描く `DrawBitmap` 1 件の命令の列。
fn wrapped_image(slot: &WorkSlot, group: &GroupLayer) -> windows_core::Result<ID2D1Image> {
    let dc = &slot.dc;
    let sheet = group.local_aabb;
    let part = group.crop.map(|c| D2D_RECT_F {
        left: c.left() - sheet.left(),
        top: c.top() - sheet.top(),
        right: c.right() - sheet.left(),
        bottom: c.bottom() - sheet.top(),
    });
    let part = part.as_ref().map(std::ptr::from_ref);
    // SAFETY: Windows API 境界。控えの DC と絵は同じ装置の生きている資源で、`BeginDraw` と `EndDraw` の対の中で記録する。
    unsafe {
        let list = dc.CreateCommandList()?;
        dc.SetTarget(&list);
        dc.SetTransform(&Matrix3x2::identity());
        dc.BeginDraw();
        dc.DrawBitmap(
            &slot.bitmap,
            part,
            group.opacity,
            group.interpolation(),
            part,
            None,
        );
        let ended = dc.EndDraw(None, None);
        dc.SetTarget(None);
        ended.ok()?;
        list.Close().ok()?;
        list.cast()
    }
}

/// DIP の矩形を `root` で物理へ写し、整数へ外向きに丸める（層の写しを画素の格子に揃える）。
pub(super) fn outward_physical(world_aabb: Aabb, root: Matrix3x2) -> D2D_RECT_F {
    let b = world_aabb.transform(root).0;
    D2D_RECT_F {
        left: b.left.floor(),
        top: b.top.floor(),
        right: b.right.ceil(),
        bottom: b.bottom.ceil(),
    }
}
