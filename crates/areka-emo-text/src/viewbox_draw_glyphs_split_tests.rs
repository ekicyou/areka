//! 行の字の受け手の足し（的へ直に描く色つきの字形・単色の形・描き先の振り分け）の実 GPU の画素のテスト。

use super::*;

use crate::bindings::{
    D2D_SIZE_U, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_MAP_OPTIONS_READ,
};
use windows_core::{HSTRING, w};
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::{ComposeMode, brush_color, intermediate_format, pixel_bytes, prepare_dc};
use wintf::ecs::types::ColorF;

const SIZE: (u32, u32) = (320, 320);
const AT: Vector2 = Vector2 { x: 3.3, y: 2.6 };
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

#[derive(Clone, Copy)]
struct Sample {
    font: &'static str,
    px: f32,
    text: &'static str,
    italic: bool,
    bold: bool,
    /// 区間 1..3 に効果の色、先頭から 2 単位に打ち消し線。
    decorated: bool,
    vertical: bool,
    emoji: bool,
}

const fn sample(font: &'static str, px: f32, text: &'static str) -> Sample {
    Sample {
        font,
        px,
        text,
        italic: false,
        bold: false,
        decorated: false,
        vertical: false,
        emoji: false,
    }
}

const EMOJI: &str = "\u{1f600}\u{1f34e}\u{1f308}";
const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";

/// 和文（12px の拡大率 1.0 は埋め込みの絵の字形）・カーニングのある欧文・斜体・太字・効果の色＋打ち消し線・
/// 絵文字・ZWJ の続き・縦書き。
fn samples() -> Vec<Sample> {
    let italic = |s: Sample| Sample { italic: true, ..s };
    let vertical = |s: Sample| Sample {
        vertical: true,
        ..s
    };
    let emoji = |s: Sample| Sample { emoji: true, ..s };
    vec![
        sample("MS Gothic", 12.0, "あいう漢字、かな。"),
        sample("MS Gothic", 24.0, "あgjAー、（x）漢"),
        sample("Yu Gothic UI", 16.0, "あg「A」ー漢"),
        sample("Segoe UI", 24.0, "AVATAR To Wafj"),
        italic(sample("Yu Gothic UI", 24.0, "あいfj")),
        italic(sample("MS Gothic", 24.0, "あいう")),
        italic(sample("MS Gothic", 12.0, "あいう")),
        italic(sample("Segoe UI", 24.0, "Wafj f")),
        Sample {
            bold: true,
            ..sample("MS Gothic", 24.0, "太字あA")
        },
        Sample {
            bold: true,
            ..sample("Segoe UI", 24.0, "Bold Wafj")
        },
        Sample {
            decorated: true,
            ..sample("MS Gothic", 24.0, "色と線あい")
        },
        emoji(sample("Segoe UI Emoji", 24.0, EMOJI)),
        emoji(sample("Yu Gothic UI", 24.0, "あ\u{1f600}g\u{1f34e}漢")),
        emoji(sample("Segoe UI Emoji", 24.0, FAMILY)),
        vertical(sample("MS Gothic", 24.0, "あg漢、（x）")),
        vertical(emoji(sample("Yu Gothic UI", 24.0, "あ\u{1f600}漢"))),
        vertical(italic(sample("Yu Gothic UI", 24.0, "あいう"))),
    ]
}

struct Bench {
    context: D2D1DeviceContext,
    dc: ID2D1DeviceContext,
    factory: IDWriteFactory2,
}

impl Bench {
    fn real_gpu() -> Self {
        let core = GraphicsCore::new().expect("実 GPU の装置");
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

    /// 書体が機械に無ければ理由つきで失敗する（代わりの書体で黙って比べない）。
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

    fn brush(&self, color: ColorF) -> ID2D1SolidColorBrush {
        self.context
            .create_solid_color_brush(&brush_color(color, ComposeMode::U8))
            .expect("筆")
            .as_interface::<ID2D1SolidColorBrush>()
            .clone()
    }

    fn layout(&self, s: &Sample) -> IDWriteTextLayout {
        self.require_font(s.font);
        let wide: Vec<u16> = s.text.encode_utf16().collect();
        let name = HSTRING::from(s.font);
        let (weight, style) = (
            if s.bold {
                DWRITE_FONT_WEIGHT_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            },
            if s.italic {
                DWRITE_FONT_STYLE_ITALIC
            } else {
                DWRITE_FONT_STYLE_NORMAL
            },
        );
        // SAFETY: 呼び出しの間だけ借りる文字列から書式と行を作り、生きている行へ効果と線を付けるだけ。
        unsafe {
            let format = self
                .factory
                .CreateTextFormat(
                    name.as_ptr(),
                    None,
                    weight,
                    style,
                    DWRITE_FONT_STRETCH_NORMAL,
                    s.px,
                    w!("ja-jp").as_ptr(),
                )
                .expect("書式");
            let mut size = (400.0, 40.0);
            if s.vertical {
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
            let layout = self
                .factory
                .CreateTextLayout(wide.as_ptr(), wide.len() as u32, &format, size.0, size.1)
                .expect("行");
            if s.decorated {
                let range = |start, length| DWRITE_TEXT_RANGE {
                    startPosition: start,
                    length,
                };
                let effect = self.brush(EFFECT);
                layout.SetStrikethrough(true, range(0, 2)).ok().expect("線");
                layout
                    .SetDrawingEffect(&effect, range(1, 2))
                    .ok()
                    .expect("効果");
            }
            layout
        }
    }

    /// `U8` の透明な的へ `draw` で描いた生のバイト（行を詰める）。
    fn raw(&self, world: Matrix3x2, draw: impl FnOnce(&ID2D1Bitmap1)) -> Vec<u8> {
        let props = |options| D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: intermediate_format(ComposeMode::U8),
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
        prepare_dc(&self.dc, ComposeMode::U8);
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
                SIZE.0 as usize * pixel_bytes(ComposeMode::U8) as usize,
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

    fn by_d2d(
        &self,
        layout: &IDWriteTextLayout,
        world: Matrix3x2,
        options: D2D1_DRAW_TEXT_OPTIONS,
    ) -> Vec<u8> {
        let brush = self.brush(TEXT);
        // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。
        self.raw(world, |_| unsafe {
            self.dc.DrawTextLayout(AT, layout, &brush, options)
        })
    }

    fn by_receiver(
        &self,
        layout: &IDWriteTextLayout,
        world: Matrix3x2,
        color: ColorPath,
    ) -> Vec<u8> {
        let brush = self.brush(TEXT);
        self.raw(world, |row| {
            draw_layout_as(
                &self.dc,
                &self.factory,
                row,
                layout,
                AT,
                &brush,
                world,
                color,
            )
            .expect("描く")
        })
    }
}

fn scaled(k: f32) -> Matrix3x2 {
    Matrix3x2 {
        m11: k,
        m22: k,
        m31: -1.0,
        m32: 1.0,
        ..Matrix3x2::identity()
    }
}

/// 不透明で、青と赤が大きく離れた画素の数（字の色と単色の効果の色には無い）。
fn colored(raw: &[u8]) -> usize {
    let px = raw.as_chunks::<4>().0;
    px.iter()
        .filter(|p| p[3] == 255 && p[0].abs_diff(p[2]) > 60)
        .count()
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

const SCALES: [f32; 2] = [1.0, 1.25];

/// 的へ直に描く形は、`U8` の `DrawTextLayout`（色つきの字のオプションあり）とバイトで同じ。
#[test]
#[ignore = "real GPU"]
fn direct_color_glyphs_match_the_u8_draw_text_layout_byte_for_byte() {
    let b = Bench::real_gpu();
    let mut failed = Vec::new();
    for s in samples() {
        let layout = b.layout(&s);
        for k in SCALES {
            let what = format!(
                "{} {}px k={k} 縦書き={} {}",
                s.font, s.px, s.vertical, s.text
            );
            let want = b.by_d2d(&layout, scaled(k), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            assert!(want.iter().any(|v| *v != 0), "{what}: 墨が出る");
            if s.emoji {
                assert!(colored(&want) > 50, "{what}: 色つきで出る");
            }
            let ours = b.by_receiver(&layout, scaled(k), ColorPath::Direct);
            let n = differing(&want, &ours);
            if n != 0 {
                failed.push(format!("{what}: 違う画素 {n}"));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 単色の形は、色つきの字のオプションなしの `DrawTextLayout` とバイトで同じ（絵文字も単色で出る）。
#[test]
#[ignore = "real GPU"]
fn mono_glyphs_match_the_draw_text_layout_without_color_fonts_byte_for_byte() {
    let b = Bench::real_gpu();
    let mut failed = Vec::new();
    for s in samples() {
        let layout = b.layout(&s);
        for k in SCALES {
            let what = format!(
                "{} {}px k={k} 縦書き={} {}",
                s.font, s.px, s.vertical, s.text
            );
            let want = b.by_d2d(&layout, scaled(k), D2D1_DRAW_TEXT_OPTIONS_NONE);
            assert!(want.iter().any(|v| *v != 0), "{what}: 墨が出る");
            if s.emoji {
                assert_eq!(colored(&want), 0, "{what}: 単色で出る");
            }
            let ours = b.by_receiver(&layout, scaled(k), ColorPath::Mono);
            let n = differing(&want, &ours);
            if n != 0 {
                failed.push(format!("{what}: 違う画素 {n}"));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
