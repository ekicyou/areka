//! 字形の絵の使い回しの鍵・焼いて置いた絵の画素（実 GPU）・判定の検査。

use std::mem::ManuallyDrop;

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
use super::super::super::record::target_props;
use super::super::super::test_support::{
    Rig, colored, differs, draw_offscreen, draw_offscreen_raw, glyph_items, layout_frame,
    live_diff_model_font, require_hardware, same_pixels, switches,
};
use super::super::super::underline::{
    FAIL_ASKING, RowFaces, glyph_class, glyph_inks, paint_level, row_faces, with_part,
};
use super::super::{ColorPath, MarkShift, Painter, draw_layout_as};
use super::{Ink, KEYS, RUNS, Reuse, Unit, ink_rect};
use crate::bindings::*;
use crate::draw::{DWriteMetrics, FontCatalog, ResolvedFont, text_format};
use crate::layout::WrapPlan;
use crate::region::{ScaleContract, TextRegion};
use crate::state::TextLayerConfig;
use crate::viewbox::{LineGlyphFade, PxRect};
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
    use GlyphClass::{Color, Plain};
    let b = Bench::new();
    for paint in b.levels() {
        for (text, color, want) in [
            ("123", false, vec![Plain; 3]),
            ("12\u{1f600}34", true, vec![Plain, Plain, Color]),
            ("\u{1f600}\u{1f34e}", true, vec![Color]),
        ] {
            let (faces, asked) = b.scan(&b.layout(EMOJI_FONT, text), paint);
            let bitmap = false;
            assert_eq!(faces, RowFaces { bitmap, color }, "{text} {paint:?}");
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
    use GlyphClass::{Color, Plain, Unproven};
    let class = |parts: &[DWRITE_GLYPH_IMAGE_FORMATS]| {
        parts
            .iter()
            .fold(Plain, |class, part| with_part(class, *part))
    };
    let (outline, layers) = (
        DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
        DWRITE_GLYPH_IMAGE_FORMATS_COLR,
    );
    assert_eq!(class(&[]), Plain);
    assert_eq!(class(&[outline, DWRITE_GLYPH_IMAGE_FORMATS_CFF]), Plain);
    assert_eq!(class(&[outline, layers, outline]), Color);
    assert_eq!(class(&[DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE]), Color);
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

/// 描き手の本番の 2 つの道（終わりの `fading` 字が途中の行と、落ち着いた同じ行）で受け手に届いた字形の鍵。
fn keys_of_both_paths(
    font: &str,
    text: &str,
    writing: WritingMode,
    k: f32,
    fading: usize,
) -> [Vec<GlyphKey>; 2] {
    const IMAGE: (u32, u32) = (300, 200);
    let b = Bench::new();
    b.layout(font, text);
    let model = live_diff_model_font(Some(font), Some(16));
    let font = ResolvedFont::resolve(&model);
    let region = TextRegion::resolve(&model, IMAGE, writing);
    let config = TextLayerConfig::default();
    let metrics = DWriteMetrics::new(&b.factory, &font, writing, &config).expect("送り幅");
    let items = glyph_items(text);
    let count = items.len();
    let wrap = WrapPlan::CharByChar;
    let (lines, canvas, window) =
        layout_frame(&items, count, &region, writing, 16.0, &metrics, wrap);
    assert_eq!(lines.len(), 1, "1 行に収まる");

    let mut rig = Rig::new();
    let mut surface = rig.attach(IMAGE, k);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("描き手");
    exec.set_compose_mode(ComposeMode::F16);
    let contract = ScaleContract::new(k, None);
    let layer = place().layer();
    let glyphs = (count - fading..count).map(|i| (i, 1.0 / (i + 2) as f32));
    let fades = LineGlyphFade {
        line: 0,
        glyphs: glyphs.collect(),
        moving: Vec::new(),
    };
    let keys = [vec![fades], Vec::new()].map(|fades| {
        exec.set_line_fades(fades);
        KEYS.set(Some((layer, Vec::new())));
        let world = rig.tree_world();
        exec.render(
            &canvas,
            &window,
            &font,
            writing,
            &contract,
            &mut surface,
            world,
        )
        .expect("描く");
        KEYS.take().expect("集めた鍵").1
    });
    rig.keep(exec);
    keys
}

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

#[test]
fn a_horizontal_row_has_the_same_keys_while_fading_and_after() {
    for (font, text) in [
        ("MS Gothic", "あ\u{1f600}\u{1f34e}漢"),
        ("Yu Gothic UI", "12\u{1f600}34"),
        (EMOJI_FONT, "12\u{1f600}34\u{1f34e}\u{1f308}"),
    ] {
        for k in SCALES {
            let writing = WritingMode::HorizontalTb;
            let [during, after] = keys_of_both_paths(font, text, writing, k, 3);
            assert_eq!(after.len(), text.chars().count(), "{font} {k}");
            assert_eq!(during, after, "{font} {k}");
        }
    }
}

/// 縦書きの変換は走りの原点のまわりに回すので、途中で走りの先頭になる字形は、落ち着いた後と描く所が違う。
#[test]
fn a_vertical_row_shares_only_the_key_of_the_first_glyph_of_a_run() {
    for k in SCALES {
        let text = "\u{1f600}\u{1f34e}\u{1f308}";
        let [during, after] = keys_of_both_paths(EMOJI_FONT, text, WritingMode::VerticalRl, k, 3);
        assert_eq!([during.len(), after.len()], [3, 3], "{k}");
        let one_run = after.iter().all(|key| key.transform == after[0].transform);
        assert!(one_run, "{k}: 落ち着いた行は 1 本の走り");
        assert_eq!(during[0], after[0], "{k}: 先頭");
        for i in [1, 2] {
            assert_ne!(during[i], after[i], "{k}: {i} つ目");
            let moved = GlyphKey {
                transform: after[i].transform,
                origin: after[i].origin,
                ..during[i].clone()
            };
            assert_eq!(moved, after[i], "{k}: 違うのは描く所だけ");
        }
    }
}

#[path = "viewbox_draw_glyph_bake_tests.rs"]
mod bake;
