//! 字形の絵の使い回しの鍵と判定の検査。

use windows_core::HSTRING;
use wintf::com::shared::D2D1DeviceContext;
use wintf::ecs::GraphicsCore;

use super::super::super::pictures::GlyphClass;
use super::super::super::test_support::{live_diff_model_font, require_hardware};
use super::super::super::underline::{
    FAIL_ASKING, RowFaces, glyph_class, glyph_inks, paint_level, row_faces, with_part,
};
use super::super::MarkShift;
use crate::bindings::*;
use crate::draw::{FontCatalog, ResolvedFont, text_format};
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
        let found = self.fonts.family_for(&[font.to_owned()]);
        assert!(found.is_some(), "書体 {font} がこの機械に無い");
        let font = ResolvedFont::resolve(&live_diff_model_font(Some(font), Some(24)));
        let mode = WritingMode::HorizontalTb;
        let format = text_format(&self.factory, &self.fonts.pick(&font), mode).expect("書式");
        let wide = HSTRING::from(text);
        // SAFETY: 呼び出しの間だけ借りる文字列と、生きている書式から行を作るだけ。
        unsafe {
            self.factory
                .CreateTextLayout(wide.as_ptr(), wide.len() as u32, &format, 400.0, 40.0)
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
