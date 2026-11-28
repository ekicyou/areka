//! 描き先の画素を読む描き方（描き先の写しの上で混ぜ、`SOURCE_ATOP` で閉じる）。

use super::super::MixMode;
use super::diff::{Parent, PxRect, item_bounds};
use super::emit::{GroupWork, WorkUse, report_once};
use crate::numerics::Aabb;
use bevy_ecs::entity::Entity;
use std::sync::atomic::AtomicBool;
use tracing::error;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::core::Interface;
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
    mix: impl FnOnce(&ID2D1DeviceContext) -> windows::core::Result<()>,
) -> Result<(), (ReadStage, windows::core::Error)> {
    let stage = |stage| move |e| (stage, e);
    // SAFETY: Windows API 境界。生きている DC の的を読むだけ。
    let target: ID2D1Bitmap1 = unsafe { dc.GetTarget() }
        .and_then(|t| t.cast())
        .map_err(stage(ReadStage::Target))?;
    // SAFETY: Windows API 境界。
    let target_size = unsafe { target.GetPixelSize() };
    let linear = [to_px.M11, to_px.M12, to_px.M21, to_px.M22];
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
    let src = D2D_RECT_U {
        left: area.left as u32,
        top: area.top as u32,
        right: area.right as u32,
        bottom: area.bottom as u32,
    };
    // `CopyFromBitmap` は描き先の DC の命令の束を流さない（WARP で測った）ので先に流す。
    // SAFETY: Windows API 境界。同じ装置の生きている 2 枚の絵。
    unsafe {
        dc.Flush(None, None).and_then(|()| {
            slot.bitmap
                .CopyFromBitmap(Some(&D2D_POINT_2U { x: 0, y: 0 }), &target, Some(&src))
        })
    }
    .map_err(stage(ReadStage::Copy))?;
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
        mixed.and(ended).map_err(stage(ReadStage::Scratch))?;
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
