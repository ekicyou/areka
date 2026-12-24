//! 色つきの字形を絵として取り込む受け手の画素（WARP・D2D の直描きとの突き合わせ）と、受け手の境界・錠を取れないときの失敗。

use std::mem::ManuallyDrop;

use super::*;

use crate::bindings::D2D_SIZE_U;
use crate::bindings::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    D2D1_MAP_OPTIONS_READ,
};
use windows_core::{PCWSTR, w};
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::{
    ComposeMode, brush_color, intermediate_format, pixel_bytes, prepare_dc, rows_to_bgra8,
};
use wintf::ecs::types::ColorF;

const SIZE: (u32, u32) = (320, 320);
const TEXT: ColorF = ColorF {
    r: 140.0 / 255.0,
    g: 128.0 / 255.0,
    b: 116.0 / 255.0,
    a: 1.0,
};
const EFFECT: ColorF = ColorF {
    r: 0.7,
    g: 0.3,
    b: 0.1,
    a: 1.0,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    Renderer,
    D2d,
}

/// 色つきの字形を [`ColorPath::Art`] で描く [`draw_layout_as`]。
fn draw_layout(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    row: &ID2D1Bitmap1,
    layout: &IDWriteTextLayout,
    origin: Vector2,
    brush: &ID2D1SolidColorBrush,
    world: Matrix3x2,
) -> Result<()> {
    let color = ColorPath::Art;
    draw_layout_as(
        dc, factory, row, SIZE, layout, origin, brush, world, color, None,
    )
}

struct Bench {
    context: D2D1DeviceContext,
    dc: ID2D1DeviceContext,
    factory: IDWriteFactory2,
}

impl Bench {
    fn new() -> Self {
        let core = GraphicsCore::new_warp().expect("WARP の装置");
        let device = core.d2d_device().expect("d2d");
        let context = device
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("dc");
        Bench {
            dc: context.as_interface::<ID2D1DeviceContext>().clone(),
            context,
            factory: core
                .dwrite_factory()
                .expect("dwrite")
                .as_interface::<IDWriteFactory2>()
                .clone(),
        }
    }

    fn layout(&self, font: PCWSTR, text: &str, vertical: bool) -> IDWriteTextLayout {
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: 呼び出しの間だけ借りる文字列から書式と行を作る。
        unsafe {
            let format = self
                .factory
                .CreateTextFormat(
                    font.as_ptr(),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    24.0,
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

    /// 区間 1..3 の字に効果の色、先頭から 2 単位に打ち消し線を付ける。
    fn decorate(&self, layout: &IDWriteTextLayout, mode: ComposeMode) {
        let range = |start, length| DWRITE_TEXT_RANGE {
            startPosition: start,
            length,
        };
        let brush = self.brush(EFFECT, mode);
        // SAFETY: 生きている行へ効果と線を付けるだけ。
        unsafe {
            layout.SetStrikethrough(true, range(0, 2)).ok().expect("線");
            layout
                .SetDrawingEffect(&brush, range(1, 2))
                .ok()
                .expect("効果");
        }
    }

    fn brush(&self, color: ColorF, mode: ComposeMode) -> ID2D1SolidColorBrush {
        self.context
            .create_solid_color_brush(&brush_color(color, mode))
            .expect("筆")
            .as_interface::<ID2D1SolidColorBrush>()
            .clone()
    }

    /// 行を透明な的へ描いた生のバイト（行を詰める）。
    fn raw(
        &self,
        layout: &IDWriteTextLayout,
        mode: ComposeMode,
        by: By,
        world: Matrix3x2,
    ) -> Vec<u8> {
        let brush = self.brush(TEXT, mode);
        let at = Vector2 { x: 3.3, y: 2.6 };
        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        self.raw_target(mode, world, |row| match by {
            // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。
            By::D2d => unsafe { self.dc.DrawTextLayout(at, layout, &brush, options) },
            By::Renderer => {
                draw_layout(&self.dc, &self.factory, row, layout, at, &brush, world).expect("描く")
            }
        })
    }

    /// 透明な的へ `draw` で描いた生のバイト（行を詰める）。
    fn raw_target(
        &self,
        mode: ComposeMode,
        world: Matrix3x2,
        draw: impl FnOnce(&ID2D1Bitmap1),
    ) -> Vec<u8> {
        let props = |options| D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: intermediate_format(mode),
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: options,
            colorContext: ManuallyDrop::new(None),
        };
        let extent = D2D_SIZE_U {
            width: SIZE.0,
            height: SIZE.1,
        };
        let cpu_options = D2D1_BITMAP_OPTIONS_CANNOT_DRAW | D2D1_BITMAP_OPTIONS_CPU_READ;
        prepare_dc(&self.dc, mode);
        // SAFETY: 的の絵を作り、1 回の BeginDraw/EndDraw の間だけ描く。写像は Unmap まで有効。
        unsafe {
            let row = self
                .dc
                .CreateBitmap(extent, None, 0, &props(D2D1_BITMAP_OPTIONS_TARGET))
                .expect("的");
            self.dc.SetTarget(&row);
            self.dc.BeginDraw();
            self.dc.Clear(None);
            self.dc.SetTransform(&world);
            draw(&row);
            self.dc.EndDraw(None, None).ok().expect("EndDraw");
            self.dc.SetTarget(None::<&ID2D1Image>);
            let cpu = self
                .dc
                .CreateBitmap(extent, None, 0, &props(cpu_options))
                .expect("読む絵");
            cpu.CopyFromBitmap(None, &row, None).ok().expect("写し");
            let mut mapped = D2D1_MAPPED_RECT::default();
            cpu.Map(D2D1_MAP_OPTIONS_READ, &mut mapped)
                .ok()
                .expect("Map");
            let (pitch, width) = (
                mapped.pitch as usize,
                SIZE.0 as usize * pixel_bytes(mode) as usize,
            );
            let len = pitch * (SIZE.1 as usize - 1) + width;
            let rows = std::slice::from_raw_parts(mapped.bits, len);
            let out = rows
                .chunks(pitch)
                .flat_map(|row| &row[..width])
                .copied()
                .collect();
            cpu.Unmap().ok().expect("Unmap");
            out
        }
    }

    fn pixels(
        &self,
        layout: &IDWriteTextLayout,
        mode: ComposeMode,
        by: By,
        world: Matrix3x2,
    ) -> Vec<[u8; 4]> {
        let raw = self.raw(layout, mode, by, world);
        let pitch = SIZE.0 * pixel_bytes(mode) as u32;
        rows_to_bgra8(&raw, pitch, SIZE, mode)
            .as_chunks::<4>()
            .0
            .to_vec()
    }
}

fn scaled(k: f32, dx: f32) -> Matrix3x2 {
    Matrix3x2 {
        m11: k,
        m22: k,
        m31: dx,
        m32: 1.0,
        ..Matrix3x2::identity()
    }
}

fn far(a: &[u8; 4], b: &[u8; 4]) -> u8 {
    let step = |(x, y): (&u8, &u8)| x.abs_diff(*y);
    a.iter().zip(b).map(step).max().unwrap_or(0)
}

/// 8 方向の隣と同じ色の不透明な画素の番号（縁の混ぜを含まない内側）。
fn interior(px: &[[u8; 4]]) -> Vec<usize> {
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    (1..h - 1)
        .flat_map(|y| (1..w - 1).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let c = px[y * w + x];
            c[3] == 255 && (y - 1..=y + 1).all(|y| px[y * w + x - 1..=y * w + x + 1] == [c; 3])
        })
        .map(|(x, y)| y * w + x)
        .collect()
}

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const FACE: &str = "\u{1f600}";
const FRUIT: &str = "\u{1f34e}\u{1f308}";

/// 単色の字・打ち消し線・区間の色は、縦書きと右から左を含め D2D の直描きと f16 のバイトで同じ。
#[test]
fn monochrome_lines_match_the_direct_draw_byte_for_byte() {
    let b = Bench::new();
    let cases = [
        (w!("MS Gothic"), "あgjAー、（x）"),
        (w!("Yu Gothic UI"), "あg「A」ー"),
        (w!("Segoe UI"), "Wafj AV \u{633}\u{644}\u{627}\u{645}"),
        (w!("Segoe UI"), "\u{633}\u{644}\u{627}\u{645}"),
    ];
    for k in SCALES {
        for vertical in [false, true] {
            for (font, text) in cases {
                let layout = b.layout(font, text, vertical);
                b.decorate(&layout, ComposeMode::F16);
                let draw = |by| b.raw(&layout, ComposeMode::F16, by, scaled(k, -1.0));
                let direct = draw(By::D2d);
                assert!(direct.iter().any(|v| *v != 0), "{text}: 墨が出る");
                let same = draw(By::Renderer) == direct;
                assert!(same, "k={k} 縦書き={vertical} {text}");
            }
        }
    }
}

/// 色つきの字形は `U8` の直描きと、α が 1 段以内、不透明な画素の色が 1 段以内、縁の色が 3 段以内。
#[test]
fn color_glyphs_match_the_u8_art() {
    let b = Bench::new();
    for k in SCALES {
        for vertical in [false, true] {
            for text in [FACE, FRUIT] {
                let layout = b.layout(w!("Segoe UI Emoji"), text, vertical);
                let draw = |mode, by| b.pixels(&layout, mode, by, scaled(k, -1.0));
                let u8_art = draw(ComposeMode::U8, By::D2d);
                let f16 = draw(ComposeMode::F16, By::Renderer);
                let what = format!("k={k} 縦書き={vertical} {text}");
                let colored = |p: &&[u8; 4]| p[3] == 255 && p[0].abs_diff(p[2]) > 60;
                assert!(u8_art.iter().filter(colored).count() > 50, "{what}: 色つき");
                let edges = u8_art.iter().filter(|p| (1..255).contains(&p[3])).count();
                assert!(edges > 20, "{what}: 半透明の縁が在る");
                for (u, f) in u8_art.iter().zip(&f16) {
                    let room = if u[3] == 255 { 1 } else { 3 };
                    assert!(
                        u[3].abs_diff(f[3]) <= 1 && far(u, f) <= room,
                        "{what}: {u:?} {f:?}"
                    );
                }
            }
        }
    }
}

/// 色つきと単色の混ざった行の、単色の字の枠の中は D2D の直描きと f16 のバイトで同じ。
#[test]
fn monochrome_cells_of_a_mixed_line_match_the_direct_draw() {
    let b = Bench::new();
    for k in SCALES {
        for vertical in [false, true] {
            let layout = b.layout(w!("MS Gothic"), "あg\u{1f600}漢j", vertical);
            b.decorate(&layout, ComposeMode::F16);
            let draw = |by| b.raw(&layout, ComposeMode::F16, by, scaled(k, -1.0));
            let (direct, ours) = (draw(By::D2d), draw(By::Renderer));
            let mut cell = DWRITE_HIT_TEST_METRICS::default();
            let (mut x, mut y) = (0.0, 0.0);
            // SAFETY: 生きている行の 3 番目の字（色つき）の枠を読むだけ。
            unsafe { layout.HitTestTextPosition(2, false, &mut x, &mut y, &mut cell) }
                .ok()
                .expect("枠");
            let (from, len, shift) = match vertical {
                true => (cell.top + 2.6, cell.height, 1.0),
                false => (cell.left + 3.3, cell.width, -1.0),
            };
            let (from, to) = (from * k + shift, (from + len) * k + shift);
            let mut ink = 0;
            for (i, (a, b)) in direct.chunks(8).zip(ours.chunks(8)).enumerate() {
                let (x, y) = (i % SIZE.0 as usize, i / SIZE.0 as usize);
                let along = if vertical { y } else { x } as f32;
                if along < from - 10.0 * k || along > to + 10.0 * k {
                    assert!(a == b, "k={k} 縦書き={vertical} ({x}, {y})");
                    ink += usize::from(a[7] != 0);
                }
            }
            assert!(ink > 60, "単色の字が在る");
        }
    }
}

/// 重なる字は台本の順に重なる（色つきの上の単色・単色の上の色つき・続きが 2 つ）。
#[test]
fn overlapping_color_and_monochrome_runs_keep_their_order() {
    let b = Bench::new();
    for text in ["\u{1f600}■", "■\u{1f600}", "\u{1f600}■\u{1f600}"] {
        let layout = b.layout(w!("MS Gothic"), text, false);
        let spaced: IDWriteTextLayout1 = layout.cast().expect("字間の口");
        let all = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: text.encode_utf16().count() as u32,
        };
        // SAFETY: 生きている行の字間を詰めるだけ。
        unsafe { spaced.SetCharacterSpacing(0.0, -12.0, 0.0, all) }
            .ok()
            .expect("字間");
        let draw = |mode, by| b.pixels(&layout, mode, by, scaled(2.0, -1.0));
        let u8_art = draw(ComposeMode::U8, By::D2d);
        let f16 = draw(ComposeMode::F16, By::Renderer);
        let inside = interior(&u8_art);
        assert!(inside.len() > 200, "内側が在る");
        for i in inside {
            let (u, f) = (&u8_art[i], &f16[i]);
            assert!(far(u, f) <= 1, "{text} 画素 {i}: {u:?} {f:?}");
        }
    }
}

/// 整数の平行移動（行の区切り）では、色つきの字形の画素も同じだけずれる。
#[test]
fn a_whole_pixel_shift_moves_the_art_unchanged() {
    let b = Bench::new();
    let layout = b.layout(w!("MS Gothic"), "あ\u{1f600}\u{1f600}い", false);
    let at = |dx| b.raw(&layout, ComposeMode::F16, By::Renderer, scaled(1.25, dx));
    let (base, moved) = (at(0.0), at(-40.0));
    let row = SIZE.0 as usize * 8;
    for (a, b) in base.chunks(row).zip(moved.chunks(row)) {
        assert!(a[40 * 8..] == b[..row - 40 * 8], "ずらした画素");
    }
}

/// 書体 `font` の字 `c` を大きさ 64 で 1 つ持つ走りを `draw` に渡し、塗りの木を使わずに F16 の的へ描いた画素。
fn run_pixels(
    b: &Bench,
    font: PCWSTR,
    c: char,
    draw: impl FnOnce(&Painter, &DWRITE_GLYPH_RUN),
) -> Vec<[u8; 4]> {
    let (mut fonts, mut index, mut exists, mut glyph) = (None, 0, BOOL(0), 0u16);
    // SAFETY: 書体の集まりから顔と字形の番号を引くだけ。書き込み先は呼び出しの間生きている。
    let face = unsafe {
        b.factory
            .GetSystemFontCollection(&mut fonts, false)
            .ok()
            .expect("書体の集まり");
        let fonts = fonts.expect("書体の集まり");
        fonts
            .FindFamilyName(font.as_ptr(), &mut index, &mut exists)
            .ok()
            .expect("書体の名前");
        let family = fonts.GetFontFamily(index).expect("書体");
        let face = family.GetFont(0).and_then(|f| f.CreateFontFace());
        let face = face.expect("顔");
        face.GetGlyphIndices(&(c as u32), 1, &mut glyph)
            .ok()
            .expect("字形");
        face
    };
    let mut run = DWRITE_GLYPH_RUN {
        fontFace: ManuallyDrop::new(Some(face)),
        fontEmSize: 64.0,
        glyphCount: 1,
        glyphIndices: &glyph,
        glyphAdvances: &64.0,
        ..Default::default()
    };
    let raw = b.raw_target(ComposeMode::F16, Matrix3x2::identity(), |row| {
        let painter = Painter {
            dc: b.dc.cast().expect("DC の口"),
            factory: b.factory.cast().expect("工場の口"),
            // SAFETY: 生きている工場から作るだけ。
            analyzer: unsafe { b.factory.CreateTextAnalyzer() }
                .and_then(|a| a.cast())
                .expect("解析器"),
            paint: None,
            row: row.clone(),
            tile: SIZE,
            world: Matrix3x2::identity(),
            brush: b.brush(TEXT, ComposeMode::F16),
            art: Default::default(),
            failure: Default::default(),
            reuse: None,
        };
        draw(&painter, &run);
        painter.to_row().expect("閉じる");
    });
    // SAFETY: 持ち主の走りの顔を 1 度だけ落とす。
    unsafe { ManuallyDrop::drop(&mut run.fontFace) };
    let pitch = SIZE.0 * pixel_bytes(ComposeMode::F16) as u32;
    let px = rows_to_bgra8(&raw, pitch, SIZE, ComposeMode::F16);
    px.as_chunks::<4>().0.to_vec()
}

const AT: Vector2 = Vector2 { x: 20.0, y: 100.0 };

/// 前景色の層（番号 `0xFFFF`）は、絵の中へ字の sRGB の色で入る。
#[test]
fn the_foreground_layer_uses_the_srgb_text_color() {
    let b = Bench::new();
    let px = run_pixels(&b, w!("MS Gothic"), '■', |painter, run| {
        let mut part = DWRITE_COLOR_GLYPH_RUN1 {
            base: DWRITE_COLOR_GLYPH_RUN {
                glyphRun: run.clone(),
                baselineOriginX: AT.x,
                baselineOriginY: AT.y,
                paletteIndex: 0xFFFF,
                ..Default::default()
            },
            glyphImageFormat: DWRITE_GLYPH_IMAGE_FORMATS_COLR,
            ..Default::default()
        };
        let brush = painter.brush.clone().into();
        painter
            .color_part(&part, &brush, &Matrix3x2::identity(), None)
            .expect("層");
        // SAFETY: 写した走りの顔を 1 度だけ落とす。
        unsafe { ManuallyDrop::drop(&mut part.base.glyphRun.fontFace) };
    });
    let inside = interior(&px);
    assert!(inside.len() > 200, "内側が在る");
    for i in inside {
        assert!(far(&px[i], &[116, 128, 140, 255]) <= 1, "{:?}", px[i]);
    }
}

/// 塗りの木を使えないときは COLRv0 の層で描き、8 ビットの的へ層を直に重ねた色と 1 段以内になる。
#[test]
fn color_layers_keep_their_art_color_without_the_paint_tree() {
    let b = Bench::new();
    let mode = DWRITE_MEASURING_MODE_NATURAL;
    let art = std::cell::Cell::new(Vec::new());
    let px = run_pixels(&b, w!("Segoe UI Emoji"), '\u{1f600}', |painter, run| {
        let (brush, none) = (painter.brush.clone().into(), std::ptr::null());
        let angle = DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES;
        painter
            .glyph_run(AT, angle, mode, run, none, &brush)
            .expect("描く");
        art.set(vec![painter.translate(AT, run, None, mode).expect("層")]);
    });
    let layers = art.take().swap_remove(0);
    let want = b.raw_target(ComposeMode::U8, Matrix3x2::identity(), |_| {
        // SAFETY: 描いている最中の DC へ、次の `MoveNext` まで生きている層を描く。
        unsafe {
            loop {
                let mut more = BOOL(0);
                layers.MoveNext(&mut more).ok().expect("次の層");
                if !more.as_bool() {
                    break;
                }
                let mut current = std::ptr::null();
                layers.GetCurrentRun(&mut current).ok().expect("層");
                let layer = &(*current).base;
                let c = &layer.runColor;
                let color = ColorF {
                    r: c.r,
                    g: c.g,
                    b: c.b,
                    a: c.a,
                };
                let brush = b.brush(color, ComposeMode::U8);
                b.dc.DrawGlyphRun(AT, &layer.glyphRun, None, &brush, mode);
            }
        }
    });
    let want = want.as_chunks::<4>().0;
    let inside = interior(want);
    assert!(inside.len() > 200, "内側が在る");
    for i in inside {
        assert!(far(&want[i], &px[i]) <= 1, "{:?} {:?}", want[i], px[i]);
    }
}

/// 色つきの字形で終わる行の後も、DC の変換と的は呼び手の置いたまま（続く下線と印が行の絵に出る）。
#[test]
fn the_transform_and_target_are_restored_after_a_line_ending_with_art() {
    let b = Bench::new();
    let layout = b.layout(w!("MS Gothic"), "あ\u{1f600}", false);
    let world = scaled(2.0, -1.0);
    let brush = b.brush(TEXT, ComposeMode::F16);
    let mut after = None;
    b.raw_target(ComposeMode::F16, world, |row| {
        let at = Vector2 { x: 3.3, y: 2.6 };
        draw_layout(&b.dc, &b.factory, row, &layout, at, &brush, world).expect("描く");
        let mut now = Matrix3x2::default();
        let mut target = None;
        // SAFETY: 生きている DC の変換と的を、生きている局所の値へ読むだけ。
        unsafe {
            b.dc.GetTransform(&mut now);
            b.dc.GetTarget(&mut target);
        }
        after = Some((now, target, row.clone()));
    });
    let (now, target, row) = after.expect("描いた");
    assert_eq!(now, world);
    let same = |a: &ID2D1Image| a.cast::<IUnknown>().ok() == row.cast::<IUnknown>().ok();
    assert!(target.is_some_and(|t| same(&t)), "的は行の絵");
}

/// 走りの途中で失敗しても、DC の変換と的は呼び手の置いたまま。
#[test]
fn a_failed_run_still_restores_the_transform_and_target() {
    let b = Bench::new();
    let (world, brush) = (scaled(2.0, -1.0), b.brush(TEXT, ComposeMode::F16));
    for text in ["漢", FACE] {
        let layout = b.layout(w!("MS Gothic"), text, true);
        let mut after = None;
        b.raw_target(ComposeMode::F16, world, |row| {
            let at = Vector2 { x: 3.3, y: 2.6 };
            FAIL_RUN.set(true);
            let drawn = draw_layout(&b.dc, &b.factory, row, &layout, at, &brush, world);
            FAIL_RUN.set(false);
            let mut now = Matrix3x2::default();
            let mut target = None;
            // SAFETY: 生きている DC の変換と的を、生きている局所の値へ読むだけ。
            unsafe {
                b.dc.GetTransform(&mut now);
                b.dc.GetTarget(&mut target);
            }
            after = Some((drawn, now, target, row.clone()));
        });
        let (drawn, now, target, row) = after.expect("描いた");
        assert!(drawn.is_err(), "{text}: 失敗が返る");
        assert_eq!(now, world, "{text}");
        let same = |a: &ID2D1Image| a.cast::<IUnknown>().ok() == row.cast::<IUnknown>().ok();
        assert!(target.is_some_and(|t| same(&t)), "{text}: 的は行の絵");
    }
}

/// 右から左の走りの中の色つきの字形と、その上の区間の色と打ち消し線は、`U8` の直描きと 1 段以内
/// （線の縁の混ぜの出る 2 行までを除く）。
#[test]
fn art_in_a_right_to_left_line_and_under_decorations_matches_the_u8_draw() {
    let b = Bench::new();
    let text = "\u{633}\u{1f600}\u{645}";
    let struck = DWRITE_TEXT_RANGE {
        startPosition: 1,
        length: 2,
    };
    for (rtl, decorated) in [(true, false), (false, true), (true, true)] {
        let layout = b.layout(w!("Segoe UI"), text, false);
        if rtl {
            // SAFETY: 生きている行の向きを替えるだけ。
            unsafe { layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT) }
                .ok()
                .expect("向き");
            // SAFETY: 生きている行の幅を替えるだけ（右寄せの行を的に収める）。
            unsafe { layout.SetMaxWidth(140.0) }.ok().expect("幅");
        }
        let draw = |mode, by| {
            if decorated {
                let brush = b.brush(EFFECT, mode);
                // SAFETY: 生きている行へ効果と線を付けるだけ。
                unsafe {
                    layout.SetDrawingEffect(&brush, struck).ok().expect("効果");
                    layout.SetStrikethrough(true, struck).ok().expect("線");
                }
            }
            b.pixels(&layout, mode, by, scaled(2.0, -1.0))
        };
        let u8_art = draw(ComposeMode::U8, By::D2d);
        let f16 = draw(ComposeMode::F16, By::Renderer);
        let what = format!("右から左={rtl} 飾り={decorated}");
        let effect = |p: &&[u8; 4]| far(p, &[26, 77, 179, 255]) <= 1;
        let opaque = |p: &[u8; 4]| p[3] == 255;
        assert!(u8_art.iter().filter(|p| opaque(p)).count() > 500, "{what}");
        if decorated {
            let lines = f16.iter().filter(effect).count();
            assert!(lines > 20, "{what}: 線の色 {lines}");
        }
        let mut rows: Vec<usize> = (u8_art.iter().zip(&f16).enumerate())
            .filter(|(_, (u, f))| opaque(u) && opaque(f) && far(u, f) > 1)
            .map(|(i, _)| i / SIZE.0 as usize)
            .collect();
        rows.dedup();
        let allowed = if decorated { 2 } else { 0 };
        assert!(rows.len() <= allowed, "{what}: 外れた画素の行 {rows:?}");
    }
}

#[test]
fn the_receiver_is_send_sync_static() {
    fn assert_bounds<T: Send + Sync + 'static>() {}
    assert_bounds::<ArtRenderer>();
}

fn poison<T>(lock: &std::sync::Mutex<T>) {
    let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = lock.lock();
        panic!("錠を毒にする");
    }));
    assert!(poisoned.is_err() && lock.is_poisoned());
}

/// 単色の字 1 つの行を `paint` で描き、結果と `error!` の件数を返す。
fn paint_one(
    paint: impl FnOnce(Arc<Painter>, &IDWriteTextLayout, Vector2) -> Result<()>,
) -> (Result<()>, usize) {
    let b = Bench::new();
    let layout = b.layout(w!("MS Gothic"), "漢", false);
    let (world, brush) = (scaled(1.0, 0.0), b.brush(TEXT, ComposeMode::F16));
    let mut out = None;
    b.raw_target(ComposeMode::F16, world, |row| {
        let painter = Painter::new(&b.dc, &b.factory, row, &brush, world).expect("描き手");
        let at = Vector2 { x: 3.3, y: 2.6 };
        out = Some(log_capture_kit::count_levels(|| {
            paint(Arc::new(painter), &layout, at)
        }));
    });
    let (result, counts) = out.expect("描いた");
    (result, counts.error)
}

#[test]
fn a_poisoned_art_lock_fails_in_the_receiver_and_the_caller() {
    let (result, errors) = paint_one(|painter, layout, at| {
        poison(&painter.art);
        draw_with(layout, painter, at)
    });
    assert!(result.is_err());
    assert_eq!(errors, 2, "受け手と呼び手が 1 行ずつ");
}

#[test]
fn an_art_lock_held_by_the_caller_fails_in_the_receiver_and_the_caller() {
    let (result, errors) = paint_one(|painter, layout, at| {
        let held = Arc::clone(&painter);
        let _held = held.art.try_lock().expect("錠を持つ");
        draw_with(layout, painter, at)
    });
    assert!(result.is_err());
    assert_eq!(errors, 2, "受け手と呼び手が 1 行ずつ");
}

#[test]
fn a_poisoned_failure_lock_fails_in_the_caller() {
    let (result, errors) = paint_one(|painter, layout, at| {
        poison(&painter.failure);
        draw_with(layout, painter, at)
    });
    assert!(result.is_err());
    assert_eq!(errors, 1, "呼び手が 1 行");
}

#[test]
fn a_healthy_painter_draws_without_errors() {
    let (result, errors) = paint_one(|painter, layout, at| draw_with(layout, painter, at));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(errors, 0);
}
