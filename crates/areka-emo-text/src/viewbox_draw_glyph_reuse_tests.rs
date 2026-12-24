//! 字形の絵の使い回しの鍵・焼いて置いた絵の画素（実 GPU）・判定の検査。

use std::mem::ManuallyDrop;
use std::ops::Range;
use std::sync::Arc;

use windows_core::{BOOL, HSTRING, Interface};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::{ComposeMode, brush_color, prepare_dc};
use wintf::ecs::types::ColorF;

use super::super::super::ViewboxExecutor;
use super::super::super::pictures::{
    Fault, GlyphClass, GlyphKey, GlyphKind, LayerPictures, SharedPictures,
};
use super::super::super::record::{REUSE_OFF, target_props};
use super::super::super::test_support::{
    Rig, choice_canvas_from, colored, differs, draw_offscreen, draw_offscreen_raw, glyph_items,
    layout_frame, live_diff_model_font, require_hardware, same_pixels, switches,
};
use super::super::super::underline::{
    ASKED, FAIL_ASKING, RowFaces, class_of_parts, glyph_class, glyph_inks, paint_level, row_faces,
};
use super::super::{ColorPath, MarkShift, Painter, draw_layout_as};
use super::{Ink, KEYS, RUNS, Reuse, Unit, ink_rect};
use crate::bindings::*;
use crate::canvas::{
    ChoiceLineContent, ChoiceRowSegment, ContentCanvas, GlyphRunContent, HighlightPaint,
    ResidentContent,
};
use crate::draw::{DWriteMetrics, FontCatalog, ResolvedFont, text_format};
use crate::layout::{VisibleWindow, WrapPlan};
use crate::look::{StyleTable, TextLook};
use crate::region::{ScaleContract, TextRegion};
use crate::state::TextLayerConfig;
use crate::surface::TextSurface;
use crate::viewbox::{GlyphPose, LineGlyphFade, PosedGlyph, PxRect};
use crate::writing::WritingMode;

const EMOJI_FONT: &str = "Segoe UI Emoji";

struct Bench {
    context: D2D1DeviceContext,
    factory: IDWriteFactory2,
    fonts: FontCatalog,
}

impl Bench {
    fn new() -> Self {
        let core = GraphicsCore::new().expect("実 GPU の装置");
        require_hardware(&core);
        let factory = core.dwrite_factory().expect("dwrite");
        let factory = factory.as_interface::<IDWriteFactory2>().clone();
        Bench {
            context: core
                .d2d_device()
                .expect("d2d")
                .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .expect("dc"),
            fonts: FontCatalog::new(&factory).expect("書体の一覧"),
            factory,
        }
    }

    /// 塗りの木の段と、塗りの木を頼まない聞き方。
    fn levels(&self) -> [Option<DWRITE_PAINT_FEATURE_LEVEL>; 2] {
        let level = paint_level(self.context.as_interface(), &self.factory);
        assert!(level.is_some(), "塗りの木を頼めない機械");
        [level, None]
    }

    fn layout(&self, font: &str, text: &str) -> IDWriteTextLayout {
        self.layout_in(font, text, WritingMode::HorizontalTb)
    }

    fn layout_in(&self, font: &str, text: &str, mode: WritingMode) -> IDWriteTextLayout {
        let found = self.fonts.family_for(&[font.to_owned()]);
        assert!(found.is_some(), "書体 {font} がこの機械に無い");
        let font = ResolvedFont::resolve(&live_diff_model_font(Some(font), Some(24)));
        let (wide, tall) = match mode {
            WritingMode::HorizontalTb => (400.0, 40.0),
            _ => (40.0, 400.0),
        };
        let format = text_format(&self.factory, &self.fonts.pick(&font), mode).expect("書式");
        let text = HSTRING::from(text);
        // SAFETY: 呼び出しの間だけ借りる文字列と、生きている書式から行を作るだけ。
        unsafe {
            self.factory
                .CreateTextLayout(text.as_ptr(), text.len() as u32, &format, wide, tall)
        }
        .expect("行")
    }

    /// 2 つの走査の同じ答えと、種類を引いた字形ごとの答え。
    fn scan(
        &self,
        layout: &IDWriteTextLayout,
        paint: Option<DWRITE_PAINT_FEATURE_LEVEL>,
    ) -> (RowFaces, Vec<GlyphClass>) {
        let (origin, mut asked) = ((0.0, 0.0), Vec::new());
        let faces = row_faces(layout, 1.0, origin, &mut |face, glyph| {
            let class = glyph_class(&self.factory, face, glyph, paint);
            asked.push(class);
            class
        })
        .expect("走査");
        let (mut again, shift) = (Vec::new(), MarkShift::default());
        let (dc, factory) = (self.context.as_interface(), &self.factory);
        let (_, inked) = glyph_inks(
            dc,
            factory,
            layout,
            1.0,
            origin,
            &shift,
            &[],
            &mut |f, g| {
                let class = glyph_class(factory, f, g, paint);
                again.push(class);
                class
            },
        )
        .expect("インクの走査");
        assert_eq!((inked, &again), (faces, &asked), "2 つの走査の答えが同じ");
        (faces, asked)
    }
}

#[test]
fn a_digit_row_in_the_emoji_font_has_no_color_and_an_emoji_row_has() {
    use GlyphClass::{Color, PaintTree, Plain};
    let b = Bench::new();
    for paint in b.levels() {
        // 塗りの木を頼まなければ、同じ字形を COLR の層で描く。
        let one = if paint.is_some() { PaintTree } else { Color };
        for (text, color, want) in [
            ("123", false, vec![Plain; 3]),
            ("12\u{1f600}34", true, vec![Plain, Plain, one]),
            ("\u{1f600}\u{1f34e}", true, vec![one]),
        ] {
            let (faces, asked) = b.scan(&b.layout(EMOJI_FONT, text), paint);
            let bitmap = false;
            let want_faces = RowFaces {
                bitmap,
                color,
                edged: false,
            };
            assert_eq!(faces, want_faces, "{text} {paint:?}");
            assert_eq!(asked, want, "{text} {paint:?}: 色つきが見つかるまで引く");
        }
    }
}

#[test]
fn a_row_of_a_font_without_color_asks_nothing() {
    let b = Bench::new();
    for font in ["MS Gothic", "Yu Gothic UI"] {
        let (faces, asked) = b.scan(&b.layout(font, "あ12漢"), b.levels()[0]);
        assert_eq!(faces, RowFaces::default(), "{font}");
        assert_eq!(asked, [], "{font}");
    }
}

/// 聞けない字形は確かめていない形式で、行は色つきと見る。
#[test]
fn a_glyph_that_cannot_be_asked_is_unproven_and_colors_the_row() {
    let b = Bench::new();
    let layout = b.layout(EMOJI_FONT, "123");
    FAIL_ASKING.set(true);
    let (faces, asked) = b.scan(&layout, b.levels()[0]);
    FAIL_ASKING.set(false);
    assert_eq!(asked, [GlyphClass::Unproven]);
    assert!(faces.color);
}

#[test]
fn a_glyph_is_reusable_only_when_every_color_part_is_a_proven_format() {
    use GlyphClass::{Color, PaintTree, Plain, Unproven};
    let class = class_of_parts;
    let (outline, layers, tree) = (
        DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
        DWRITE_GLYPH_IMAGE_FORMATS_COLR,
        DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE,
    );
    assert_eq!(class(&[]), Plain);
    assert_eq!(class(&[outline, DWRITE_GLYPH_IMAGE_FORMATS_CFF]), Plain);
    assert_eq!(class(&[outline, layers, outline]), Color);
    assert_eq!(class(&[tree]), PaintTree);
    for parts in [
        [tree, tree],
        [tree, outline],
        [outline, tree],
        [layers, tree],
    ] {
        assert_eq!(class(&parts), Color, "{parts:?}");
    }
    for unproven in [
        DWRITE_GLYPH_IMAGE_FORMATS_SVG,
        DWRITE_GLYPH_IMAGE_FORMATS_PNG,
        DWRITE_GLYPH_IMAGE_FORMATS_JPEG,
        DWRITE_GLYPH_IMAGE_FORMATS_TIFF,
        DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8,
    ] {
        assert_eq!(class(&[unproven, layers, outline]), Unproven);
        assert_eq!(class(&[layers, unproven]), Unproven);
    }
}

/// 走りの描きの呼び出し 1 回（鍵の材料）。
#[derive(Clone)]
struct Call {
    face: IDWriteFontFace,
    em: f32,
    glyphs: Vec<u16>,
    advances: Vec<f32>,
    offsets: Vec<DWRITE_GLYPH_OFFSET>,
    sideways: bool,
    bidi: u32,
    mode: DWRITE_MEASURING_MODE,
    origin: Vector2,
    turned: Matrix3x2,
    brush: [f32; 4],
    color: ColorPath,
    paint_tree: bool,
}

impl Call {
    fn with(&self, edit: impl FnOnce(&mut Call)) -> Call {
        let mut call = self.clone();
        edit(&mut call);
        call
    }

    /// `glyphs` の走りを組んで `read` に渡す。
    fn run<T>(&self, read: impl FnOnce(&DWRITE_GLYPH_RUN) -> T) -> T {
        assert_eq!(self.glyphs.len(), self.advances.len());
        assert_eq!(self.glyphs.len(), self.offsets.len());
        let mut run = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(Some(self.face.clone())),
            fontEmSize: self.em,
            glyphCount: self.glyphs.len() as u32,
            glyphIndices: self.glyphs.as_ptr(),
            glyphAdvances: self.advances.as_ptr(),
            glyphOffsets: self.offsets.as_ptr(),
            isSideways: BOOL::from(self.sideways),
            bidiLevel: self.bidi,
        };
        let out = read(&run);
        // SAFETY: 走りの持つ顔を 1 度だけ落とす。この後は走りを読まない。
        unsafe { ManuallyDrop::drop(&mut run.fontFace) };
        out
    }
}

impl Bench {
    /// 書体 `font` の字 `text`（1 文字ずつ字形 1 つ）を並べた走り。
    fn call(&self, font: &str, text: &str, (bold, italic): (bool, bool)) -> Call {
        let (mut fonts, mut index, mut exists) = (None, 0, BOOL(0));
        let weight = match bold {
            true => DWRITE_FONT_WEIGHT_BOLD,
            false => DWRITE_FONT_WEIGHT_NORMAL,
        };
        let style = match italic {
            true => DWRITE_FONT_STYLE_ITALIC,
            false => DWRITE_FONT_STYLE_NORMAL,
        };
        let chars: Vec<u32> = text.chars().map(u32::from).collect();
        let mut glyphs = vec![0; chars.len()];
        // SAFETY: 書体の集まりから顔と字形の番号を引くだけ。書き込み先は呼び出しの間生きている。
        let face = unsafe {
            let found = self.factory.GetSystemFontCollection(&mut fonts, false);
            found.ok().expect("書体の集まり");
            let fonts = fonts.expect("書体の集まり");
            let name = HSTRING::from(font);
            let found = fonts.FindFamilyName(name.as_ptr(), &mut index, &mut exists);
            found.ok().expect("書体の名前");
            assert!(exists.as_bool(), "書体 {font} がこの機械に無い");
            let family = fonts.GetFontFamily(index).expect("書体");
            let font = family.GetFirstMatchingFont(weight, DWRITE_FONT_STRETCH_NORMAL, style);
            let face = font.and_then(|f| f.CreateFontFace()).expect("顔");
            let count = chars.len() as u32;
            let found = face.GetGlyphIndices(chars.as_ptr(), count, glyphs.as_mut_ptr());
            found.ok().expect("字形");
            face
        };
        let count = glyphs.len();
        Call {
            face,
            em: 24.0,
            glyphs,
            advances: vec![30.0; count],
            offsets: vec![DWRITE_GLYPH_OFFSET::default(); count],
            sideways: false,
            bidi: 0,
            mode: DWRITE_MEASURING_MODE_NATURAL,
            origin: Vector2 { x: 80.3, y: 60.7 },
            turned: Matrix3x2 {
                m11: 1.25,
                m12: 0.0,
                m21: 0.0,
                m22: 1.25,
                m31: -1.0,
                m32: 1.0,
            },
            brush: [0.5, 0.4, 0.3, 1.0],
            color: ColorPath::Direct,
            paint_tree: true,
        }
    }

    fn brush(&self, [r, g, b, a]: [f32; 4]) -> ID2D1SolidColorBrush {
        let brush = self
            .context
            .create_solid_color_brush(&ColorF { r, g, b, a });
        brush
            .expect("筆")
            .as_interface::<ID2D1SolidColorBrush>()
            .clone()
    }

    fn painter(&self, call: &Call, row: &ID2D1Bitmap1) -> Painter {
        let (dc, brush) = (self.context.as_interface(), self.brush(call.brush));
        let world = Matrix3x2::identity();
        let mut painter = Painter::new(dc, &self.factory, row, &brush, world).expect("描き手");
        assert!(painter.paint.is_some(), "塗りの木を頼めない機械");
        if !call.paint_tree {
            painter.paint = None;
        }
        painter.canvas().expect("錠").color = call.color;
        painter
    }

    /// `part` の字形の単位の鍵（寸 `side` の行の絵へ描くとき）。
    fn key(
        &self,
        place: &LayerPictures,
        call: &Call,
        part: std::ops::Range<usize>,
        side: u32,
    ) -> Option<GlyphKey> {
        let dc: &ID2D1DeviceContext = self.context.as_interface();
        let size = D2D_SIZE_U {
            width: side,
            height: side,
        };
        // SAFETY: 生きている DC に、画素を渡さずに絵を作らせるだけ。
        let row = unsafe { dc.CreateBitmap(size, None, 0, &target_props(ComposeMode::U8)) };
        let painter = self.painter(call, &row.expect("絵"));
        let brush = painter.brush.clone().into();
        let (layer, turned) = (place.layer(), &call.turned);
        call.run(|run| painter.unit_key(layer, call.origin, turned, call.mode, run, part, &brush))
            .expect("鍵")
    }

    /// 走りを受け手の手順で描いた画素。
    fn shot(&self, call: &Call) -> Vec<u8> {
        let dc: &ID2D1DeviceContext = self.context.as_interface();
        draw_offscreen(dc, SHOT, || {
            let mut row = None;
            // SAFETY: 描いている最中の DC の的を読むだけ。書き込み先は局所の値。
            unsafe { dc.GetTarget(&mut row) };
            let row = row.expect("的").cast().expect("的の絵");
            let painter = self.painter(call, &row);
            let (brush, angle) = (
                painter.brush.clone().into(),
                DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES,
            );
            call.run(|run| {
                painter.glyph_run(call.origin, angle, call.mode, run, std::ptr::null(), &brush)
            })
            .expect("描く");
        })
    }
}

const SHOT: (u32, u32) = (200, 120);

fn place() -> LayerPictures {
    LayerPictures::new(&SharedPictures::default())
}

/// 画素を変えるものが 1 つでも違えば別の鍵になり、同じ呼び出しは同じ鍵になる。
#[test]
fn every_item_that_changes_pixels_makes_another_key() {
    let b = Bench::new();
    let place = place();
    let base = b.call(EMOJI_FONT, "\u{1f600}\u{1f34e}", (false, false));
    let look = |look| b.call(EMOJI_FONT, "\u{1f600}\u{1f34e}", look).face;
    let (bold, italic) = (look((true, false)), look((false, true)));
    let up = |v: &mut f32| *v = v.next_up();
    let calls = [
        ("同じ", base.clone()),
        ("太字", base.with(|c| c.face = bold)),
        ("斜体", base.with(|c| c.face = italic)),
        ("字形の番号", base.with(|c| c.glyphs[1] += 1)),
        ("大きさ", base.with(|c| up(&mut c.em))),
        ("送り", base.with(|c| up(&mut c.advances[0]))),
        ("終わりの送り", base.with(|c| up(&mut c.advances[1]))),
        ("ずれ x", base.with(|c| up(&mut c.offsets[1].advanceOffset))),
        (
            "ずれ y",
            base.with(|c| up(&mut c.offsets[1].ascenderOffset)),
        ),
        ("寝かせた字", base.with(|c| c.sideways = true)),
        ("右から左", base.with(|c| c.bidi = 1)),
        ("測り方", base.with(|c| c.mode += 1)),
        ("m11", base.with(|c| up(&mut c.turned.m11))),
        ("m12", base.with(|c| up(&mut c.turned.m12))),
        ("m21", base.with(|c| up(&mut c.turned.m21))),
        ("m22", base.with(|c| up(&mut c.turned.m22))),
        ("m31", base.with(|c| up(&mut c.turned.m31))),
        ("m32", base.with(|c| up(&mut c.turned.m32))),
        ("原点 x", base.with(|c| up(&mut c.origin.x))),
        ("原点 y", base.with(|c| up(&mut c.origin.y))),
        ("赤", base.with(|c| up(&mut c.brush[0]))),
        ("緑", base.with(|c| up(&mut c.brush[1]))),
        ("青", base.with(|c| up(&mut c.brush[2]))),
        ("不透明度", base.with(|c| c.brush[3] = 0.5)),
        ("F16", base.with(|c| c.color = ColorPath::Art)),
        ("COLR の層", base.with(|c| c.paint_tree = false)),
    ];
    let keys: Vec<_> = calls
        .iter()
        .map(|(what, call)| (what, b.key(&place, call, 0..2, 64).expect(what)))
        .collect();
    for (i, (a, x)) in keys.iter().enumerate() {
        for (c, y) in &keys[i + 1..] {
            assert_ne!(x, y, "{a}／{c}");
        }
    }
    let other = LayerPictures::new(&SharedPictures::default());
    assert_ne!(b.key(&other, &base, 0..2, 64).as_ref(), Some(&keys[0].1));
    let larger = b.key(&place, &base, 0..2, 100);
    assert_eq!(larger.as_ref(), Some(&keys[0].1), "行の絵の寸は入れない");
}

/// 字形 1 つの単位は、その字形だけを、前の送りの和だけ進んだ原点から描く走りと同じ鍵になる。
#[test]
fn a_glyph_of_a_run_has_the_key_of_that_glyph_drawn_alone() {
    let b = Bench::new();
    let place = place();
    let text = "\u{1f600}\u{1f34e}\u{1f308}";
    let run = b.call(EMOJI_FONT, text, (false, false)).with(|c| {
        c.advances = vec![30.1, 28.7, 31.3];
        c.offsets[2].advanceOffset = 0.25;
    });
    let alone = run.with(|c| {
        c.glyphs.drain(..2);
        c.offsets.drain(..2);
        c.advances = vec![99.0];
        c.origin.x += 30.1 + 28.7;
    });
    let want = b.key(&place, &alone, 0..1, 64).expect("鍵");
    assert_eq!(b.key(&place, &run, 2..3, 64), Some(want));
    assert_ne!(b.key(&place, &run, 0..1, 64), b.key(&place, &run, 1..2, 64));
}

/// 字形 1 つの走りの送りは、右から左の走りでも描く所を変えない（戻る幅は書体の持つ送り）ので、鍵に入れない。
#[test]
fn the_advance_of_a_lone_glyph_changes_neither_pixels_nor_the_key() {
    let b = Bench::new();
    let place = place();
    let u8 = ComposeMode::U8;
    for (bidi, sideways) in [(0, false), (1, false), (0, true), (1, true)] {
        let what = format!("bidi={bidi} 寝かせた字={sideways}");
        let call = |text| {
            let call = b.call(EMOJI_FONT, text, (false, false));
            let near = call.with(|c| (c.bidi, c.sideways) = (bidi, sideways));
            let far = near.with(|c| c.advances[0] += 7.3);
            [near, far]
        };
        let lone = call("\u{1f600}");
        let [want, got] = lone.each_ref().map(|c| b.shot(c));
        assert!(want.iter().any(|v| *v > 0), "{what}: 字が見える");
        same_pixels(&what, SHOT, u8, &want, &got);
        let [near, far] = lone.each_ref().map(|c| b.key(&place, c, 0..1, 64));
        assert!(near.is_some(), "{what}");
        assert_eq!(near, far, "{what}");
        let two = call("\u{1f600}\u{1f34e}");
        differs(&what, SHOT, u8, || two.each_ref().map(|c| b.shot(c)));
    }
}

/// 使い回せない走りと、字形ごとに分けられない右から左の走りは、鍵を持たない。
#[test]
fn a_unit_that_cannot_be_reused_has_no_key() {
    let b = Bench::new();
    let place = place();
    let base = b.call(EMOJI_FONT, "\u{1f600}\u{1f34e}", (false, false));
    let mono = base.with(|c| c.color = ColorPath::Mono);
    assert_eq!(b.key(&place, &mono, 0..2, 64), None, "単色の描き方");
    let back = base.with(|c| c.bidi = 1);
    assert_eq!(b.key(&place, &back, 0..1, 64), None, "右から左の 1 つ");
    assert!(b.key(&place, &back, 0..2, 64).is_some(), "右から左の全部");
    assert_eq!(b.key(&place, &base, 1..3, 64), None, "走りの外");
}

/// 行の字の見せ方（番号の範囲の字が途中）。
#[derive(Clone, Debug)]
enum Show {
    Settled,
    Fading(Range<usize>),
    Moving(Range<usize>),
}
use Show::{Fading, Moving, Settled};

/// 1 フレームの記録で増えた数。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Count {
    drawn: u64,
    placed: u64,
    /// 走りの色の部分を DirectWrite に聞いた回数。
    asked: u64,
    /// 受け手に届いた走り。
    runs: u64,
}

/// 描き手の本番の道で 1 行を描く足場。
struct Talk {
    rig: Rig,
    exec: ViewboxExecutor,
    surface: TextSurface,
    canvas: ContentCanvas,
    window: VisibleWindow,
    font: ResolvedFont,
    styles: StyleTable,
    writing: WritingMode,
    contract: ScaleContract,
    compose: ComposeMode,
}

impl Talk {
    fn new(font: &str, text: &str, writing: WritingMode, k: f32, compose: ComposeMode) -> Talk {
        let b = Bench::new();
        Talk::on(Rig::new(), &b, (300, 200), font, text, writing, k, compose)
    }

    /// 足場 `rig` の上に、画像の寸 `image` の区画を 1 つ足して組む。
    #[allow(clippy::too_many_arguments)]
    fn on(
        mut rig: Rig,
        b: &Bench,
        image: (u32, u32),
        font: &str,
        text: &str,
        writing: WritingMode,
        k: f32,
        compose: ComposeMode,
    ) -> Talk {
        b.layout(font, text);
        let model = live_diff_model_font(Some(font), Some(16));
        let font = ResolvedFont::resolve(&model);
        let region = TextRegion::resolve(&model, image, writing);
        let config = TextLayerConfig::default();
        let metrics = DWriteMetrics::new(&b.factory, &font, writing, &config).expect("送り幅");
        let items = glyph_items(text);
        let (count, wrap) = (items.len(), WrapPlan::CharByChar);
        let (lines, canvas, window) =
            layout_frame(&items, count, &region, writing, 16.0, &metrics, wrap);
        assert_eq!(lines.len(), 1, "1 行に収まる");
        let surface = rig.attach(image, k);
        require_hardware(rig.core());
        let mut exec = ViewboxExecutor::new(rig.core()).expect("描き手");
        exec.set_compose_mode(compose);
        Talk {
            rig,
            exec,
            surface,
            canvas,
            window,
            font,
            styles: StyleTable::default(),
            writing,
            contract: ScaleContract::new(k),
            compose,
        }
    }

    fn run(&self) -> &GlyphRunContent {
        match &self.canvas.residents[0].content {
            ResidentContent::GlyphRun(run) => run,
            other => panic!("字の行のはず: {other:?}"),
        }
    }

    /// `glyph` 番の字だけの選択肢にホバーの帯を敷く。
    fn hover(&mut self, glyph: usize) {
        let g = &self.run().glyphs[glyph];
        let inline_range = (g.inline_pos, g.inline_pos + g.advance);
        self.canvas = choice_canvas_from(&self.canvas, |run| ChoiceLineContent {
            run: run.clone(),
            segments: vec![ChoiceRowSegment {
                ordinal: 0,
                inline_range,
            }]
            .into(),
            hovered: Some(0),
            highlight: Some(HighlightPaint {
                fill: (105, 25, 25),
                text: (255, 255, 255),
            }),
            band_extent: 16.0,
            band_offset: 0.0,
        });
    }

    /// 番号の範囲 `glyphs` の字に飾りを付ける。
    fn dress(&mut self, glyphs: Range<usize>, edit: fn(&mut TextLook)) {
        let default = &self.font.looks.default;
        let mut look = default.clone();
        edit(&mut look);
        let id = self.styles.intern(&look, default);
        let ResidentContent::GlyphRun(run) = &mut self.canvas.residents[0].content else {
            panic!("字の行のはず");
        };
        for g in &mut Arc::make_mut(&mut run.glyphs)[glyphs] {
            g.style = id;
        }
    }

    fn render(&mut self, show: &Show) {
        let opacity = |i: usize| 1.0 / (i % 8 + 2) as f32;
        let (glyphs, moving) = match show.clone() {
            Settled => (Vec::new(), Vec::new()),
            Fading(at) => (at.map(|i| (i, opacity(i))).collect(), Vec::new()),
            Moving(at) => {
                let posed = at.map(|i| PosedGlyph {
                    glyph: i as u32,
                    opacity: opacity(i),
                    pose: GlyphPose {
                        offset: (3.0, 5.0),
                        tilt: 10.0,
                        center: (30.0, 30.0),
                    },
                });
                (Vec::new(), posed.collect())
            }
        };
        self.render_with(glyphs, moving);
    }

    /// 薄れている字（番号と不透明度）と動いている字を渡して描く。
    fn render_with(&mut self, glyphs: Vec<(usize, f32)>, moving: Vec<PosedGlyph>) {
        let line = 0;
        self.render_fades(vec![LineGlyphFade {
            line,
            glyphs,
            moving,
        }]);
    }

    /// 行ごとの途中の字を渡して描く。
    fn render_fades(&mut self, fades: Vec<LineGlyphFade>) {
        self.exec.set_line_fades(fades);
        let world = self.rig.tree_world();
        self.exec
            .render_styled(
                &self.canvas,
                &self.window,
                &self.font,
                self.writing,
                &self.contract,
                &mut self.surface,
                world,
                &self.styles,
            )
            .expect("描く");
    }

    fn show(&mut self, show: &Show) -> Count {
        let counts = |exec: &ViewboxExecutor| {
            let mut counts = (0, 0);
            exec.pictures()
                .tally(|store| counts = (store.glyphs_drawn, store.glyphs_placed));
            counts
        };
        let (before, records) = (counts(&self.exec), self.exec.stats().line_records);
        ASKED.set(0);
        RUNS.set(Some(Vec::new()));
        self.render(show);
        let runs = RUNS.take().map_or(0, |runs| runs.len() as u64);
        let records = self.exec.stats().line_records - records;
        assert_eq!(records, 1, "{show:?}: 行を記録する");
        let after = counts(&self.exec);
        Count {
            drawn: after.0 - before.0,
            placed: after.1 - before.1,
            asked: ASKED.get(),
            runs,
        }
    }

    /// 台詞の切れ目の後に、行を記録し直して見せる。
    fn show_again(&mut self, show: &Show) -> Count {
        self.exec.request_clear();
        self.exec.forget_lines = true;
        self.show(show)
    }

    /// 使い回さない前の手順で描いた画素と一致する。
    fn compare(&mut self, what: &str, show: &Show) {
        let what = format!("{what} {:?} {show:?}", self.compose);
        let (first, got) = (self.show_again(show), self.rig.read(&self.surface));
        let (again, twice) = (self.show_again(show), self.rig.read(&self.surface));
        REUSE_OFF.set(true);
        let (off, want) = (self.show_again(show), self.rig.read(&self.surface));
        REUSE_OFF.set(false);
        assert!(want.iter().any(|v| *v != 0), "{what}: 何か描く");
        assert!(first.placed > 0 && again.placed > 0, "{what}: 絵を置く");
        assert_eq!((off.drawn, off.placed), (0, 0), "{what}: 切った描き");
        let size = self.surface.size();
        for got in [got, twice] {
            // 読み戻しは、どちらの色空間でも 8 ビット。
            same_pixels(&what, size, ComposeMode::U8, &want, &got);
        }
    }

    fn end(self) -> Rig {
        let Talk { mut rig, exec, .. } = self;
        rig.keep(exec);
        rig
    }
}

/// 描き手の本番の 2 つの道（終わりの `fading` 字が途中の行と、落ち着いた同じ行）で受け手に届いた字形の鍵。
fn keys_of_both_paths(
    font: &str,
    text: &str,
    writing: WritingMode,
    k: f32,
    compose: ComposeMode,
    fading: usize,
) -> [Vec<GlyphKey>; 2] {
    let mut talk = Talk::new(font, text, writing, k, compose);
    let layer = place().layer();
    let count = talk.run().glyphs.len();
    let keys = [Fading(count - fading..count), Settled].map(|show| {
        KEYS.set(Some((layer, Vec::new())));
        talk.render(&show);
        KEYS.take().expect("集めた鍵").1
    });
    talk.end();
    keys
}

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const COMPOSES: [ComposeMode; 2] = [ComposeMode::U8, ComposeMode::F16];

fn scales_and_composes() -> impl Iterator<Item = (f32, ComposeMode)> {
    SCALES
        .into_iter()
        .flat_map(|k| COMPOSES.map(|compose| (k, compose)))
}

#[test]
fn a_horizontal_row_has_the_same_keys_while_fading_and_after() {
    for (font, text) in [
        ("MS Gothic", "あ\u{1f600}\u{1f34e}漢"),
        ("Yu Gothic UI", "12\u{1f600}34"),
        (EMOJI_FONT, "12\u{1f600}34\u{1f34e}\u{1f308}"),
    ] {
        for (k, compose) in scales_and_composes() {
            let writing = WritingMode::HorizontalTb;
            let [during, after] = keys_of_both_paths(font, text, writing, k, compose, 3);
            assert_eq!(after.len(), text.chars().count(), "{font} {k} {compose:?}");
            assert_eq!(during, after, "{font} {k} {compose:?}");
        }
    }
}

/// 縦書きの変換は走りの原点のまわりに回すので、途中で走りの先頭になる字形は、落ち着いた後と描く所が違う。
#[test]
fn a_vertical_row_shares_only_the_key_of_the_first_glyph_of_a_run() {
    for (k, compose) in scales_and_composes() {
        let what = format!("{k} {compose:?}");
        let text = "\u{1f600}\u{1f34e}\u{1f308}";
        let writing = WritingMode::VerticalRl;
        let [during, after] = keys_of_both_paths(EMOJI_FONT, text, writing, k, compose, 3);
        assert_eq!([during.len(), after.len()], [3, 3], "{what}");
        let one_run = after.iter().all(|key| key.transform == after[0].transform);
        assert!(one_run, "{what}: 落ち着いた行は 1 本の走り");
        assert_eq!(during[0], after[0], "{what}: 先頭");
        for i in [1, 2] {
            assert_ne!(during[i], after[i], "{what}: {i} つ目");
            let moved = GlyphKey {
                transform: after[i].transform,
                origin: after[i].origin,
                ..during[i].clone()
            };
            assert_eq!(moved, after[i], "{what}: 違うのは描く所だけ");
        }
    }
}

/// 数えた（描いた色つきの字形, 置いた絵）。
fn drawn_and_placed(count: Count) -> (u64, u64) {
    (count.drawn, count.placed)
}

/// 横書きでは、途中と落ち着いた後のどちらで覚えた絵も、もう片方で当たる。次の台詞でも当たる。
#[test]
fn a_horizontal_row_shares_its_pictures_between_the_two_paths() {
    for (font, text, emoji) in [
        ("MS Gothic", "あ\u{1f600}\u{1f34e}漢", 1..3),
        (EMOJI_FONT, "\u{1f600}\u{1f34e}\u{1f308}", 0..3),
    ] {
        let n = emoji.len() as u64;
        for (k, compose) in scales_and_composes() {
            let last = emoji.end - 1..emoji.end;
            for order in [
                [Fading(emoji.clone()), Settled],
                [Fading(last.clone()), Settled],
                [Moving(emoji.clone()), Settled],
                [Settled, Fading(emoji.clone())],
                [Settled, Moving(last)],
            ] {
                let mut talk = Talk::new(font, text, WritingMode::HorizontalTb, k, compose);
                let what = format!("{font} {k} {compose:?} {order:?}");
                let first = order
                    .each_ref()
                    .map(|show| drawn_and_placed(talk.show(show)));
                assert_eq!(first, [(n, n), (0, n)], "{what}");
                let next = order
                    .each_ref()
                    .map(|show| drawn_and_placed(talk.show_again(show)));
                assert_eq!(next, [(0, n); 2], "{what}: 次の台詞");
                talk.end();
            }
        }
    }
}

/// 縦書きでは、走りの先頭の字形だけが 2 つの道で当たり、先頭でない字形は道ごとに 1 回ずつ焼く。
#[test]
fn a_vertical_row_shares_the_picture_of_the_first_glyph_of_a_run() {
    // 1 本の走りで、字形どうしのインクが重ならない。
    let text = "1\u{fe0f}\u{20e3}2\u{fe0f}\u{20e3}";
    for (k, compose) in scales_and_composes() {
        for order in [
            [Fading(0..2), Settled],
            [Settled, Fading(0..2)],
            [Fading(1..2), Settled],
            [Settled, Moving(1..2)],
        ] {
            let mut talk = Talk::new(EMOJI_FONT, text, WritingMode::VerticalRl, k, compose);
            let what = format!("{k} {compose:?} {order:?}");
            let first = order
                .each_ref()
                .map(|show| drawn_and_placed(talk.show(show)));
            assert_eq!(first, [(2, 2), (1, 2)], "{what}");
            let next = order
                .each_ref()
                .map(|show| drawn_and_placed(talk.show_again(show)));
            assert_eq!(next, [(0, 2); 2], "{what}: 次の台詞");
            talk.end();
        }
    }
}

/// 色つきの字形の無い行は、落ち着いた `U8` では受け手を通らず、ほかでも使い回しを受け取らない（走りごとの 1 回しか聞かない）。
#[test]
fn a_row_without_color_glyphs_is_drawn_without_reuse() {
    for (font, text) in [("MS Gothic", "あ12漢"), (EMOJI_FONT, "123")] {
        for (compose, show) in COMPOSES
            .into_iter()
            .flat_map(|c| [Settled, Fading(1..2)].map(|show| (c, show)))
        {
            let what = format!("{font} {compose:?} {show:?}");
            let mut talk = Talk::new(font, text, WritingMode::HorizontalTb, 1.25, compose);
            let first = talk.show(&show);
            let digits = if font == EMOJI_FONT { 3 } else { 0 };
            assert_eq!(first.asked, first.runs + digits, "{what}");
            let next = talk.show_again(&show);
            assert_eq!(next.asked, next.runs, "{what}: 次の台詞");
            let direct = compose == ComposeMode::U8 && matches!(show, Settled);
            assert_eq!(next.runs == 0, direct, "{what}: 受け手に届く走り");
            assert_eq!(drawn_and_placed(next), (0, 0), "{what}");
            talk.end();
        }
    }
}

/// 全部の絵が当たる行は、色つきの字形について DirectWrite に聞かない（聞くのは単色の走りの描きだけ）。
#[test]
fn a_row_of_known_pictures_asks_nothing_about_its_color_glyphs() {
    for (font, text, plain_runs) in [
        ("MS Gothic", "あ\u{1f600}\u{1f34e}漢", 2),
        (EMOJI_FONT, "\u{1f600}\u{1f34e}\u{1f308}", 0),
    ] {
        for (compose, show) in COMPOSES
            .into_iter()
            .flat_map(|c| [Settled, Fading(1..2), Moving(1..2)].map(|show| (c, show)))
        {
            let what = format!("{font} {compose:?} {show:?}");
            let mut talk = Talk::new(font, text, WritingMode::HorizontalTb, 1.5, compose);
            assert!(talk.show(&show).asked > plain_runs, "{what}: 初めては聞く");
            let next = talk.show_again(&show);
            assert_eq!((next.drawn, next.asked), (0, plain_runs), "{what}");
            talk.end();
        }
    }
}

/// `U8` の帯の上の字は、行の絵でも残りの絵でも直に描く。帯の無い字の絵と `F16` では置く。
#[test]
fn a_hovered_emoji_is_not_placed_on_the_band_of_the_row_or_the_rest() {
    let text = "\u{1f600}\u{3000}\u{1f34e}";
    for writing in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        for (k, compose) in scales_and_composes() {
            for (show, banded) in [
                (Settled, true),
                (Fading(1..2), true),
                (Fading(2..3), false),
                (Moving(2..3), false),
            ] {
                let mut talk = Talk::new(EMOJI_FONT, text, writing, k, compose);
                talk.hover(2);
                let what = format!("{writing:?} {k} {compose:?} {show:?}");
                let got = [talk.show(&show), talk.show_again(&show)].map(drawn_and_placed);
                let want = match banded && compose == ComposeMode::U8 {
                    true => [(3, 1), (1, 1)],
                    false => [(2, 2), (0, 2)],
                };
                assert_eq!(got, want, "{what}");
                talk.compare(&what, &show);
                talk.end();
            }
        }
    }
}

/// 飾りのある行も、使い回さない前の手順（落ち着いた `U8` は `DrawTextLayout`）と同じ画素になる。
#[test]
fn a_decorated_emoji_row_keeps_its_pixels() {
    type Dress = fn(&mut Talk);
    let dresses: [(&str, Dress); 5] = [
        ("飾り無し", |_| {}),
        ("下線", |t| t.dress(0..5, |look| look.underline = true)),
        ("打ち消し線", |t| {
            t.dress(0..2, |look| look.strike = true)
        }),
        ("色", |t| t.dress(1..5, |look| look.color = (180, 70, 20))),
        ("帯", |t| t.hover(0)),
    ];
    for (i, writing) in [WritingMode::HorizontalTb, WritingMode::VerticalRl]
        .into_iter()
        .enumerate()
    {
        for (j, (what, dress)) in dresses.into_iter().enumerate() {
            for compose in COMPOSES {
                let k = SCALES[(i + j) % 4];
                // 間の空白で、縦書きでも絵文字が前の字に重ならない。
                let text = "あ\u{1f600}\u{3000}\u{1f34e}漢";
                let mut talk = Talk::new("MS Gothic", text, writing, k, compose);
                dress(&mut talk);
                for show in [Settled, Fading(1..4), Moving(3..4)] {
                    talk.compare(&format!("{what} {writing:?} {k}"), &show);
                }
                talk.end();
            }
        }
    }
}

/// 使い回しを切ると、`U8` の落ち着いた行は受け手を通らず、どの道でも種類を聞かず、何も覚えない。
#[test]
fn a_row_with_reuse_off_is_drawn_as_a_row_without_color_glyphs() {
    for (compose, show) in COMPOSES
        .into_iter()
        .flat_map(|c| [Settled, Fading(1..2)].map(|show| (c, show)))
    {
        let what = format!("{compose:?} {show:?}");
        let text = "あ\u{1f600}漢";
        let mut talk = Talk::new("MS Gothic", text, WritingMode::HorizontalTb, 1.0, compose);
        REUSE_OFF.set(true);
        let off = talk.show(&show);
        REUSE_OFF.set(false);
        let mut held = None;
        talk.exec
            .pictures()
            .tally(|store| held = Some(store.glyphs_held()));
        assert_eq!(held, Some((0, 0)), "{what}");
        assert_eq!(off.asked, off.runs, "{what}");
        let direct = compose == ComposeMode::U8 && matches!(show, Settled);
        assert_eq!(off.runs == 0, direct, "{what}: 受け手に届く走り");
        talk.end();
    }
}

#[path = "viewbox_draw_glyph_bake_tests.rs"]
mod bake;

#[path = "viewbox_draw_reuse_rows_tests.rs"]
mod rows;
