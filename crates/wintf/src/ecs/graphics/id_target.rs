//! 画面に出ない ID の描き先。形の列を不透明の ID の色で上書きして塗る。

use super::GraphicsCore;
use super::composite::create_bitmap;
use crate::bindings::*;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tracing::error;
use windows_core::{Error, IUnknown, Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

/// ID の上限（24 ビット）。0 は「ID なし」。
pub const MAX_ID: u32 = 0x00FF_FFFF;

const MAX_SIDE: u32 = 16_384;

/// 画素ごとに「立っている／いない」だけを持つ絵。
#[derive(Clone, PartialEq, Eq)]
pub struct IdMask {
    width: u32,
    height: u32,
    /// 行の順の 0 か 255。
    alpha: Vec<u8>,
}

impl IdMask {
    /// 一辺は 1〜16,384。外れたら `None`。
    pub fn new(width: u32, height: u32, is_set: impl Fn(u32, u32) -> bool) -> Option<Self> {
        let side = 1..=MAX_SIDE;
        if !side.contains(&width) || !side.contains(&height) {
            return None;
        }
        let is_set = &is_set;
        let alpha = (0..height)
            .flat_map(|y| (0..width).map(move |x| if is_set(x, y) { 255 } else { 0 }))
            .collect();
        Some(Self {
            width,
            height,
            alpha,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }
}

impl std::fmt::Debug for IdMask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IdMask")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

/// 形。座標は描き先の画素の単位（左上が (0, 0)）。
#[derive(Clone, Debug, PartialEq)]
pub enum IdForm {
    Rect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    },
    Ellipse {
        center: (f32, f32),
        radius: (f32, f32),
    },
    /// 書いた順の頂点。最後の頂点から最初の頂点へ閉じ、巻き数が 0 でない所を塗る。
    Polygon(Vec<(f32, f32)>),
    /// マスクの左上を (left, top) に置く。立っている画素にだけ ID を置く。
    Mask {
        mask: Arc<IdMask>,
        left: i32,
        top: i32,
    },
    /// マスクの全体を (left, top)〜(right, bottom) へ最近傍で広げ・縮めて置く。左 > 右は左右に、上 > 下は上下に
    /// 裏返す。幅か高さが 0 なら何も塗らない。
    FittedMask {
        mask: Arc<IdMask>,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    },
}

/// ID（1〜`MAX_ID`）と形の組。
#[derive(Clone, Debug, PartialEq)]
pub struct IdShape {
    pub id: NonZeroU32,
    pub form: IdForm,
}

/// 1 点の答え。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdRead {
    Id(NonZeroU32),
    /// 塗られていない画素（ID なし）。
    Empty,
    /// 座標が描き先の外（画素なし）。
    Outside,
    /// まだ塗っていない・装置が無いか失われた・塗りか読みが失敗した。
    Unreadable,
}

/// 画面に出ない ID の描き先（`B8G8R8A8_UNORM`・α 掛け済み・96 DPI）。描画面には結び付かない。
///
/// ID は不透明の色（B＝下位 8 ビット・G＝中位・R＝上位・A＝255）で塗り、塗っていない画素は透明のまま。
/// 装置が作り直されたら、使い手が新しい描き先を作って塗り直す。
pub struct IdTarget {
    bitmap: ID2D1Bitmap1,
    size: (u32, u32),
    generation: u64,
    /// 写し・Map・Unmap・控えの更新を錠を持ったまま行う（2 つの読みが写し先を取り合わない）。
    pixel: Mutex<PixelReadState>,
    gpu_reads: AtomicU64,
}

/// 1 画素の読み戻しの写し先と、この世代の控え（塗るたびに空にする）。
struct PixelReadState {
    /// 1×1 の `CPU_READ | CANNOT_DRAW` の写し先。
    staging: ID2D1Bitmap1,
    last: Option<(u32, u32, IdRead)>,
    failed: bool,
}

// SAFETY: IdTarget は D2D の絵（描き先と 1×1 の写し先）を持つ。
// 作る: UI スレッド（areka-emo-present の `PresentTarget::paint_hit` が `IdTarget::new` で作る。持ち主の `EmoPresenter` は
// NonSend で UI スレッドを出ない）。使う: 同じ UI スレッドだけ（`paint_hit` の塗りと、`EmoPresenter` の当たり判定の `read`）。
// 捨てる: UI スレッド（塗り直しで入れ替えるか、装置の作り直しで `hit_picture` ごと捨てるか、`EmoPresenter` と一緒に落ちる）。
// 健全な理由: 絵は MULTI_THREADED の工場の系列（`GraphicsCore` の装置）の資源で、D2D が工場の中で呼び出しを直列化する。
// 写し先と控えは `Mutex` の中に置き、世代は `&mut self` で、読んだ回数は原子の値でだけ変わる。
unsafe impl Send for IdTarget {}
// SAFETY: 共有の参照 `&IdTarget` を持つのは UI スレッドの `EmoPresenter` だけ（NonSend）で、工場の直列化と `Mutex` が同時の読みも安全にする。
unsafe impl Sync for IdTarget {}

impl std::fmt::Debug for IdTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IdTarget")
            .field("size", &self.size)
            .field("generation", &self.generation)
            .finish()
    }
}

/// マスクの GPU の絵の控え。同じ `IdMask`（同じ `Arc` の実体）は 1 度だけ GPU へ載せる。
/// 装置に結びつくので、装置が作り直されたら使い手が捨てる（新しく作り直す）。
#[derive(Default)]
pub struct IdMaskPictures {
    /// `Arc` の実体の番地 → 実体（握って番地を生かす）と GPU の絵。
    pictures: HashMap<usize, (Arc<IdMask>, ID2D1Bitmap1)>,
    device: Option<IUnknown>,
    created: u64,
}

// SAFETY: IdMaskPictures は D2D の絵（`ID2D1Bitmap1`）と装置の `IUnknown` を持つ。
// 作る: UI スレッド（areka-emo-present の `HitMasks` が持ち、`HitMasks` は NonSend の `EmoPresenter` の中で UI スレッドを出ない）。
// 使う: 同じ UI スレッドだけ（`PresentTarget::paint_hit` が `IdTarget::paint` へ渡して絵を載せる）。捨てる: UI スレッド
// （装置の作り直しで `discard_pictures` が入れ替えるか、`EmoPresenter` と一緒に落ちる）。
// 健全な理由: 絵は `IdTarget` と同じ MULTI_THREADED の工場の系列の資源で、D2D が工場の中で呼び出しを直列化する。中身が変わるのは
// `&mut self` のときだけ。
unsafe impl Send for IdMaskPictures {}
// SAFETY: 共有の参照 `&IdMaskPictures` を持つのは UI スレッドの `EmoPresenter` だけ（NonSend）で、`&self` からは中身が変わらない。
unsafe impl Sync for IdMaskPictures {}

impl std::fmt::Debug for IdMaskPictures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IdMaskPictures")
            .field("len", &self.len())
            .field("created", &self.created)
            .finish()
    }
}

impl IdMaskPictures {
    pub fn new() -> Self {
        Self::default()
    }

    /// 覚えている絵の数。
    pub fn len(&self) -> usize {
        self.pictures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    /// GPU の絵を作った回数の累計。
    pub fn created(&self) -> u64 {
        self.created
    }

    /// 列のマスクのうち、まだ載せていないものを `dc` の装置へ載せる。
    fn prepare(&mut self, dc: &ID2D1DeviceContext, shapes: &[IdShape]) -> Result<()> {
        let mut device = None;
        // SAFETY: Windows API 境界。出の先は生きている `Option<ID2D1Device>` 1 つ。
        unsafe { dc.GetDevice(&mut device) };
        // 同じ装置かを比べるので、Deref でなく QueryInterface(IUnknown) で COM の同一性の参照を取る。
        let device: IUnknown = device
            .ok_or_else(|| Error::from_hresult(E_POINTER))?
            .cast()?;
        match &self.device {
            Some(held) if *held != device => {
                return Err(Error::new(
                    D2DERR_WRONG_RESOURCE_DOMAIN,
                    "id mask pictures belong to another device",
                ));
            }
            Some(_) => {}
            None => self.device = Some(device),
        }
        for shape in shapes {
            let (IdForm::Mask { mask, .. } | IdForm::FittedMask { mask, .. }) = &shape.form else {
                continue;
            };
            let key = Arc::as_ptr(mask) as usize;
            if self.pictures.contains_key(&key) {
                continue;
            }
            let picture = upload(dc, mask)?;
            self.created += 1;
            self.pictures.insert(key, (Arc::clone(mask), picture));
        }
        Ok(())
    }

    fn get(&self, mask: &Arc<IdMask>) -> Option<&ID2D1Bitmap1> {
        self.pictures
            .get(&(Arc::as_ptr(mask) as usize))
            .map(|(_, picture)| picture)
    }
}

fn upload(dc: &ID2D1DeviceContext, mask: &IdMask) -> Result<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: ManuallyDrop::new(None),
    };
    // SAFETY: Windows API 境界。`alpha` は `width * height` バイトで、行の幅は `width` バイト。
    unsafe {
        dc.CreateBitmap(
            D2D_SIZE_U {
                width: mask.width,
                height: mask.height,
            },
            Some(mask.alpha.as_ptr().cast()),
            mask.width,
            &props,
        )
    }
}

impl IdTarget {
    /// 一辺 1〜16,384 の描き先を `core` の装置で作る。装置が無ければ `D2DERR_RECREATE_TARGET`。
    pub fn new(core: &GraphicsCore, size: (u32, u32)) -> Result<Self> {
        let dc = core.device_context().ok_or_else(no_device)?;
        Self::with_dc(dc.get(), size).inspect_err(|err| report(core, "create", err))
    }

    pub(crate) fn with_dc(dc: &ID2D1DeviceContext, size: (u32, u32)) -> Result<Self> {
        let side = 1..=MAX_SIDE;
        if !side.contains(&size.0) || !side.contains(&size.1) {
            return Err(Error::new(E_INVALIDARG, format!("id target size {size:?}")));
        }
        let staging = create_bitmap(
            dc,
            (1, 1),
            super::color::ID_FORMAT,
            D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        )?;
        Ok(Self {
            bitmap: create_bitmap(
                dc,
                size,
                super::color::ID_FORMAT,
                D2D1_BITMAP_OPTIONS_TARGET,
            )?,
            size,
            generation: 0,
            pixel: Mutex::new(PixelReadState {
                staging,
                last: None,
                failed: false,
            }),
            gpu_reads: AtomicU64::new(0),
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// 塗り終えた回数（0＝まだか、最後の塗りが失敗した）。
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// 透明に消してから列の順に、縁のぼかしなしで上書きして塗る（UI スレッドから呼ぶ）。
    /// `MAX_ID` を越える ID を含む列は塗らずに失敗にする。失敗は記録し（装置の失いは記録しない）、
    /// 世代を 0 に戻す。マスクの GPU の絵は `pictures` から引き、無ければ作って覚える。
    /// `pictures` が別の装置の絵を持っていたら失敗にする。
    pub fn paint(
        &mut self,
        core: &GraphicsCore,
        shapes: &[IdShape],
        pictures: &mut IdMaskPictures,
    ) -> Result<()> {
        let Some(dc) = core.device_context() else {
            self.generation = 0;
            return Err(no_device());
        };
        self.paint_with(dc.get(), shapes, pictures)
            .inspect_err(|err| report(core, "paint", err))
    }

    /// 共有の DC を借りて塗る。戻るとき `dc` は的なし・変換は恒等・ぼかしの設定は元どおり。
    pub(crate) fn paint_with(
        &mut self,
        dc: &ID2D1DeviceContext,
        shapes: &[IdShape],
        pictures: &mut IdMaskPictures,
    ) -> Result<()> {
        let result = self.draw(dc, shapes, pictures);
        let state = self.pixel.get_mut().unwrap_or_else(|e| e.into_inner());
        state.last = None;
        state.failed = false;
        // 失敗で世代が 0 へ戻るので、世代だけでは控えの古さを見分けられない。
        self.generation = match result {
            Ok(()) => self.generation + 1,
            Err(_) => 0,
        };
        result
    }

    fn draw(
        &self,
        dc: &ID2D1DeviceContext,
        shapes: &[IdShape],
        pictures: &mut IdMaskPictures,
    ) -> Result<()> {
        if let Some(over) = shapes.iter().find(|s| s.id.get() > MAX_ID) {
            return Err(Error::new(
                E_INVALIDARG,
                format!("id {:#X} over MAX_ID", over.id),
            ));
        }
        pictures.prepare(dc, shapes)?;
        // SAFETY: Windows API 境界。`dc` は UI スレッドだけが使う共有の DC（呼び手の約束）。
        unsafe {
            let mut factory = None;
            dc.GetFactory(&mut factory);
            let factory = factory.ok_or_else(|| Error::from_hresult(E_POINTER))?;
            let antialias = dc.GetAntialiasMode();
            dc.SetTarget(&self.bitmap);
            dc.SetDpi(96.0, 96.0);
            dc.BeginDraw();
            dc.SetTransform(&Matrix3x2::identity());
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            dc.Clear(Some(&D2D1_COLOR_F::default()));
            let filled = fill_all(dc, &factory, shapes, pictures);
            let ended = dc.EndDraw(None, None).ok();
            dc.SetAntialiasMode(antialias);
            dc.SetTransform(&Matrix3x2::identity());
            dc.SetTarget(None::<&ID2D1Image>);
            filled.and(ended)
        }
    }

    /// 最後に塗り終えた絵の 1 画素の答え。外なら GPU を読まずに `Outside`。同じ座標は塗り直すまで
    /// 読み直さない。読みの失敗は 1 度だけ記録し、塗り直すまで GPU に触らずに `Unreadable` を返す。
    /// `Map(READ)` は GPU が塗りを終えるまで待つ。
    pub fn read(&self, x: u32, y: u32) -> IdRead {
        if x >= self.size.0 || y >= self.size.1 {
            return IdRead::Outside;
        }
        if self.generation == 0 {
            return IdRead::Unreadable;
        }
        let mut state = self.pixel.lock().unwrap_or_else(|e| e.into_inner());
        if state.failed {
            return IdRead::Unreadable;
        }
        if let Some((lx, ly, answer)) = state.last
            && (lx, ly) == (x, y)
        {
            return answer;
        }
        self.gpu_reads.fetch_add(1, Ordering::Relaxed);
        let answer = match read_pixel(&state.staging, &self.bitmap, x, y) {
            Ok(pixel) => answer_of(pixel, x, y),
            Err(err) => {
                error!(
                    error = ?err,
                    hresult = format_args!("0x{:08X}", err.code().0),
                    "[id_target] read failed"
                );
                state.failed = true;
                return IdRead::Unreadable;
            }
        };
        state.last = Some((x, y, answer));
        answer
    }

    #[cfg(test)]
    pub(crate) fn gpu_reads(&self) -> u64 {
        self.gpu_reads.load(Ordering::Relaxed)
    }

    /// 写し先を CPU から読めない絵に替え、以後の `Map` を失敗させる。
    #[cfg(test)]
    pub(crate) fn break_staging(&self, dc: &ID2D1DeviceContext) {
        let mut state = self.pixel.lock().unwrap();
        state.staging = create_bitmap(
            dc,
            (1, 1),
            super::color::ID_FORMAT,
            D2D1_BITMAP_OPTIONS_NONE,
        )
        .unwrap();
    }

    #[cfg(test)]
    pub(crate) fn bitmap(&self) -> &ID2D1Bitmap1 {
        &self.bitmap
    }
}

fn read_pixel(staging: &ID2D1Bitmap1, bitmap: &ID2D1Bitmap1, x: u32, y: u32) -> Result<[u8; 4]> {
    let src = D2D_RECT_U {
        left: x,
        top: y,
        right: x + 1,
        bottom: y + 1,
    };
    // SAFETY: Windows API 境界。`Map(READ)` の `bits` は少なくとも 4 バイトを指す。
    unsafe {
        staging.CopyFromBitmap(None, bitmap, Some(&src)).ok()?;
        let mut mapped = D2D1_MAPPED_RECT::default();
        staging.Map(D2D1_MAP_OPTIONS_READ, &mut mapped).ok()?;
        let pixel = *(mapped.bits as *const [u8; 4]);
        staging.Unmap().ok()?;
        Ok(pixel)
    }
}

/// BGRA の 1 画素を答えに読み分ける。
fn answer_of([b, g, r, a]: [u8; 4], x: u32, y: u32) -> IdRead {
    let id = u32::from(b) | u32::from(g) << 8 | u32::from(r) << 16;
    match (a, NonZeroU32::new(id)) {
        (0, _) => IdRead::Empty,
        (255, Some(id)) => IdRead::Id(id),
        _ => {
            error!(pixel = ?[b, g, r, a], x, y, "[id_target] unexpected pixel");
            IdRead::Unreadable
        }
    }
}

/// `BeginDraw` の中で呼ぶ。マスクの絵は `pictures` に載せ終えていること。
fn fill_all(
    dc: &ID2D1DeviceContext,
    factory: &ID2D1Factory,
    shapes: &[IdShape],
    pictures: &IdMaskPictures,
) -> Result<()> {
    // SAFETY: Windows API 境界。`dc` は呼び手が描きを始めた共有の DC。
    unsafe {
        let brush = dc.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
        for shape in shapes {
            brush.SetColor(&id_color(shape.id.get()));
            match &shape.form {
                &IdForm::Rect {
                    left,
                    top,
                    right,
                    bottom,
                } => dc.FillRectangle(
                    &D2D_RECT_F {
                        left,
                        top,
                        right,
                        bottom,
                    },
                    &brush,
                ),
                &IdForm::Ellipse {
                    center: (x, y),
                    radius: (rx, ry),
                } => dc.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: Vector2 { x, y },
                        radiusX: rx,
                        radiusY: ry,
                    },
                    &brush,
                ),
                IdForm::Polygon(points) => {
                    if let Some(path) = polygon(factory, points)? {
                        dc.FillGeometry(&path, &brush, None::<&ID2D1Brush>);
                    }
                }
                IdForm::Mask { mask, left, top } => {
                    let Some(picture) = pictures.get(mask) else {
                        continue;
                    };
                    let (left, top) = (*left as f32, *top as f32);
                    dc.FillOpacityMask(
                        picture,
                        &brush,
                        Some(&D2D_RECT_F {
                            left,
                            top,
                            right: left + mask.width as f32,
                            bottom: top + mask.height as f32,
                        }),
                        None,
                    );
                }
                IdForm::FittedMask {
                    mask,
                    left,
                    top,
                    right,
                    bottom,
                } => {
                    let Some(picture) = pictures.get(mask) else {
                        continue;
                    };
                    fill_fitted(dc, &brush, picture, (*left, *top, *right, *bottom))?;
                }
            }
        }
        Ok(())
    }
}

/// `FillOpacityMask` は広げると線形に補間して中間の α を出すので、原寸で塗った絵を最近傍で広げる。
/// `BeginDraw` の中で呼ぶ。戻るとき、的は呼ぶ前のもの・変換は恒等。
fn fill_fitted(
    dc: &ID2D1DeviceContext,
    brush: &ID2D1SolidColorBrush,
    picture: &ID2D1Bitmap1,
    (left, top, right, bottom): (i32, i32, i32, i32),
) -> Result<()> {
    // SAFETY: Windows API 境界。`dc` は呼び手が描きを始めた共有の DC。`target` の出の先は生きている `Option` 1 つ。
    unsafe {
        let D2D_SIZE_U { width, height } = picture.GetPixelSize();
        let work = create_bitmap(
            dc,
            (width, height),
            super::color::ID_FORMAT,
            D2D1_BITMAP_OPTIONS_TARGET,
        )?;
        let mut target = None;
        dc.GetTarget(&mut target);
        dc.SetTarget(&work);
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        dc.FillOpacityMask(picture, brush, None, None);
        dc.SetTarget(target.as_ref());
        let (left, top) = (left as f32, top as f32);
        dc.SetTransform(&Matrix3x2 {
            m11: (right as f32 - left) / width as f32,
            m12: 0.0,
            m21: 0.0,
            m22: (bottom as f32 - top) / height as f32,
            m31: left,
            m32: top,
        });
        dc.DrawBitmap(
            &work,
            None,
            1.0,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            None,
            None,
        );
        dc.SetTransform(&Matrix3x2::identity());
    }
    Ok(())
}

/// 巻き数で塗る閉じた path geometry（頂点が無ければ `None`）。
fn polygon(factory: &ID2D1Factory, points: &[(f32, f32)]) -> Result<Option<ID2D1PathGeometry>> {
    let mut points = points.iter().map(|&(x, y)| Vector2 { x, y });
    let Some(first) = points.next() else {
        return Ok(None);
    };
    let rest: Vec<Vector2> = points.collect();
    // SAFETY: Windows API 境界。
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        sink.BeginFigure(first, D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(rest.as_ptr(), rest.len() as u32);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close().ok()?;
        Ok(Some(path))
    }
}

fn id_color(id: u32) -> D2D1_COLOR_F {
    let channel = |shift: u32| ((id >> shift) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    }
}

fn no_device() -> Error {
    Error::from(D2DERR_RECREATE_TARGET)
}

fn report(core: &GraphicsCore, what: &str, err: &Error) {
    if core.is_lost_failure(err) {
        return;
    }
    error!(
        error = ?err,
        hresult = format_args!("0x{:08X}", err.code().0),
        "[id_target] {what} failed"
    );
}
