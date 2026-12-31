//! 行の字の受け手の足し（的へ直に描く色つきの字形・単色の形・描き先の振り分け）の実 GPU の画素のテスト。

use std::mem::ManuallyDrop;

use super::*;

use super::super::fade::{LinePiece, ReplacedEffect, round_seams};

use crate::bindings::{
    D2D_SIZE_U, D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_MAP_OPTIONS_READ,
};
use windows_core::{HSTRING, w};
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::{ComposeMode, brush_color, intermediate_format, pixel_bytes, prepare_dc};
use wintf::ecs::types::ColorF;

const SIZE: (u32, u32) = (320, 320);
const EXTENT: D2D_SIZE_U = D2D_SIZE_U {
    width: SIZE.0,
    height: SIZE.1,
};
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
        self.brush_in(color, ComposeMode::U8)
    }

    fn brush_in(&self, color: ColorF, mode: ComposeMode) -> ID2D1SolidColorBrush {
        self.context
            .create_solid_color_brush(&brush_color(color, mode))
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
        self.raw_in(ComposeMode::U8, world, draw)
    }

    /// `mode` の透明な的へ `draw` で描いた生のバイト（行を詰める）。
    fn raw_in(
        &self,
        mode: ComposeMode,
        world: Matrix3x2,
        draw: impl FnOnce(&ID2D1Bitmap1),
    ) -> Vec<u8> {
        prepare_dc(&self.dc, mode);
        let row = self.target(mode);
        // SAFETY: 1 回の BeginDraw/EndDraw の間だけ描き、的を外す。
        unsafe {
            self.dc.SetTarget(&row);
            self.dc.BeginDraw();
            self.dc.Clear(None);
            self.dc.SetTransform(&world);
            draw(&row);
            self.dc.EndDraw(None, None).ok().expect("EndDraw");
            self.dc.SetTarget(None::<&ID2D1Image>);
        }
        self.read(mode, &row)
    }

    fn props(mode: ComposeMode, options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
        D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: intermediate_format(mode),
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: options,
            colorContext: ManuallyDrop::new(None),
        }
    }

    fn target(&self, mode: ComposeMode) -> ID2D1Bitmap1 {
        let props = Self::props(mode, D2D1_BITMAP_OPTIONS_TARGET);
        // SAFETY: 中身を渡さずに的の絵を作るだけ。
        unsafe { self.dc.CreateBitmap(EXTENT, None, 0, &props) }.expect("的")
    }

    /// 的でなくなった `bitmap` の生のバイト（行を詰める）。
    fn read(&self, mode: ComposeMode, bitmap: &ID2D1Bitmap1) -> Vec<u8> {
        let options = D2D1_BITMAP_OPTIONS_CANNOT_DRAW | D2D1_BITMAP_OPTIONS_CPU_READ;
        // SAFETY: 読む絵へ写して写像する。写像は Unmap まで有効。
        unsafe {
            let cpu = self
                .dc
                .CreateBitmap(EXTENT, None, 0, &Self::props(mode, options))
                .expect("読む絵");
            cpu.CopyFromBitmap(None, bitmap, None).ok().expect("写し");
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
                SIZE,
                layout,
                AT,
                &brush,
                world,
                color,
                None,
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

/// 見分けの筆の見本 1 つ（`mark` の区間に見分けの筆を差す）。
#[derive(Clone, Copy)]
struct Case {
    sample: Sample,
    mark: (u32, u32),
    underline: Option<(u32, u32)>,
    strike: Option<(u32, u32)>,
    /// 字ごとの後ろの字間（負で詰める）。
    spacing: f32,
}

const fn case(sample: Sample, mark: (u32, u32)) -> Case {
    Case {
        sample,
        mark,
        underline: None,
        strike: None,
        spacing: 0.0,
    }
}

fn range((start, length): (u32, u32)) -> DWRITE_TEXT_RANGE {
    DWRITE_TEXT_RANGE {
        startPosition: start,
        length,
    }
}

const PATHS: [ColorPath; 2] = [ColorPath::Direct, ColorPath::Art];

fn path_name(color: ColorPath) -> &'static str {
    match color {
        ColorPath::Direct => "U8 直に描く形",
        ColorPath::Art => "F16 絵に取り込む形",
        ColorPath::Mono => "単色の形",
    }
}

fn inked(pixel: &[u8]) -> bool {
    pixel.iter().any(|v| *v != 0)
}

/// 見分けの筆を差さずに描いた絵・残りの絵・字の絵・残りの絵に字の絵を不透明度 1 で重ねた絵。
struct Split {
    want: Vec<u8>,
    rest: Vec<u8>,
    picture: Vec<u8>,
    stacked: Vec<u8>,
    px: usize,
}

#[derive(Debug)]
struct Tally {
    /// 字の絵にだけインクがある画素。
    alone: usize,
    /// 残りの絵と字の絵の両方にインクがある画素。
    both: usize,
    /// 両方にインクがある画素の外で、重ねた絵が違う画素。
    stray: usize,
    /// 重ねた絵が違う画素。
    differing: usize,
}

impl Split {
    fn tally(&self) -> Tally {
        let mut t = Tally {
            alone: 0,
            both: 0,
            stray: 0,
            differing: 0,
        };
        let px = self.px;
        let pixels = self
            .want
            .chunks(px)
            .zip(self.rest.chunks(px))
            .zip(self.picture.chunks(px))
            .zip(self.stacked.chunks(px));
        for (((want, rest), picture), stacked) in pixels {
            let both = inked(rest) && inked(picture);
            t.alone += usize::from(inked(picture) && !inked(rest));
            t.both += usize::from(both);
            t.differing += usize::from(want != stacked);
            t.stray += usize::from(want != stacked && !both);
        }
        t
    }

    /// 字の絵の、装置の列 `edge` から右にあるインクの画素の数。
    fn picture_ink_from(&self, edge: usize) -> usize {
        self.picture
            .chunks(self.px)
            .enumerate()
            .filter(|(i, p)| i % SIZE.0 as usize >= edge && inked(p))
            .count()
    }
}

impl Bench {
    fn marked_layout(&self, c: &Case) -> IDWriteTextLayout {
        let layout = self.layout(&c.sample);
        let length = c.sample.text.encode_utf16().count() as u32;
        // SAFETY: 生きている行へ線と字間を付けるだけ。
        unsafe {
            if let Some(r) = c.strike {
                layout.SetStrikethrough(true, range(r)).ok().expect("線");
            }
            if c.spacing != 0.0 {
                layout
                    .cast::<IDWriteTextLayout1>()
                    .expect("字間の口")
                    .SetCharacterSpacing(0.0, c.spacing, 0.0, range((0, length)))
                    .ok()
                    .expect("字間");
            }
        }
        layout
    }

    /// 下線の矩形と、その区間の効果の筆（無ければ `None`）。
    fn underlines(
        &self,
        c: &Case,
        layout: &IDWriteTextLayout,
        k: f32,
    ) -> Vec<(D2D_RECT_F, Option<ID2D1Brush>)> {
        let Some(r) = c.underline else {
            return Vec::new();
        };
        super::super::underline::collect_underlines(layout, &[range(r)], k, (AT.x, AT.y))
            .expect("下線")
            .into_iter()
            .map(|line| {
                let s = crate::underline::stroke_rect(&line.raw);
                let rect = D2D_RECT_F {
                    left: s.left,
                    top: s.top,
                    right: s.right,
                    bottom: s.bottom,
                };
                (rect, line.brush)
            })
            .collect()
    }

    /// 見分けの筆を差さずに描き、次に見分けの筆を差して残りの絵と字の絵（`skip` なら描かない）へ振り分けて描く。
    fn split(&self, c: &Case, k: f32, color: ColorPath, skip: bool) -> Split {
        let mode = match color {
            ColorPath::Art => ComposeMode::F16,
            ColorPath::Direct | ColorPath::Mono => ComposeMode::U8,
        };
        let (layout, world) = (self.marked_layout(c), scaled(k));
        let text = self.brush_in(TEXT, mode);
        let plain: ID2D1Brush = text.clone().into();
        let want = self.raw_in(mode, world, |row| {
            draw_layout_as(
                &self.dc,
                &self.factory,
                row,
                SIZE,
                &layout,
                AT,
                &text,
                world,
                color,
                None,
            )
            .expect("描く");
            for (rect, brush) in self.underlines(c, &layout, k) {
                // SAFETY: 描いている最中の DC へ、生きている筆で矩形を塗る。
                unsafe {
                    self.dc
                        .FillRectangle(&rect, brush.as_ref().unwrap_or(&plain))
                };
            }
        });
        let marker = self.brush_in(TEXT, mode);
        let marker_id = marker.cast::<IUnknown>().expect("筆の同一性");
        // SAFETY: 生きている行の区間へ生きている筆を差す。
        unsafe { layout.SetDrawingEffect(&marker, range(c.mark)) }
            .ok()
            .expect("見分けの筆");
        let (rest, picture) = (self.target(mode), self.target(mode));
        prepare_dc(&self.dc, mode);
        // SAFETY: 1 回の BeginDraw の中で 2 枚の的を透明に消し、残りの絵を的にする。
        unsafe {
            self.dc.SetTarget(&picture);
            self.dc.BeginDraw();
            self.dc.Clear(None);
            self.dc.SetTarget(&rest);
            self.dc.Clear(None);
            self.dc.SetTransform(&world);
        }
        let to = if skip {
            GlyphTarget::Skip
        } else {
            GlyphTarget::Picture(&picture)
        };
        let struck = draw_layout_split(
            &self.dc,
            &self.factory,
            &rest,
            SIZE,
            &layout,
            AT,
            &text,
            world,
            color,
            &[(&marker, to)],
        )
        .expect("振り分けて描く");
        let piece = |rect: D2D_RECT_F, transform: Matrix3x2, brush: ID2D1Brush| LinePiece {
            mark: (brush.cast::<IUnknown>().ok() == Some(marker_id.clone())).then_some(0),
            before: ReplacedEffect::None,
            pen: None,
            rect,
            transform,
            brush,
        };
        let mut pieces: Vec<LinePiece> = struck
            .into_iter()
            .map(|line| piece(line.rect, line.transform, line.brush))
            .collect();
        pieces.extend(
            self.underlines(c, &layout, k)
                .into_iter()
                .map(|(rect, brush)| piece(rect, world, brush.unwrap_or_else(|| plain.clone()))),
        );
        round_seams(&mut pieces, true);
        for p in &pieces {
            // SAFETY: 描いている最中の DC の的を同じ寸の生きている絵へ替え、生きている筆で矩形を塗り、変換を戻す。
            unsafe {
                self.dc
                    .SetTarget(if p.mark.is_some() { &picture } else { &rest });
                self.dc.SetTransform(&p.transform);
                self.dc.FillRectangle(&p.rect, &p.brush);
                self.dc.SetTransform(&world);
            }
        }
        // SAFETY: 描き終えて的を外す。
        unsafe {
            self.dc.EndDraw(None, None).ok().expect("EndDraw");
            self.dc.SetTarget(None::<&ID2D1Image>);
        }
        let stacked = self.raw_in(mode, Matrix3x2::identity(), |_| {
            for p in [&rest, &picture] {
                let image: &ID2D1Image = p;
                // SAFETY: 描いている最中の DC へ、的でない生きている絵を 1:1 に重ねる。
                unsafe {
                    self.dc.DrawImage(
                        image,
                        None,
                        None,
                        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    )
                };
            }
        });
        Split {
            want,
            rest: self.read(mode, &rest),
            picture: self.read(mode, &picture),
            stacked,
            px: pixel_bytes(mode) as usize,
        }
    }
}

/// 字の箱の右の辺より 1 列右の装置の列。
fn right_of_box(layout: &IDWriteTextLayout, index: u32, k: f32) -> usize {
    let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
    // SAFETY: 生きている行の字の箱を、生きている局所の値へ書かせるだけ。
    unsafe { layout.HitTestTextPosition(index, false, &mut x, &mut y, &mut m) }
        .ok()
        .expect("字の箱");
    ((AT.x + m.left + m.width) * k - 1.0).ceil() as usize + 1
}

/// 見分けの筆の走りは字の絵にだけ入り（描かない先なら描かれず）、重ねると見分けの筆を差さずに描いた絵とバイトで同じ。
/// 斜体で隣の箱へはみ出すインクも字の絵が持つ。
#[test]
#[ignore = "real GPU"]
fn marked_glyph_runs_land_only_in_their_picture_and_stack_back_byte_for_byte() {
    let b = Bench::real_gpu();
    let mut failed = Vec::new();
    let strict = [
        case(sample("MS Gothic", 24.0, "あいうえお"), (2, 1)),
        case(sample("Segoe UI Emoji", 24.0, EMOJI), (2, 2)),
    ];
    let slanted = case(
        Sample {
            italic: true,
            ..sample("Segoe UI", 24.0, "Wafj f")
        },
        (2, 1),
    );
    for color in PATHS {
        for k in SCALES {
            let at = |c: &Case| {
                format!(
                    "{} {} k={k} {}",
                    path_name(color),
                    c.sample.font,
                    c.sample.text
                )
            };
            for c in &strict {
                let s = b.split(c, k, color, false);
                let t = s.tally();
                if t.alone == 0 || t.both != 0 || t.differing != 0 {
                    failed.push(format!("{}: {t:?}", at(c)));
                }
                let skipped = b.split(c, k, color, true);
                if skipped.picture.iter().any(|v| *v != 0) || skipped.rest != s.rest {
                    failed.push(format!("{}: 描かない先の走りが描かれた", at(c)));
                }
            }
            let s = b.split(&slanted, k, color, false);
            let t = s.tally();
            let edge = right_of_box(&b.marked_layout(&slanted), slanted.mark.0, k);
            let overhang = s.picture_ink_from(edge);
            if t.alone == 0 || t.stray != 0 || overhang == 0 {
                failed.push(format!("{}: {t:?} はみ出し {overhang}", at(&slanted)));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 字間を詰めてインクを画素で重ねた行で、重ねた絵が違うのはインクが重なった画素だけ。
#[test]
#[ignore = "real GPU"]
fn tightly_spaced_marked_glyphs_differ_only_where_ink_overlaps() {
    let b = Bench::real_gpu();
    let tight = Case {
        spacing: -6.0,
        ..case(sample("Segoe UI", 24.0, "AVAVA"), (2, 1))
    };
    let mut failed = Vec::new();
    for color in PATHS {
        for k in SCALES {
            let t = b.split(&tight, k, color, false).tally();
            if t.alone == 0 || t.both == 0 || t.stray != 0 {
                failed.push(format!("{} k={k}: {t:?}", path_name(color)));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 下線と打ち消し線の区間の途中の 1 字に見分けの筆を差しても、重ねると見分けの筆を差さずに描いた絵とバイトで同じ
/// （拡大率 1.25・端数の原点で、継ぎ目が装置の画素の途中に来る）。
#[test]
#[ignore = "real GPU"]
fn line_seams_around_a_marked_glyph_stack_back_byte_for_byte() {
    let b = Bench::real_gpu();
    let middle = case(sample("MS Gothic", 24.0, "あいうえお"), (2, 1));
    let lines = [
        (
            "下線",
            Case {
                underline: Some((0, 5)),
                ..middle
            },
        ),
        (
            "打ち消し線",
            Case {
                strike: Some((0, 5)),
                ..middle
            },
        ),
    ];
    let mut failed = Vec::new();
    for color in PATHS {
        for (what, c) in &lines {
            let t = b.split(c, 1.25, color, false).tally();
            if t.alone == 0 || t.differing != 0 {
                failed.push(format!("{what} {}: {t:?}", path_name(color)));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
