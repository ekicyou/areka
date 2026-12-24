//! 色つきの字形を小さな絵へ焼いて置く形と、直に描く形の画素を比べる使い捨ての測りの仕掛け（実 GPU）。

use super::*;

use crate::bindings::{
    D2D_SIZE_U, D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_MAP_OPTIONS_READ,
};
use windows_core::{HSTRING, w};
use wintf::com::shared::{D2D1Bitmap1, D2D1DeviceContext};
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::{
    ComposeMode, brush_color, intermediate_format, pixel_bytes, prepare_dc, rows_to_bgra8,
};
use wintf::ecs::types::ColorF;
use wintf::numerics::RectF;

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const MODES: [ComposeMode; 2] = [ComposeMode::U8, ComposeMode::F16];
const EMOJI_FONT: &str = "Segoe UI Emoji";
const EMOJI: &str = "\u{1f600}\u{1f34e}\u{1f308}";
const EM: f32 = 24.0;
const TEXT: ColorF = ColorF {
    r: 140.0 / 255.0,
    g: 128.0 / 255.0,
    b: 116.0 / 255.0,
    a: 1.0,
};

/// `IDXGIDevice4` の番号で借りる、`GetAdapter` までの並び（crate の束縛に DXGI の装置が無い）。
#[windows_core::interface("95b4f95f-d8da-4ca4-9ee6-3b76d5968a10")]
unsafe trait DxgiDevice: IUnknown {
    unsafe fn set_private_data(&self) -> HRESULT;
    unsafe fn set_private_data_interface(&self) -> HRESULT;
    unsafe fn get_private_data(&self) -> HRESULT;
    unsafe fn get_parent(&self) -> HRESULT;
    unsafe fn get_adapter(&self, adapter: *mut Option<DxgiAdapter>) -> HRESULT;
}

/// `IDXGIAdapter` の `GetDesc` までの並び。
#[windows_core::interface("2411e7e1-12ac-4ccf-bd14-9798e8534dc0")]
unsafe trait DxgiAdapter: IUnknown {
    unsafe fn set_private_data(&self) -> HRESULT;
    unsafe fn set_private_data_interface(&self) -> HRESULT;
    unsafe fn get_private_data(&self) -> HRESULT;
    unsafe fn get_parent(&self) -> HRESULT;
    unsafe fn enum_outputs(&self) -> HRESULT;
    unsafe fn get_desc(&self, desc: *mut AdapterDesc) -> HRESULT;
}

#[repr(C)]
struct AdapterDesc {
    description: [u16; 128],
    vendor: u32,
    device: u32,
    sub_sys: u32,
    revision: u32,
    memory: [usize; 3],
    luid: [u32; 2],
}

/// 実 GPU の名前。ソフトウェアの描画装置（WARP・Basic Render Driver）なら失敗する。
fn hardware_adapter(core: &GraphicsCore) -> String {
    let device = core.dxgi().expect("DXGI の装置");
    let device: &DxgiDevice = device.as_interface();
    let mut adapter = None;
    // SAFETY: 生きている装置から持ち主の GPU を引き、その説明を、束縛と同じ並びの局所の値へ書かせるだけ。
    let desc = unsafe {
        device.get_adapter(&mut adapter).ok().expect("GetAdapter");
        let mut desc = std::mem::zeroed::<AdapterDesc>();
        let adapter = adapter.expect("GPU");
        adapter.get_desc(&mut desc).ok().expect("GetDesc");
        desc
    };
    let end = desc.description.iter().position(|c| *c == 0);
    let name = String::from_utf16_lossy(&desc.description[..end.unwrap_or(128)]);
    let software = desc.vendor == 0x1414 && desc.device == 0x8c;
    assert!(!software, "ソフトウェアの描画装置では測らない: {name}");
    format!("{name} ({:04x}:{:04x})", desc.vendor, desc.device)
}

/// DirectWrite の走りの写し。
#[derive(Clone)]
struct Unit {
    face: Option<IDWriteFontFace>,
    em: f32,
    glyphs: Vec<u16>,
    advances: Vec<f32>,
    offsets: Vec<DWRITE_GLYPH_OFFSET>,
    sideways: BOOL,
    bidi: u32,
    angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
    mode: DWRITE_MEASURING_MODE,
    /// 走りの始まりの、行の文字列の中の位置。
    position: u32,
}

// SAFETY: 写しは、受け手の欄の型の上の制約（`Send`）のためだけに要る。作るのも使うのも捨てるのも、
// `Draw` を同期に呼ぶテストのスレッドだけで、ほかのスレッドへ渡さない。
unsafe impl Send for Unit {}

impl Unit {
    fn with_run<T>(&self, f: impl FnOnce(&DWRITE_GLYPH_RUN) -> T) -> T {
        let offsets = match self.offsets.is_empty() {
            true => std::ptr::null(),
            false => self.offsets.as_ptr(),
        };
        let mut run = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(self.face.clone()),
            fontEmSize: self.em,
            glyphCount: self.glyphs.len() as u32,
            glyphIndices: self.glyphs.as_ptr(),
            glyphAdvances: self.advances.as_ptr(),
            glyphOffsets: offsets,
            isSideways: self.sideways,
            bidiLevel: self.bidi,
        };
        let out = f(&run);
        // SAFETY: 上で足した顔の参照を 1 度だけ手放す。`run` はこの後使わない。
        unsafe { ManuallyDrop::drop(&mut run.fontFace) };
        out
    }

    /// 字形 1 つの単位と、走りの原点からの送り。
    fn glyph(&self, i: usize) -> (Unit, f32) {
        assert_eq!(self.bidi % 2, 0, "右から左の走りは測らない");
        let unit = Unit {
            glyphs: vec![self.glyphs[i]],
            advances: vec![self.advances[i]],
            offsets: self.offsets.get(i).copied().into_iter().collect(),
            ..self.clone()
        };
        (unit, self.advances[..i].iter().sum())
    }

    fn length(&self) -> f32 {
        self.advances.iter().sum()
    }
}

/// `Draw` が渡す走りを写して集める受け手（寄せと変換は本番の受け手と同じ答え）。
#[implement(IDWriteTextRenderer1)]
struct RunCopier {
    world: Matrix3x2,
    runs: Arc<Mutex<Vec<(Vector2, Unit)>>>,
}

impl IDWritePixelSnapping_Impl for RunCopier_Impl {
    fn IsPixelSnappingDisabled(
        &self,
        _context: *const core::ffi::c_void,
        disabled: *mut BOOL,
    ) -> HRESULT {
        // SAFETY: DirectWrite が渡す書き込み先。
        unsafe { disabled.write(BOOL(0)) };
        HRESULT(0)
    }

    fn GetCurrentTransform(
        &self,
        _context: *const core::ffi::c_void,
        transform: *mut DWRITE_MATRIX,
    ) -> HRESULT {
        let w = &self.world;
        // SAFETY: DirectWrite が渡す書き込み先。
        unsafe {
            transform.write(DWRITE_MATRIX {
                m11: w.m11,
                m12: w.m12,
                m21: w.m21,
                m22: w.m22,
                dx: w.m31,
                dy: w.m32,
            })
        };
        HRESULT(0)
    }

    fn GetPixelsPerDip(&self, _context: *const core::ffi::c_void, dip: *mut f32) -> HRESULT {
        // SAFETY: DirectWrite が渡す書き込み先。
        unsafe { dip.write(1.0) };
        HRESULT(0)
    }
}

impl IDWriteTextRenderer_Impl for RunCopier_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _mode: DWRITE_MEASURING_MODE,
        _run: *const DWRITE_GLYPH_RUN,
        _description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        E_FAIL
    }

    fn DrawUnderline(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _underline: *const DWRITE_UNDERLINE,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        E_FAIL
    }

    fn DrawStrikethrough(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _line: *const DWRITE_STRIKETHROUGH,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        E_FAIL
    }

    fn DrawInlineObject(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _object: Ref<IDWriteInlineObject>,
        _sideways: BOOL,
        _right_to_left: BOOL,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        E_FAIL
    }
}

impl IDWriteTextRenderer1_Impl for RunCopier_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const core::ffi::c_void,
        x: f32,
        y: f32,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        // SAFETY: DirectWrite が呼び出しの間だけ渡す走りとその説明。並びの長さは `glyphCount`（ずれの並びは null がある）。
        let unit = unsafe {
            let run = &*run;
            let n = run.glyphCount as usize;
            let offsets = match run.glyphOffsets.is_null() {
                true => Vec::new(),
                false => std::slice::from_raw_parts(run.glyphOffsets, n).to_vec(),
            };
            Unit {
                face: (*run.fontFace).clone(),
                em: run.fontEmSize,
                glyphs: std::slice::from_raw_parts(run.glyphIndices, n).to_vec(),
                advances: std::slice::from_raw_parts(run.glyphAdvances, n).to_vec(),
                offsets,
                sideways: run.isSideways,
                bidi: run.bidiLevel,
                angle,
                mode,
                position: description.as_ref().map_or(0, |d| d.textPosition),
            }
        };
        self.runs.lock().unwrap().push((Vector2 { x, y }, unit));
        HRESULT(0)
    }

    fn DrawUnderline(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _underline: *const DWRITE_UNDERLINE,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }

    fn DrawStrikethrough(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _line: *const DWRITE_STRIKETHROUGH,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }

    fn DrawInlineObject(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _object: Ref<IDWriteInlineObject>,
        _sideways: BOOL,
        _right_to_left: BOOL,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }
}

fn runs_of(layout: &IDWriteTextLayout, origin: Vector2, world: Matrix3x2) -> Vec<(Vector2, Unit)> {
    let runs = Arc::new(Mutex::new(Vec::new()));
    let copier: IDWriteTextRenderer1 = RunCopier {
        world,
        runs: Arc::clone(&runs),
    }
    .into();
    // SAFETY: 生きている行と受け手。受け手は呼び出しの間だけ使われる。
    unsafe { layout.Draw(None, &copier, origin.x, origin.y) }
        .ok()
        .expect("走りの写し");
    std::mem::take(&mut *runs.lock().unwrap())
}

fn device(m: &Matrix3x2, p: Vector2) -> Vector2 {
    Vector2 {
        x: p.x * m.m11 + p.y * m.m21 + m.m31,
        y: p.x * m.m12 + p.y * m.m22 + m.m32,
    }
}

/// 装置の座標の原点の整数の部分と、残りのビット。
fn split(p: Vector2) -> ((i32, i32), (u32, u32)) {
    let (x, y) = (p.x.floor(), p.y.floor());
    let bits = |v: f32| (v + 0.0).to_bits();
    ((x as i32, y as i32), (bits(p.x - x), bits(p.y - y)))
}

/// 焼いた絵と、原点の整数の位置から見た絵の左上。
#[derive(Clone)]
struct Baked {
    picture: ID2D1Bitmap1,
    from: (i32, i32),
}

struct Bench {
    context: D2D1DeviceContext,
    dc: ID2D1DeviceContext,
    factory: IDWriteFactory2,
    /// 塗りの木を使う（偽なら、塗りの木を頼めない機械と同じ COLR の層で描く）。
    paint: bool,
}

impl Bench {
    fn on(core: &GraphicsCore) -> Self {
        eprintln!("adapter: {}", hardware_adapter(core));
        let context = core
            .d2d_device()
            .expect("d2d")
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("dc");
        let bench = Bench {
            dc: context.as_interface::<ID2D1DeviceContext>().clone(),
            context,
            factory: core
                .dwrite_factory()
                .expect("dwrite")
                .as_interface::<IDWriteFactory2>()
                .clone(),
            paint: true,
        };
        bench.require_font(EMOJI_FONT);
        bench
    }

    fn real_gpu() -> Self {
        Self::on(&GraphicsCore::new().expect("実 GPU の装置"))
    }

    /// 塗りの木を使わず、COLR の層で描く。
    fn real_gpu_with_layers() -> Self {
        Bench {
            paint: false,
            ..Self::real_gpu()
        }
    }

    fn painter(
        &self,
        row: &ID2D1Bitmap1,
        brush: &ID2D1SolidColorBrush,
        world: Matrix3x2,
        color: ColorPath,
    ) -> Painter {
        let new = Painter::new(&self.dc, &self.factory, row, brush, world).expect("描き手");
        Painter {
            art: Mutex::new(Canvas {
                color,
                ..Canvas::default()
            }),
            paint: new.paint.clone().filter(|_| self.paint),
            ..new
        }
    }

    fn require_font(&self, font: &str) {
        let (mut fonts, mut index, mut exists) = (None, 0, BOOL(0));
        let name = HSTRING::from(font);
        // SAFETY: 書体の集まりから名前を引くだけ。書き込み先は呼び出しの間生きている。
        unsafe {
            self.factory
                .GetSystemFontCollection(&mut fonts, false)
                .ok()
                .expect("書体の集まり");
            let fonts = fonts.expect("書体の集まり");
            fonts
                .FindFamilyName(name.as_ptr(), &mut index, &mut exists)
                .ok()
                .expect("書体の名前");
        }
        assert!(exists.as_bool(), "書体 {font} がこの機械に無い");
    }

    fn brush(&self, mode: ComposeMode) -> ID2D1SolidColorBrush {
        self.context
            .create_solid_color_brush(&brush_color(TEXT, mode))
            .expect("筆")
            .as_interface::<ID2D1SolidColorBrush>()
            .clone()
    }

    /// `text` を絵文字の書体で組んだ行の、最初の走り。
    fn emoji_run(&self, text: &str, vertical: bool) -> Unit {
        let mut runs = self.runs(text, (EMOJI_FONT, false, false), vertical);
        assert_eq!(runs.len(), 1, "絵文字の並びは 1 つの走り");
        runs.swap_remove(0).1
    }

    /// `text` を書体（名前・太字・斜体）で組んだ行の走りと、その原点。
    fn runs(&self, text: &str, look: (&str, bool, bool), vertical: bool) -> Vec<(Vector2, Unit)> {
        let layout = self.layout(text, look, vertical);
        runs_of(&layout, Vector2::zero(), scaled(1.0, (0.0, 0.0)))
    }

    /// `text` を書体（名前・太字・斜体）で組んだ行。
    fn layout(
        &self,
        text: &str,
        (font, bold, italic): (&str, bool, bool),
        vertical: bool,
    ) -> IDWriteTextLayout {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let name = HSTRING::from(font);
        let weight = match bold {
            true => DWRITE_FONT_WEIGHT_BOLD,
            false => DWRITE_FONT_WEIGHT_NORMAL,
        };
        let style = match italic {
            true => DWRITE_FONT_STYLE_ITALIC,
            false => DWRITE_FONT_STYLE_NORMAL,
        };
        // SAFETY: 呼び出しの間だけ借りる文字列から書式と行を作る。
        unsafe {
            let format = self
                .factory
                .CreateTextFormat(
                    name.as_ptr(),
                    None,
                    weight,
                    style,
                    DWRITE_FONT_STRETCH_NORMAL,
                    EM,
                    w!("ja-jp").as_ptr(),
                )
                .expect("書式");
            let mut size = (400.0, 40.0);
            if vertical {
                size = (40.0, 400.0);
                format
                    .SetReadingDirection(DWRITE_READING_DIRECTION_TOP_TO_BOTTOM)
                    .ok()
                    .expect("行の中の向き");
                format
                    .SetFlowDirection(DWRITE_FLOW_DIRECTION_RIGHT_TO_LEFT)
                    .ok()
                    .expect("行送りの向き");
            }
            self.factory
                .CreateTextLayout(wide.as_ptr(), wide.len() as u32, &format, size.0, size.1)
                .expect("行")
        }
    }

    fn props(format: DXGI_FORMAT, options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
        D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: options,
            colorContext: ManuallyDrop::new(None),
        }
    }

    fn target(&self, format: DXGI_FORMAT, size: (u32, u32)) -> ID2D1Bitmap1 {
        let props = Self::props(format, D2D1_BITMAP_OPTIONS_TARGET);
        let size = D2D_SIZE_U {
            width: size.0,
            height: size.1,
        };
        // SAFETY: 中身を渡さずに的の絵を作るだけ。
        unsafe { self.dc.CreateBitmap(size, None, 0, &props) }.expect("的")
    }

    /// 透明な行の絵へ `draw` で描いた生のバイト（行を詰める）。
    fn frame(
        &self,
        mode: ComposeMode,
        size: (u32, u32),
        world: Matrix3x2,
        draw: impl FnOnce(&Painter),
    ) -> Vec<u8> {
        let row = self.target(intermediate_format(mode), size);
        self.paint_on(mode, &row, world, draw);
        self.read(mode, &row, size)
    }

    /// 絵 `row` を透明に消してから `draw` で描く。
    fn paint_on(
        &self,
        mode: ComposeMode,
        row: &ID2D1Bitmap1,
        world: Matrix3x2,
        draw: impl FnOnce(&Painter),
    ) {
        prepare_dc(&self.dc, mode);
        let color = match mode {
            ComposeMode::U8 => ColorPath::Direct,
            ComposeMode::F16 => ColorPath::Art,
        };
        let painter = self.painter(row, &self.brush(mode), world, color);
        // SAFETY: 1 回の BeginDraw/EndDraw の間だけ描き、的を外す。
        unsafe {
            self.dc.SetTarget(row);
            self.dc.BeginDraw();
            self.dc.Clear(None);
            self.dc.SetTransform(&world);
            draw(&painter);
            painter.home().expect("続きを閉じる");
            self.dc.EndDraw(None, None).ok().expect("EndDraw");
            self.dc.SetTarget(None::<&ID2D1Image>);
        }
    }

    fn read(&self, mode: ComposeMode, bitmap: &ID2D1Bitmap1, size: (u32, u32)) -> Vec<u8> {
        let options = D2D1_BITMAP_OPTIONS_CANNOT_DRAW | D2D1_BITMAP_OPTIONS_CPU_READ;
        let extent = D2D_SIZE_U {
            width: size.0,
            height: size.1,
        };
        // SAFETY: 読む絵へ写して写像する。写像は Unmap まで有効。
        unsafe {
            let props = Self::props(intermediate_format(mode), options);
            let cpu = self
                .dc
                .CreateBitmap(extent, None, 0, &props)
                .expect("読む絵");
            cpu.CopyFromBitmap(None, bitmap, None).ok().expect("写し");
            let mut mapped = D2D1_MAPPED_RECT::default();
            cpu.Map(D2D1_MAP_OPTIONS_READ, &mut mapped)
                .ok()
                .expect("Map");
            let pitch = mapped.pitch as usize;
            let width = size.0 as usize * pixel_bytes(mode) as usize;
            let len = pitch * (size.1 as usize - 1) + width;
            let mut out = Vec::with_capacity(width * size.1 as usize);
            for row in std::slice::from_raw_parts(mapped.bits, len).chunks(pitch) {
                out.extend_from_slice(&row[..width]);
            }
            cpu.Unmap().ok().expect("Unmap");
            out
        }
    }

    /// 描いている最中に、単位を変換 `turned` のまま、左上が `corner`・寸が `size` の透明な絵へ焼き、的を戻す。
    fn bake(
        &self,
        painter: &Painter,
        (unit, at): (&Unit, Vector2),
        turned: &Matrix3x2,
        corner: (i32, i32),
        size: (u32, u32),
    ) -> Baked {
        let picture = self.target(DXGI_FORMAT_B8G8R8A8_UNORM, size);
        let (art, color) = {
            let canvas = painter.canvas().expect("的");
            (canvas.art.clone(), canvas.color)
        };
        let brush: ID2D1Brush = painter.brush.clone().into();
        let brush = match color {
            ColorPath::Art => painter.srgb_brush(&brush).expect("筆"),
            _ => brush,
        };
        let moved = Matrix3x2 {
            m31: turned.m31 - corner.0 as f32,
            m32: turned.m32 - corner.1 as f32,
            ..*turned
        };
        let direct = self.painter(&picture, &painter.brush, painter.world, ColorPath::Direct);
        // SAFETY: 描いている最中の DC の的を、生きている絵へ替えて戻す。
        unsafe {
            self.dc.SetTarget(&picture);
            self.dc.Clear(None);
            assert!(
                color_unit(&direct, unit, at, &brush, &moved),
                "色つきの字形"
            );
            self.dc.SetTarget(art.as_ref().unwrap_or(&painter.row));
            self.dc.SetTransform(&painter.world);
        }
        let (whole, _) = split(device(turned, at));
        Baked {
            picture,
            from: (corner.0 - whole.0, corner.1 - whole.1),
        }
    }

    /// インクを確かに囲む広い枠（左上と寸）。
    fn reach(unit: &Unit, at: Vector2, turned: &Matrix3x2) -> ((i32, i32), (u32, u32)) {
        let k = turned.m11.hypot(turned.m12);
        let end = Vector2 {
            x: at.x + unit.length(),
            y: at.y,
        };
        let (a, b) = (device(turned, at), device(turned, end));
        let room = (unit.em * k * 1.6).ceil();
        let low = |a: f32, b: f32| (a.min(b).floor() - room) as i32;
        let long = |a: f32, b: f32| ((a - b).abs().ceil() + room * 2.0 + 2.0) as u32;
        (
            (low(a.x, b.x), low(a.y, b.y)),
            (long(a.x, b.x), long(a.y, b.y)),
        )
    }

    /// 焼いた絵を、原点の整数の位置 `whole` に 1:1 で置く。
    fn place(&self, painter: &Painter, baked: &Baked, whole: (i32, i32)) {
        if painter.canvas().expect("的").color == ColorPath::Art {
            painter.to_art().expect("続きの絵");
        }
        // SAFETY: 生きている絵の寸を読み、描いている最中の DC の変換を替える。
        let size = unsafe {
            self.dc.SetTransform(&Matrix3x2::identity());
            baked.picture.GetPixelSize()
        };
        let (left, top) = (
            (whole.0 + baked.from.0) as f32,
            (whole.1 + baked.from.1) as f32,
        );
        let rect = RectF {
            left,
            top,
            right: left + size.width as f32,
            bottom: top + size.height as f32,
        };
        self.context.draw_bitmap(
            D2D1Bitmap1::from_ref(&baked.picture),
            Some(&rect),
            1.0,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            None,
        );
        // SAFETY: 描いている最中の DC の変換を戻す。
        unsafe { self.dc.SetTransform(&painter.world) };
    }
}

/// 今の手順と同じ呼び出しで、色つきの単位を今の的へ描く（色つきでなければ何も描かずに偽）。
fn color_unit(
    painter: &Painter,
    unit: &Unit,
    at: Vector2,
    brush: &ID2D1Brush,
    turned: &Matrix3x2,
) -> bool {
    unit.with_run(|run| {
        let parts = match painter.translate(at, run, None, unit.mode) {
            Err(e) if e.code() == DWRITE_E_NOCOLOR => return false,
            parts => parts.expect("色の分け"),
        };
        loop {
            let mut more = BOOL(0);
            // SAFETY: 列挙を進めるだけ。出の場所は生きている局所の値。
            unsafe { parts.MoveNext(&mut more) }.ok().expect("MoveNext");
            if !more.as_bool() {
                return true;
            }
            let mut part = std::ptr::null();
            // SAFETY: 出の場所は生きている局所の値。今の走りは次の `MoveNext` まで生きている。
            let part = unsafe {
                parts.GetCurrentRun(&mut part).ok().expect("GetCurrentRun");
                &*part
            };
            painter.color_part(part, brush, turned).expect("色の部分");
        }
    })
}

/// 単位を、今の手順のまま直に描く。
fn draw_now(painter: &Painter, unit: &Unit, at: Vector2) {
    let brush: ID2D1Brush = painter.brush.clone().into();
    unit.with_run(|run| {
        painter
            .glyph_run(at, unit.angle, unit.mode, run, std::ptr::null(), &brush)
            .expect("描く")
    });
}

fn scaled(k: f32, (dx, dy): (f32, f32)) -> Matrix3x2 {
    Matrix3x2 {
        m11: k,
        m22: k,
        m31: dx,
        m32: dy,
        ..Matrix3x2::identity()
    }
}

fn colored(raw: &[u8], size: (u32, u32), mode: ComposeMode) -> usize {
    rows_to_bgra8(raw, size.0 * pixel_bytes(mode) as u32, size, mode)
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255 && p[0].abs_diff(p[2]) > 60)
        .count()
}

#[path = "viewbox_draw_color_unit_probe_tests.rs"]
mod probes;

#[path = "viewbox_draw_color_unit_ink_tests.rs"]
mod ink;

#[path = "viewbox_draw_color_unit_key_tests.rs"]
mod key;

#[path = "viewbox_draw_color_unit_overlap_tests.rs"]
mod overlap;

#[path = "viewbox_draw_color_unit_pool_tests.rs"]
mod pool;

#[path = "viewbox_draw_color_unit_look_tests.rs"]
mod look;

#[path = "viewbox_draw_color_unit_time_tests.rs"]
mod time;
