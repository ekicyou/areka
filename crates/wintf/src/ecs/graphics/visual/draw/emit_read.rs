//! 描き先の画素を読む描き方（描き先の写しの上で混ぜ、`SOURCE_ATOP` で閉じる）。

use super::super::MixMode;
use super::command::DrawCommand;
use super::diff::{Parent, PxRect, item_bounds};
use super::emit::{
    GroupWork, WorkUse, outward_physical, pair_end, play, push_clip_geometry, report_once,
};
use crate::bindings::{
    D2D_POINT_2U, D2D_RECT_F, D2D_RECT_U, D2D_SIZE_U, D2D1_BLEND_MODE,
    D2D1_COMPOSITE_MODE_SOURCE_ATOP, D2D1_COMPOSITE_MODE_SOURCE_COPY, D2D1_INTERPOLATION_MODE,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, E_POINTER, ID2D1Bitmap1, ID2D1DeviceContext,
    ID2D1DeviceContext6, ID2D1Image,
};
use crate::numerics::Aabb;
use bevy_ecs::entity::Entity;
use std::sync::atomic::AtomicBool;
use tracing::error;
use windows_core::Interface;
use windows_numerics::Matrix3x2;

/// 描き先を読めなかった段。種類ごとにプロセスで 1 度だけ記録する。
#[derive(Clone, Copy, Debug)]
enum ReadStage {
    /// 描き先が絵でない。
    Target,
    /// 作業用の絵と DC を作れない・描けない。
    Scratch,
    /// 描き先の写しに失敗した。
    Copy,
}

static READ_FAILED: [AtomicBool; 3] = [
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
];

/// 命令の範囲に、描き先を読む件（`BlendAtop` の `Draw` か、`mix` が `BlendAtop` の `PushGroup`）が在るか。
/// まとめの中身は自分の作業用の絵を読むので、入れ子のまとめは自身の `mix` だけを数える。
pub(super) fn reads_destination(commands: &[DrawCommand]) -> bool {
    let mut next = 0usize;
    while let Some(command) = commands.get(next) {
        next += 1;
        match command {
            DrawCommand::Draw(item) if matches!(item.mix_mode, MixMode::BlendAtop(_)) => {
                return true;
            }
            DrawCommand::PushGroup(group) if matches!(group.mix, MixMode::BlendAtop(_)) => {
                return true;
            }
            DrawCommand::PushGroup(_) => next = pair_end(commands, next) + 1,
            _ => {}
        }
    }
    false
}

/// 描き先を読む範囲 R（物理・整数）。`exact` は絵を物理へ写した外接矩形、`linear` は局所 → 物理の
/// 線形の部分。外向きに丸め、最近傍でなければにじみの余白を足し（範囲だけの描き直しの件の範囲と同じ）、
/// 描き先の大きさ `target` で切る。決められなければ空。
pub(super) fn read_area(
    exact: Aabb,
    linear: [f32; 4],
    interpolation: D2D1_INTERPOLATION_MODE,
    target: D2D_SIZE_U,
) -> PxRect {
    let e = exact.0;
    let surface = (target.width, target.height);
    let full = PxRect {
        left: 0,
        top: 0,
        right: i32::try_from(target.width).unwrap_or(i32::MAX),
        bottom: i32::try_from(target.height).unwrap_or(i32::MAX),
    };
    item_bounds(
        [e.left, e.top, e.right, e.bottom],
        linear,
        interpolation,
        MixMode::default(),
        &Parent::default(),
        surface,
    )
    .map_or(PxRect::default(), |r| r.intersect(full))
}

/// 絵 `image` を今の DC の変換（局所 → 物理）で、描き先の画素と `blend` で混ぜて `SOURCE_ATOP` で閉じる。
/// `exact` は絵を物理へ写した外接矩形。範囲 R が空なら描かない。描き先を読めなければ、種類ごとに
/// プロセスで 1 度 `error!` を残し、その件を `SOURCE_ATOP` で描く。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼ぶ。
pub(super) unsafe fn draw_blend_atop(
    dc: &ID2D1DeviceContext,
    image: &ID2D1Image,
    interpolation: D2D1_INTERPOLATION_MODE,
    blend: D2D1_BLEND_MODE,
    exact: Aabb,
    work: &mut GroupWork,
    entity: Entity,
) {
    let mut to_px = Matrix3x2::default();
    // SAFETY: Windows API 境界。呼び手の約束（`BeginDraw` の中）。
    unsafe { dc.GetTransform(&mut to_px) };
    let mix = |scratch: &ID2D1DeviceContext| {
        let scratch6: ID2D1DeviceContext6 = scratch.cast()?;
        // SAFETY: Windows API 境界。作業用の DC の `BeginDraw` の中で呼ぶ。
        unsafe { scratch6.BlendImage(image, blend, None, None, interpolation) };
        Ok(())
    };
    // SAFETY: 呼び手の約束（`BeginDraw` の中）。
    let read = unsafe { read_and_close(dc, to_px, interpolation, exact, work, entity, mix) };
    if let Err((stage, e)) = read {
        if report_once(&READ_FAILED[stage as usize]) {
            error!(
                entity = ?entity,
                stage = ?stage,
                error = ?e,
                hresult = format_args!("0x{:08X}", e.code().0),
                "[emit] 描き先を読めないので、この件を SOURCE_ATOP で描く"
            );
        }
        // SAFETY: Windows API 境界。呼び手の約束（`BeginDraw` の中）。
        unsafe {
            dc.SetTransform(&to_px);
            dc.DrawImage(
                image,
                None,
                None,
                interpolation,
                D2D1_COMPOSITE_MODE_SOURCE_ATOP,
            );
        }
    }
}

/// 作業用の絵へ描き先の R を写し、その上で `mix` で新規レイヤを描き、描き先の R の左上へ
/// `SOURCE_ATOP`・最近傍で閉じる。`mix` は作業用の DC（物理の画素の格子・変換は R の左上を原点に
/// した `to_px`）へ描く段で、ここを差し替えれば別の混ぜ方になる。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼ぶ。
unsafe fn read_and_close(
    dc: &ID2D1DeviceContext,
    to_px: Matrix3x2,
    interpolation: D2D1_INTERPOLATION_MODE,
    exact: Aabb,
    work: &mut GroupWork,
    entity: Entity,
    mix: impl FnOnce(&ID2D1DeviceContext) -> windows_core::Result<()>,
) -> Result<(), (ReadStage, windows_core::Error)> {
    let target = target_of(dc)?;
    // SAFETY: Windows API 境界。
    let target_size = unsafe { target.GetPixelSize() };
    let linear = [to_px.m11, to_px.m12, to_px.m21, to_px.m22];
    let area = read_area(exact, linear, interpolation, target_size);
    if area.is_empty() {
        return Ok(());
    }
    let size = D2D_SIZE_U {
        width: (area.right - area.left) as u32,
        height: (area.bottom - area.top) as u32,
    };
    let slot = work
        .take(dc, (entity, WorkUse::Copy), size)
        .map_err(stage(ReadStage::Scratch))?;
    // SAFETY: 呼び手の約束（`BeginDraw` の中）。
    unsafe { copy_area(dc, &target, area, &slot.bitmap) }.map_err(stage(ReadStage::Copy))?;
    let origin = Matrix3x2::translation(area.left as f32, area.top as f32);
    // SAFETY: Windows API 境界。控えの DC と絵は同じ装置の生きている資源で、`BeginDraw` と `EndDraw` の対の中で描く。
    unsafe {
        slot.dc.SetTarget(&slot.bitmap);
        slot.dc.BeginDraw();
        slot.dc.SetTransform(
            &(to_px * Matrix3x2::translation(-(area.left as f32), -(area.top as f32))),
        );
        let mixed = mix(&slot.dc);
        let ended = slot.dc.EndDraw(None, None);
        slot.dc.SetTarget(None);
        mixed.and(ended.ok()).map_err(stage(ReadStage::Scratch))?;
        dc.SetTransform(&origin);
        dc.DrawImage(
            &slot.bitmap,
            None,
            None,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_COMPOSITE_MODE_SOURCE_ATOP,
        );
        dc.SetTransform(&to_px);
    }
    work.put(slot);
    Ok(())
}

fn stage(stage: ReadStage) -> impl FnOnce(windows_core::Error) -> (ReadStage, windows_core::Error) {
    move |e| (stage, e)
}

fn target_of(dc: &ID2D1DeviceContext) -> Result<ID2D1Bitmap1, (ReadStage, windows_core::Error)> {
    let mut target = None;
    // SAFETY: Windows API 境界。生きている DC の的を読むだけ。
    unsafe { dc.GetTarget(&mut target) };
    target
        .ok_or_else(|| windows_core::Error::from(E_POINTER))
        .and_then(|t| t.cast())
        .map_err(stage(ReadStage::Target))
}

/// 描き先 `target` の `area` を `bitmap` の左上へ写す。
///
/// # Safety
/// 呼び手が `dc`（`target` を的に持つ）の `BeginDraw` の中で呼ぶ。
unsafe fn copy_area(
    dc: &ID2D1DeviceContext,
    target: &ID2D1Bitmap1,
    area: PxRect,
    bitmap: &ID2D1Bitmap1,
) -> windows_core::Result<()> {
    let src = D2D_RECT_U {
        left: area.left as u32,
        top: area.top as u32,
        right: area.right as u32,
        bottom: area.bottom as u32,
    };
    // `CopyFromBitmap` は描き先の DC の命令の束を流さない（WARP で測った）ので先に流す。
    // SAFETY: Windows API 境界。同じ装置の生きている 2 枚の絵。
    unsafe {
        dc.Flush(None, None).ok()?;
        bitmap
            .CopyFromBitmap(Some(&D2D_POINT_2U { x: 0, y: 0 }), target, Some(&src))
            .ok()
    }
}

/// 描き先を読む件を中に持つ層 `layer`（`PushOpacity` か `PushClipGeometry`）を、層の中身 `inner` ごと
/// 作業用の絵で描く。作業用の絵は物理の画素の格子で、矩形は層の範囲を描き先の大きさで切ったもの。
/// 不透明度の層は透明から始めて不透明度つきで重ね、図形の切り抜きの層は描き先の写しから始めて
/// 同じ図形の層の中へ `SOURCE_COPY` で戻す。描き先を読めなければ、種類ごとにプロセスで 1 度
/// `error!` を残して `false`（呼び手が層を積んで描く）。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼ぶ。
pub(super) unsafe fn draw_layer_on_scratch(
    dc: &ID2D1DeviceContext,
    dc6: Option<&ID2D1DeviceContext6>,
    root: Matrix3x2,
    layer: &DrawCommand,
    inner: &[DrawCommand],
    work: &mut GroupWork,
) -> bool {
    let (entity, world_aabb, clip) = match layer {
        DrawCommand::PushOpacity(l) => (l.entity, l.world_aabb, None),
        DrawCommand::PushClipGeometry(c) => (c.entity, c.world_aabb, Some(c)),
        _ => return false,
    };
    let bounds = outward_physical(world_aabb, root);
    // SAFETY: 呼び手の約束（`BeginDraw` の中）。
    let drawn = unsafe {
        layer_content(
            dc,
            dc6.is_some(),
            root,
            bounds,
            clip.is_some(),
            inner,
            work,
            entity,
        )
    };
    let (bitmap, area) = match drawn {
        Ok(Some(drawn)) => drawn,
        Ok(None) => return true,
        Err((stage, e)) => {
            if report_once(&READ_FAILED[stage as usize]) {
                error!(
                    entity = ?entity,
                    stage = ?stage,
                    error = ?e,
                    hresult = format_args!("0x{:08X}", e.code().0),
                    "[emit] 描き先を読めないので、層をそのまま積んで描く"
                );
            }
            return false;
        }
    };
    let origin = Matrix3x2::translation(area.left as f32, area.top as f32);
    // SAFETY: Windows API 境界。呼び手の約束（`BeginDraw` の中）。図形の層はここで対の `PopLayer` を出す。
    unsafe {
        match (layer, clip) {
            (DrawCommand::PushOpacity(l), _) => {
                dc.SetTransform(&origin);
                dc.DrawBitmap(
                    &bitmap,
                    None,
                    l.opacity,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    None,
                    None,
                );
            }
            (_, Some(clip)) => {
                push_clip_geometry(dc, clip, root);
                dc.SetTransform(&origin);
                dc.DrawImage(
                    &bitmap,
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    D2D1_COMPOSITE_MODE_SOURCE_COPY,
                );
                dc.PopLayer();
            }
            _ => {}
        }
        dc.SetTransform(&root);
    }
    true
}

/// 層の中身を、層の範囲 `bounds`（物理・整数）を描き先の大きさで切った R の作業用の絵へ描く。
/// `background` なら描き先の R の写しから、でなければ透明から始める。R が空なら `None`。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼ぶ。
#[allow(clippy::too_many_arguments)]
unsafe fn layer_content(
    dc: &ID2D1DeviceContext,
    blend: bool,
    root: Matrix3x2,
    bounds: D2D_RECT_F,
    background: bool,
    inner: &[DrawCommand],
    work: &mut GroupWork,
    entity: Entity,
) -> Result<Option<(ID2D1Bitmap1, PxRect)>, (ReadStage, windows_core::Error)> {
    let target = target_of(dc)?;
    // SAFETY: Windows API 境界。
    let target_size = unsafe { target.GetPixelSize() };
    let full = PxRect {
        left: 0,
        top: 0,
        right: i32::try_from(target_size.width).unwrap_or(i32::MAX),
        bottom: i32::try_from(target_size.height).unwrap_or(i32::MAX),
    };
    let area = PxRect {
        left: bounds.left as i32,
        top: bounds.top as i32,
        right: bounds.right as i32,
        bottom: bounds.bottom as i32,
    }
    .intersect(full);
    if area.is_empty() {
        return Ok(None);
    }
    let size = D2D_SIZE_U {
        width: (area.right - area.left) as u32,
        height: (area.bottom - area.top) as u32,
    };
    let use_ = if background {
        WorkUse::Clip
    } else {
        WorkUse::Opacity
    };
    let slot = work
        .take(dc, (entity, use_), size)
        .map_err(stage(ReadStage::Scratch))?;
    if background {
        // SAFETY: 呼び手の約束（`BeginDraw` の中）。
        unsafe { copy_area(dc, &target, area, &slot.bitmap) }.map_err(stage(ReadStage::Copy))?;
    }
    let slot_root = root * Matrix3x2::translation(-(area.left as f32), -(area.top as f32));
    let work6 = if blend { slot.dc.cast().ok() } else { None };
    // SAFETY: Windows API 境界。控えの DC と絵は同じ装置の生きている資源で、`BeginDraw` と `EndDraw` の対の中で描く。
    unsafe {
        slot.dc.SetTarget(&slot.bitmap);
        slot.dc.BeginDraw();
        if !background {
            slot.dc.Clear(None);
        }
        play(&slot.dc, work6.as_ref(), slot_root, inner, None, work);
        let ended = slot.dc.EndDraw(None, None);
        slot.dc.SetTarget(None);
        ended.ok().map_err(stage(ReadStage::Scratch))?;
    }
    let bitmap = slot.bitmap.clone();
    work.put(slot);
    Ok(Some((bitmap, area)))
}
