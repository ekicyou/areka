//! 薄れている途中の字の焼く回数・覚えの寿命・見分けの筆の後始末のテスト。

use super::FAIL_RECORDING;
use super::ViewboxExecutor;
use super::fade::ReplacedEffect;
use super::render::LineDraw;
use super::test_support::{Rig, build, geo_model, glyph_items};
use crate::draw::ResolvedFont;
use crate::look::StyleTable;
use crate::region::TextRegion;
use crate::viewbox::LineGlyphFade;
use crate::writing::WritingMode;

const MODE: WritingMode = WritingMode::HorizontalTb;

/// 既定の見た目が下線つきの書体（既定だけの行でも線を集める＝下線の集めの失敗の仕掛けが効く）。
fn underlined_font() -> ResolvedFont {
    let mut font = ResolvedFont::resolve(&geo_model(Some(10)));
    font.looks.default.underline = true;
    font
}

/// 「あいう」1 行の住人を `exec` で組んだ描きの部品。
fn draw_line(
    exec: &mut ViewboxExecutor,
    font: &ResolvedFont,
) -> Result<LineDraw, crate::TextLayerError> {
    let image = (60u32, 20u32);
    let region = TextRegion::resolve(&geo_model(Some(10)), image, MODE);
    let (canvas, _) = build(&glyph_items("あいう"), &region, MODE, 10.0);
    let format = exec.ensure_format(font, MODE).expect("書式が作れる");
    exec.line_draw(
        0,
        &canvas.residents[0],
        &format,
        font,
        MODE,
        &StyleTable::default(),
        1.0,
        0.0,
        None,
    )
    .map(|draw| draw.expect("字のある行"))
}

fn fade_of(glyphs: Vec<(usize, f32)>) -> Vec<LineGlyphFade> {
    vec![LineGlyphFade { line: 0, glyphs }]
}

/// 同じ不透明度の字は 1 本の見分けの筆を共にし、差した字の境で下線が割れる。薄れている途中の字の無い行は筆を持たない。
#[test]
fn fading_glyphs_of_one_opacity_share_one_marker_brush() {
    let mut rig = Rig::new();
    let font = underlined_font();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");

    let plain = draw_line(&mut exec, &font).expect("描きの部品");
    assert!(
        plain.marks.is_empty(),
        "薄れている途中の字の無い行は筆を差さない"
    );
    assert_eq!(plain.strokes.len(), 1, "割れていない下線は 1 本");

    exec.set_line_fades(fade_of(vec![(0, 0.5), (2, 0.5)]));
    let marked = draw_line(&mut exec, &font).expect("描きの部品");
    assert_eq!(marked.marks.len(), 1, "同じ組・同じ差す前の効果は 1 本");
    assert_eq!(marked.marks[0].group, 0);
    assert_eq!(marked.marks[0].replaced, ReplacedEffect::None);
    assert_eq!(marked.strokes.len(), 3, "見分けの筆の境で下線が割れる");
    rig.keep(exec);
}

/// 見分けの筆を差した後で下線の集めが失敗しても、次の描きの下線の走りの数はフェードしなかった行と同じ。
#[test]
fn a_failure_after_marking_leaves_no_marker_for_the_next_draw() {
    let mut rig = Rig::new();
    let font = underlined_font();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let unfaded = draw_line(&mut exec, &font)
        .expect("描きの部品")
        .strokes
        .len();

    exec.set_line_fades(fade_of(vec![(1, 0.5)]));
    FAIL_RECORDING.set(true);
    let failed = draw_line(&mut exec, &font);
    FAIL_RECORDING.set(false);
    assert!(failed.is_err(), "下線の集めの失敗は Err");

    exec.set_line_fades(Vec::new());
    let next = draw_line(&mut exec, &font).expect("描きの部品");
    assert_eq!(next.strokes.len(), unfaded, "見分けの筆が行に残らない");
    rig.keep(exec);
}
