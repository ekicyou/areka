//! 読み戻しの公開の口。使い手が描画面の持ち主の実体と座標で、最後に
//! 合成し終えた入れ物の画素を読む。係を持たず（呼ばれたときだけ読む）、閾値を持たない。

use super::color::{ComposeMode, intermediate_format, pixel_bytes, prepare_dc, rows_to_bgra8};
use super::composite::{SurfaceComposite, create_bitmap};
use super::core::is_device_lost;
use super::systems::format_entity_name;
use super::{AutoPromotion, GraphicsCore, Phase, PlacementKind, SurfaceGraphics, SurfacePlacement};
use crate::bindings::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_PIXEL_FORMAT, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ, D3D11_MAP_FLAG_DO_NOT_WAIT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING, DXGI_ERROR_WAS_STILL_DRAWING, DXGI_FORMAT, DXGI_SAMPLE_DESC, E_UNEXPECTED,
    ID2D1Device, ID2D1Image, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, IDXGISurface,
    POINT,
};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;
use tracing::error;
use windows_core::Interface;
use windows_numerics::Vector2;

#[cfg(test)]
#[path = "readback_pending_tests.rs"]
mod pending_tests;

#[cfg(test)]
#[path = "readback_f16_tests.rs"]
mod readback_f16_tests;

/// 1 画素の答え。透明の画素 `Pixel([0, 0, 0, 0])` と「画素なし」「読めない」を区別できる。
///
/// 閾値を持たない（当たりかどうかは使い手が値で決める）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelRead {
    /// α 掛け済みの 8 ビット BGRA。
    Pixel([u8; 4]),
    /// 座標が描画面の外（GPU から読まない）。
    Outside,
    /// 描画面が無い・まだ合成されていない・装置が無いか失われた・GPU の呼び出しが失敗した。
    /// 前の値や透明に化かさない。
    Unreadable,
}

/// 画面に出ている 1 画素の α の答え（[`surface_alpha_at`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaRead {
    /// 8 ビットの α。
    Alpha(u8),
    /// 座標が描画面の外。
    Outside,
    /// [`PixelRead::Unreadable`] と同じ場合（自動で上げた子孫の入れ物が読めないときも）。
    Unreadable,
}

/// 描画面の持ち主の物理ピクセル (x, y) で、画面に出ている α（入れ物と、その下の自動の持ち主の入れ物を重ねた値）。
///
/// [`SurfaceReadback::read_pixel`] と同じ判定の順で入れ物から 1 画素をその場で読み、同じ座標・同じ世代は
/// 控えが答える。自動で上げた子孫（上げた形の相）の入れ物も、その原点から読んで `1-(1-a)(1-b)` で重ねる
/// （上げられる部分木は `SOURCE_OVER` だけ）。手動の持ち主の下は見ない。
pub fn surface_alpha_at(world: &World, owner: Entity, x: u32, y: u32) -> AlphaRead {
    let Some(core) = world
        .get_resource::<GraphicsCore>()
        .filter(|c| c.is_valid())
    else {
        return AlphaRead::Unreadable;
    };
    alpha_in(world, core, owner, x, y)
}

fn alpha_in(world: &World, core: &GraphicsCore, owner: Entity, x: u32, y: u32) -> AlphaRead {
    let Some(surface) = world.get::<SurfaceGraphics>(owner).filter(|s| s.is_valid()) else {
        return AlphaRead::Unreadable;
    };
    let mut alpha = match pixel_in(surface.size, surface.composite(), x, y) {
        Ok(PixelRead::Pixel(p)) => p[3],
        Ok(PixelRead::Outside) => return AlphaRead::Outside,
        Ok(PixelRead::Unreadable) => return AlphaRead::Unreadable,
        Err(err) => {
            report(core, owner, world.get::<Name>(owner), &err);
            return AlphaRead::Unreadable;
        }
    };
    let mut stack: Vec<Entity> = children(world, owner).collect();
    while let Some(entity) = stack.pop() {
        let Some(placement) = world.get::<SurfacePlacement>(entity) else {
            if !world
                .get::<SurfaceGraphics>(entity)
                .is_some_and(|s| s.is_valid())
            {
                stack.extend(children(world, entity));
            }
            continue;
        };
        let PlacementKind::Auto { origin_px, .. } = placement.0 else {
            continue;
        };
        if !world
            .get::<AutoPromotion>(entity)
            .is_some_and(|p| p.rule.phase() == Phase::Active)
        {
            continue;
        }
        let (Ok(cx), Ok(cy)) = (
            u32::try_from(i64::from(x) - i64::from(origin_px.0)),
            u32::try_from(i64::from(y) - i64::from(origin_px.1)),
        ) else {
            continue;
        };
        match alpha_in(world, core, entity, cx, cy) {
            AlphaRead::Alpha(a) => alpha = over(alpha, a),
            AlphaRead::Outside => {}
            AlphaRead::Unreadable => return AlphaRead::Unreadable,
        }
    }
    AlphaRead::Alpha(alpha)
}

fn children(world: &World, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
    world
        .get::<Children>(entity)
        .into_iter()
        .flat_map(|c| c.iter())
}

/// `1-(1-a)(1-b)` を 8 ビットで（四捨五入）。
pub(crate) fn over(a: u8, b: u8) -> u8 {
    let rest = (255 - u32::from(a)) * (255 - u32::from(b));
    (255 - (rest + 127) / 255) as u8
}

/// 全体の答え。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceImage {
    /// 1 行＝幅×4 バイトに詰めた α 掛け済みの BGRA（左上から行の順）。
    Pixels {
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    },
    /// `PixelRead::Unreadable` と同じ場合。
    Unreadable,
}

/// 描画面の持ち主（`SurfaceGraphics` を持つ実体）と座標で、最後に合成し終えた画素を読む ECS の口。
///
/// 読み戻しの決め:
/// - 読むのは最後に合成し終えた入れ物で、前のフレームの値を使い回さない。呼び出しの中で
///   同期して読み、GPU が合成を終えるまで待つ。
/// - 座標は描画面の物理ピクセル（左上が (0, 0)）で、WUC の atlas の offset を含まない。
///   描画面の大きさの外は `Outside`（GPU から読まない）。
/// - 同じ座標で合成し直していなければ GPU から読まない。
/// - 装置が無いか無効・描画面が無い・まだ合成されていない（大きさが変わって作り直す前も）は
///   `Unreadable`。判定の順は 装置 → 描画面 → 座標 → 入れ物。
/// - GPU の失敗は、装置の失いなら記録せず（立ち直りの道が 1 度だけ記録する）、そうでなければ
///   `error!`（実体・HRESULT）を残して `Unreadable`。
/// - 読むのは入れ物と読み戻しの写し先だけで、共有の DC に触らない。
#[derive(SystemParam)]
pub struct SurfaceReadback<'w, 's> {
    surfaces: Query<'w, 's, (&'static SurfaceGraphics, Option<&'static Name>)>,
    core: Option<Res<'w, GraphicsCore>>,
}

impl SurfaceReadback<'_, '_> {
    /// 1 画素を読む（座標は描画面の物理ピクセル）。
    pub fn read_pixel(&self, surface_owner: Entity, x: u32, y: u32) -> PixelRead {
        let Some((core, surface, name)) = self.target(surface_owner) else {
            return PixelRead::Unreadable;
        };
        pixel_in(surface.size, surface.composite(), x, y).unwrap_or_else(|err| {
            report(core, surface_owner, name, &err);
            PixelRead::Unreadable
        })
    }

    /// 全体を読む（`read_pixel` と同じ順で、座標の確かめと控えが無い）。
    pub fn read_all(&self, surface_owner: Entity) -> SurfaceImage {
        let Some((core, surface, name)) = self.target(surface_owner) else {
            return SurfaceImage::Unreadable;
        };
        let Some(device) = core.d2d_device() else {
            return SurfaceImage::Unreadable;
        };
        image_in(surface.size, surface.composite(), device.get()).unwrap_or_else(|err| {
            report(core, surface_owner, name, &err);
            SurfaceImage::Unreadable
        })
    }

    /// 有効な装置と、描画面を持つ部品。どちらかが無ければ `None`。
    fn target(&self, owner: Entity) -> Option<(&GraphicsCore, &SurfaceGraphics, Option<&Name>)> {
        let core = self.core.as_deref().filter(|c| c.is_valid())?;
        let (surface, name) = self.surfaces.get(owner).ok()?;
        surface.is_valid().then_some((core, surface, name))
    }
}

/// 描画面の大きさで合成し終えた入れ物（世代 1 以上）。
fn composed(size: (u32, u32), composite: Option<&SurfaceComposite>) -> Option<&SurfaceComposite> {
    composite.filter(|c| c.generation() > 0 && c.size() == size)
}

/// 座標 → 入れ物の順の判定（装置と描画面は呼び手が確かめ済み）。GPU の失敗は `Err`。
pub(crate) fn pixel_in(
    size: (u32, u32),
    composite: Option<&SurfaceComposite>,
    x: u32,
    y: u32,
) -> windows_core::Result<PixelRead> {
    if x >= size.0 || y >= size.1 {
        return Ok(PixelRead::Outside);
    }
    match composed(size, composite) {
        Some(c) => c.read_pixel(x, y).map(PixelRead::Pixel),
        None => Ok(PixelRead::Unreadable),
    }
}

/// 入れ物の判定と全体の読み（写し先は `device` の新しい DC で作る）。GPU の失敗は `Err`。
pub(crate) fn image_in(
    size: (u32, u32),
    composite: Option<&SurfaceComposite>,
    device: &ID2D1Device,
) -> windows_core::Result<SurfaceImage> {
    let Some(c) = composed(size, composite) else {
        return Ok(SurfaceImage::Unreadable);
    };
    Ok(SurfaceImage::Pixels {
        width: size.0,
        height: size.1,
        bytes: c.read_all(device)?,
    })
}

/// GPU の失敗の記録（装置の失いは記録しない）。
fn report(core: &GraphicsCore, entity: Entity, name: Option<&Name>, err: &windows_core::Error) {
    if core.is_lost_failure(err) {
        return;
    }
    error!(
        entity = %format_entity_name(entity, name),
        error = ?err,
        hresult = format_args!("0x{:08X}", err.code().0),
        "[readback] read failed"
    );
}

/// 待たない全体の読み戻しの札（[`enqueue_surface_read`] が積んだ写し先と D3D11 の即時の文脈を持つ）。
///
/// 作った UI スレッドで使う。`Map` を開いたまま持たないので、落としても後始末は要らない。
pub struct PendingSurfaceRead {
    staging: ID3D11Texture2D,
    context: ID3D11DeviceContext,
    device: ID3D11Device,
    size: (u32, u32),
    mode: ComposeMode,
    entity: String,
}

/// 描画面の持ち主の入れ物と、上げた形の相の自動の持ち主の子孫の入れ物を 1 枚に重ねて写す仕事を積む（待たない）。
///
/// 答えは積んだ時点で最後に合成し終えた画素。装置が無いか無効・描画面が無い・まだ合成していない
/// （上げた子孫も）は `Ok(None)`。子孫の辿り方は [`surface_alpha_at`] と同じ（手動の持ち主の下は見ない）。
/// GPU の失敗は、装置の失いなら記録せず、そうでなければ `error!` を 1 行残して `Err`。共有の DC に触らない。
pub fn enqueue_surface_read(
    world: &World,
    owner: Entity,
) -> windows_core::Result<Option<PendingSurfaceRead>> {
    let Some(core) = world
        .get_resource::<GraphicsCore>()
        .filter(|c| c.is_valid())
    else {
        return Ok(None);
    };
    let (Some(d3d), Some(d2d)) = (core.d3d(), core.d2d_device()) else {
        return Ok(None);
    };
    let Some(surface) = world.get::<SurfaceGraphics>(owner).filter(|s| s.is_valid()) else {
        return Ok(None);
    };
    let Some(base) = composed(surface.size, surface.composite()) else {
        return Ok(None);
    };
    let mut layers = Vec::new();
    if !promoted_layers(world, owner, (0, 0), &mut layers) {
        return Ok(None);
    }
    let name = world.get::<Name>(owner);
    enqueue_in(
        d3d.get(),
        d2d.get(),
        surface.size,
        base,
        &layers,
        owner,
        name,
    )
    .inspect_err(|err| report(core, owner, name, err))
    .map(Some)
}

/// `entity` の下の上げた形の相の自動の持ち主の入れ物を、持ち主の原点からの位置と共に前順で集める。
/// 合成していない子孫があれば false。
fn promoted_layers<'w>(
    world: &'w World,
    entity: Entity,
    offset: (i32, i32),
    out: &mut Vec<(&'w SurfaceComposite, (i32, i32))>,
) -> bool {
    for child in children(world, entity) {
        let Some(placement) = world.get::<SurfacePlacement>(child) else {
            if !world
                .get::<SurfaceGraphics>(child)
                .is_some_and(|s| s.is_valid())
                && !promoted_layers(world, child, offset, out)
            {
                return false;
            }
            continue;
        };
        let PlacementKind::Auto { origin_px, .. } = placement.0 else {
            continue;
        };
        if !world
            .get::<AutoPromotion>(child)
            .is_some_and(|p| p.rule.phase() == Phase::Active)
        {
            continue;
        }
        let Some(comp) = world
            .get::<SurfaceGraphics>(child)
            .filter(|s| s.is_valid())
            .and_then(|s| composed(s.size, s.composite()))
        else {
            return false;
        };
        let at = (offset.0 + origin_px.0, offset.1 + origin_px.1);
        out.push((comp, at));
        if !promoted_layers(world, child, at, out) {
            return false;
        }
    }
    true
}

fn enqueue_in(
    d3d: &ID3D11Device,
    d2d: &ID2D1Device,
    size: (u32, u32),
    base: &SurfaceComposite,
    layers: &[(&SurfaceComposite, (i32, i32))],
    owner: Entity,
    name: Option<&Name>,
) -> windows_core::Result<PendingSurfaceRead> {
    let mode = base.tone().mode;
    let format = intermediate_format(mode);
    let target_tex = texture(
        d3d,
        format,
        size,
        D3D11_USAGE_DEFAULT,
        (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE) as u32,
        0,
    )?;
    let staging = texture(
        d3d,
        format,
        size,
        D3D11_USAGE_STAGING,
        0,
        D3D11_CPU_ACCESS_READ as u32,
    )?;
    // SAFETY: Windows API 境界。新しい DC と写し先だけを使い、入れ物は読むだけ。
    unsafe {
        let dc = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        prepare_dc(&dc, mode);
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let target =
            dc.CreateBitmapFromDxgiSurface(&target_tex.cast::<IDXGISurface>()?, Some(&props))?;
        // draw_intermediate は的を透明に塗るので、子孫は一時の的へ写してから重ねる。
        let mut temps = Vec::with_capacity(layers.len());
        for (comp, at) in layers {
            let temp = create_bitmap(&dc, comp.size(), format, D2D1_BITMAP_OPTIONS_TARGET)?;
            dc.SetTarget(&temp);
            dc.BeginDraw();
            comp.draw_intermediate(&dc, POINT::default());
            dc.EndDraw(None, None).ok()?;
            temps.push((temp, *at));
        }
        dc.SetTarget(&target);
        dc.BeginDraw();
        base.draw_intermediate(&dc, POINT::default());
        for (temp, (x, y)) in &temps {
            dc.DrawImage(
                temp,
                Some(&Vector2 {
                    x: *x as f32,
                    y: *y as f32,
                }),
                None,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
        }
        dc.EndDraw(None, None).ok()?;
        dc.SetTarget(None::<&ID2D1Image>);
        let mut context = None;
        d3d.GetImmediateContext(&mut context);
        let context = context.ok_or_else(|| windows_core::Error::from_hresult(E_UNEXPECTED))?;
        context.CopyResource(&staging, &target_tex);
        context.Flush();
        Ok(PendingSurfaceRead {
            staging,
            context,
            device: d3d.clone(),
            size,
            mode,
            entity: format_entity_name(owner, name),
        })
    }
}

fn texture(
    d3d: &ID3D11Device,
    format: DXGI_FORMAT,
    (width, height): (u32, u32),
    usage: D3D11_USAGE,
    bind: u32,
    cpu: u32,
) -> windows_core::Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: usage,
        BindFlags: bind,
        CPUAccessFlags: cpu,
        MiscFlags: 0,
    };
    let mut tex = None;
    // SAFETY: Windows API 境界。初期の画素は渡さない。
    unsafe { d3d.CreateTexture2D(&desc, None, Some(&mut tex)).ok()? };
    tex.ok_or_else(|| E_UNEXPECTED.into())
}

impl PendingSurfaceRead {
    /// 写し先の大きさ（積んだ時点の描画面の物理ピクセル）。
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// 待たずに覗く（`Map(READ, DO_NOT_WAIT)`）。GPU がまだ写していなければ `Ok(None)`。
    /// 読めたら 1 行＝幅×4 バイトに詰めた α 掛け済みの BGRA。
    pub fn try_finish(&self) -> windows_core::Result<Option<Vec<u8>>> {
        match self.map(D3D11_MAP_FLAG_DO_NOT_WAIT as u32) {
            Err(err) if err.code() == DXGI_ERROR_WAS_STILL_DRAWING => Ok(None),
            other => other.map(Some),
        }
    }

    /// 待って読む（`Map(READ)`）。
    pub fn finish(&self) -> windows_core::Result<Vec<u8>> {
        self.map(0)
    }

    fn map(&self, flags: u32) -> windows_core::Result<Vec<u8>> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: Windows API 境界。写し先は積んだときに作った STAGING の面。
        let opened = unsafe {
            self.context
                .Map(&self.staging, 0, D3D11_MAP_READ, flags, Some(&mut mapped))
                .ok()
        };
        if let Err(err) = opened {
            if err.code() != DXGI_ERROR_WAS_STILL_DRAWING {
                self.report(&err);
            }
            return Err(err);
        }
        let (width, height) = self.size;
        let row = width as usize * pixel_bytes(self.mode);
        let pitch = mapped.RowPitch as usize;
        let bytes = (pitch >= row).then(|| {
            let len = match height as usize {
                0 => 0,
                h => (h - 1) * pitch + row,
            };
            // SAFETY: 開いた写像は `RowPitch` 刻みの `height` 行で、`RowPitch >= row`。
            let rows = unsafe { std::slice::from_raw_parts(mapped.pData as *const u8, len) };
            rows_to_bgra8(rows, mapped.RowPitch, self.size, self.mode)
        });
        // SAFETY: 直前の Map が成功した写し先を閉じる。
        unsafe { self.context.Unmap(&self.staging, 0) };
        bytes.ok_or_else(|| {
            let err = windows_core::Error::from(E_UNEXPECTED);
            self.report(&err);
            err
        })
    }

    fn report(&self, err: &windows_core::Error) {
        // SAFETY: Windows API 境界。
        let removed = match unsafe { self.device.GetDeviceRemovedReason() }.ok() {
            Ok(()) => windows_core::HRESULT(0),
            Err(e) => e.code(),
        };
        if is_device_lost(err.code(), removed) {
            return;
        }
        error!(
            entity = %self.entity,
            error = ?err,
            hresult = format_args!("0x{:08X}", err.code().0),
            "[readback] read failed"
        );
    }
}
