//! `DISSOLVE` の絵を重ねる係。点の並びを描き先の画素に固定するため、大きさの決まった作業用の絵で点を打ってから置く。

use super::emit::{GroupWork, report_once, target_bitmap};
use crate::bindings::{
    D2D_SIZE_U, D2D1_BLEND_MODE_DISSOLVE, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_INTERPOLATION_MODE,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, E_POINTER, ID2D1Bitmap1, ID2D1Device,
    ID2D1DeviceContext, ID2D1DeviceContext6, ID2D1Image,
};
use crate::ecs::graphics::color::{ComposeMode, prepare_dc};
use crate::numerics::Aabb;
use bevy_ecs::entity::Entity;
use std::ops::Range;
use std::sync::atomic::AtomicBool;
use tracing::error;
use windows_core::Interface;
use windows_numerics::Matrix3x2;

/// 格子の 1 辺（画素）。1,024 では `F16` の色が整数の位置でもにじむ（WARP で測った）。
const TILE: i32 = 256;

static DISSOLVE_FAILED: AtomicBool = AtomicBool::new(false);

/// `dots` の用途。同じ節が自分の絵とまとめを閉じる絵の両方を描くことがある。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DotUse {
    /// 節の絵。
    Item,
    /// まとめを閉じる絵。
    Sheet,
}

/// `dots` の鍵（節・用途・格子の番号）。
type DotKey = (Entity, DotUse, (i32, i32));

/// 点を打つ作業用の DC と絵の控え。
///
/// 置いた `dots` は描き先の DC の `EndDraw` まで読まれうるので、1 枚を別の格子や別の絵に使い回さない。
#[derive(Default)]
pub(super) struct DotWork {
    bench: Option<Bench>,
    dots: Vec<Dots>,
    /// 作った絵の数（使い回しの確かめ用）。
    created: u64,
}

/// 作業用の DC と、点を打つ前の絵を描く 1 枚。
#[derive(Clone)]
struct Bench {
    device: ID2D1Device,
    dc: ID2D1DeviceContext6,
    picture: ID2D1Bitmap1,
}

struct Dots {
    key: DotKey,
    bitmap: ID2D1Bitmap1,
    used: bool,
}

impl DotWork {
    pub(super) fn begin(&mut self) {
        for dots in &mut self.dots {
            dots.used = false;
        }
    }

    pub(super) fn sweep(&mut self) {
        self.dots.retain(|dots| dots.used);
        if self.dots.is_empty() {
            self.bench = None;
        }
    }

    /// `dc` と同じ装置の作業用の DC と絵。装置が替わっていれば控えを全部捨てて作り直す。
    fn bench(&mut self, dc: &ID2D1DeviceContext, mode: ComposeMode) -> windows_core::Result<Bench> {
        let mut device = None;
        // SAFETY: Windows API 境界。生きている DC から装置を取るだけ。
        unsafe { dc.GetDevice(&mut device) };
        let device = device.ok_or_else(|| windows_core::Error::from(E_POINTER))?;
        if let Some(bench) = &self.bench
            && bench.device == device
        {
            return Ok(bench.clone());
        }
        self.dots.clear();
        // SAFETY: Windows API 境界。生きている装置から DC を作るだけ。
        let work = unsafe {
            let work = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            work.SetDpi(96.0, 96.0);
            work
        };
        prepare_dc(&work, mode);
        let picture = self.tile(&work, mode)?;
        let bench = Bench {
            device,
            dc: work.cast()?,
            picture,
        };
        self.bench = Some(bench.clone());
        Ok(bench)
    }

    /// `key` の絵。1 回の再生の中で同じ鍵に描く中身はいつも同じなので、まだ読まれうる 1 枚へ描き直してもよい。
    fn dots(
        &mut self,
        dc: &ID2D1DeviceContext,
        mode: ComposeMode,
        key: DotKey,
    ) -> windows_core::Result<ID2D1Bitmap1> {
        if let Some(dots) = self.dots.iter_mut().find(|d| d.key == key) {
            dots.used = true;
            return Ok(dots.bitmap.clone());
        }
        let bitmap = self.tile(dc, mode)?;
        self.dots.push(Dots {
            key,
            bitmap: bitmap.clone(),
            used: true,
        });
        Ok(bitmap)
    }

    fn tile(
        &mut self,
        dc: &ID2D1DeviceContext,
        mode: ComposeMode,
    ) -> windows_core::Result<ID2D1Bitmap1> {
        let size = D2D_SIZE_U {
            width: TILE as u32,
            height: TILE as u32,
        };
        let bitmap = target_bitmap(dc, mode, size)?;
        self.created += 1;
        Ok(bitmap)
    }

    #[cfg(test)]
    pub(super) fn created(&self) -> u64 {
        self.created
    }

    /// DC も絵も持っていないか。
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.bench.is_none() && self.dots.is_empty()
    }
}

/// 世界の (0, 0) が描き先のどの画素に在るか（`DISSOLVE` の点を数え始める所）。
///
/// 四捨五入は 0.5 の値を負の側で逆へ丸め、1 枚の左上の整数の動きに付いて来ないので切り捨てる。足す 1/256 は
/// 行列の誤差で整数をわずかに下回った値を戻す幅。決められない値は (0, 0)。
pub(super) fn dot_origin(root: Matrix3x2) -> (f32, f32) {
    let (x, y) = (root.m31, root.m32);
    if x.abs() < 65_536.0 && y.abs() < 65_536.0 {
        ((x + 1.0 / 256.0).floor(), (y + 1.0 / 256.0).floor())
    } else {
        (0.0, 0.0)
    }
}

/// 描き先の 1 軸（大きさ `size`）で、絵の `low`〜`high` を `bleed` だけ広げた所に掛かる格子の番号。`origin` から
/// 数え、負にもなる。有限でない端は描き先の端とみなす。
pub(super) fn tile_range(low: f32, high: f32, bleed: f32, size: u32, origin: f32) -> Range<i32> {
    let size = size as f32;
    let first = (low - bleed).floor().max(0.0).min(size) as i32;
    let end = (high + bleed).ceil().min(size).max(0.0) as i32;
    if first >= end {
        return 0..0;
    }
    let origin = origin as i32;
    (first - origin).div_euclid(TILE)..(end - 1 - origin).div_euclid(TILE) + 1
}

/// 絵 `image` を今の DC の変換で `DISSOLVE` で重ねる。点は `origin` の画素から数える。
/// `exact` は描き先での絵の外接矩形。戻るとき DC の変換は呼ぶ前と同じ。
///
/// D2D の `DISSOLVE` は、描き先の見えている範囲が変わると点の並びが別の物になる。このため、いつも同じ大きさの
/// 作業用の絵の全面で点を打ち、その答えを整数の平行移動で置く。作業用の絵を使えなければ、プロセスで 1 度
/// `error!` を残し、描き先へ直に `DISSOLVE` で描く（点の並びだけがずれる）。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼ぶ。`dc6` は `dc` と同じ DC。
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw_dissolve(
    dc: &ID2D1DeviceContext,
    dc6: &ID2D1DeviceContext6,
    image: &ID2D1Image,
    interpolation: D2D1_INTERPOLATION_MODE,
    origin: (f32, f32),
    exact: Aabb,
    key: (Entity, DotUse),
    work: &mut GroupWork,
) {
    let mut to_px = Matrix3x2::default();
    // SAFETY: Windows API 境界。呼び手の約束（`BeginDraw` の中）。
    unsafe { dc.GetTransform(&mut to_px) };
    match dot_tiles(dc, image, interpolation, to_px, origin, exact, key, work) {
        // SAFETY: Windows API 境界。呼び手の約束（`BeginDraw` の中）。絵は `EndDraw` を済ませた的。
        Ok(tiles) => unsafe {
            for (dots, (x, y)) in &tiles {
                dc.SetTransform(&Matrix3x2::translation(*x, *y));
                dc.DrawImage(
                    dots,
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
            dc.SetTransform(&to_px);
        },
        Err(e) => {
            work.dots = DotWork::default();
            if report_once(&DISSOLVE_FAILED) {
                error!(
                    entity = ?key.0,
                    error = ?e,
                    hresult = format_args!("0x{:08X}", e.code().0),
                    "[emit] 点を打つ作業用の絵を使えないので、描き先へ直に DISSOLVE で描く"
                );
            }
            // SAFETY: Windows API 境界。呼び手の約束（`BeginDraw` の中）。
            unsafe {
                dc.SetTransform(&to_px);
                dc6.BlendImage(image, D2D1_BLEND_MODE_DISSOLVE, None, None, interpolation);
            }
        }
    }
}

/// 絵が掛かる格子ごとに点だけの絵を描き、描き先での左上と組にして返す。`dc` には何も描かない。
#[allow(clippy::too_many_arguments)]
fn dot_tiles(
    dc: &ID2D1DeviceContext,
    image: &ID2D1Image,
    interpolation: D2D1_INTERPOLATION_MODE,
    to_px: Matrix3x2,
    origin: (f32, f32),
    exact: Aabb,
    (entity, use_): (Entity, DotUse),
    work: &mut GroupWork,
) -> windows_core::Result<Vec<(ID2D1Bitmap1, (f32, f32))>> {
    let mut target = None;
    // SAFETY: Windows API 境界。生きている DC の的を読むだけ。
    unsafe { dc.GetTarget(&mut target) };
    let target: ID2D1Bitmap1 = target
        .ok_or_else(|| windows_core::Error::from(E_POINTER))?
        .cast()?;
    // SAFETY: Windows API 境界。
    let size = unsafe { target.GetPixelSize() };
    // 補間のにじみは元の絵の画素の幅で広がるので、拡大した絵では倍率だけ広い（描き直しの範囲と同じ幅）。
    let scale = f32::hypot(to_px.m11, to_px.m21).max(f32::hypot(to_px.m12, to_px.m22));
    let bleed = 2.0 * scale.max(1.0);
    let columns = tile_range(exact.left(), exact.right(), bleed, size.width, origin.0);
    let rows = tile_range(exact.top(), exact.bottom(), bleed, size.height, origin.1);
    let mut tiles = Vec::new();
    if columns.is_empty() || rows.is_empty() {
        return Ok(tiles);
    }
    let bench = work.dots.bench(dc, work.mode)?;
    for j in rows {
        for i in columns.clone() {
            let dots = work
                .dots
                .dots(&bench.dc, work.mode, (entity, use_, (i, j)))?;
            let (x, y) = (origin.0 + (i * TILE) as f32, origin.1 + (j * TILE) as f32);
            // SAFETY: Windows API 境界。作業用の DC と 2 枚の絵は同じ装置の生きている資源で、`BeginDraw` と
            // `EndDraw` の対の中で描く。
            unsafe {
                bench.dc.SetTarget(&bench.picture);
                bench.dc.BeginDraw();
                bench.dc.Clear(None);
                bench
                    .dc
                    .SetTransform(&(to_px * Matrix3x2::translation(-x, -y)));
                bench.dc.DrawImage(
                    image,
                    None,
                    None,
                    interpolation,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
                bench.dc.EndDraw(None, None).ok()?;

                bench.dc.SetTarget(&dots);
                bench.dc.BeginDraw();
                bench.dc.Clear(None);
                bench.dc.SetTransform(&Matrix3x2::identity());
                bench.dc.BlendImage(
                    &bench.picture,
                    D2D1_BLEND_MODE_DISSOLVE,
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                );
                bench.dc.EndDraw(None, None).ok()?;
                bench.dc.SetTarget(None);
            }
            tiles.push((dots, (x, y)));
        }
    }
    Ok(tiles)
}
