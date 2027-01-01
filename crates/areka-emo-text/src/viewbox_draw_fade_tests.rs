//! 薄れている途中の字の焼く回数・覚えの寿命・見分けの筆の後始末のテスト。

use std::sync::Arc;

use windows_core::{IUnknown, Interface};
use windows_numerics::Matrix3x2;
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::color::ComposeMode;

use super::FAIL_RECORDING;
use super::ViewboxExecutor;
use super::fade::{LinePiece, ReplacedEffect, line_pieces, round_seams};
use super::glyphs::StruckLine;
use super::nodes::RecordedLine;
use super::record::LineInput;
use super::render::LineDraw;
use super::test_support::{
    Rig, build, choice_canvas_from, draw_offscreen_in, geo_model, glyph_items,
    live_diff_model_font, table_with,
};
use crate::actor::test_support::physical;
use crate::bindings::{
    D2D_RECT_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    ID2D1Brush, ID2D1CommandList, ID2D1DeviceContext, ID2D1SolidColorBrush,
};
use crate::canvas::{ChoiceLineContent, ChoiceRowSegment, ContentCanvas, ResidentContent};
use crate::color::{ChoicePaint, MarkerPen};
use crate::draw::ResolvedFont;
use crate::inline_marker::MARKER_GLYPH;
use crate::layout::VisibleWindow;
use crate::look::StyleTable;
use crate::region::{ScaleContract, TextRegion};
use crate::viewbox::{GlyphPose, LineFade, LineGlyphFade, PosedGlyph, collect_lines};
use crate::writing::WritingMode;

const MODE: WritingMode = WritingMode::HorizontalTb;
/// 書き始めが区画の左上（[`geo_model`]）でも行が区画に入る縦書き。
const VERTICAL: WritingMode = WritingMode::VerticalLr;

/// 既定の見た目が下線つきの書体（既定だけの行でも線を集める＝下線の集めの失敗の仕掛けが効く）。
fn underlined_font() -> ResolvedFont {
    let mut font = ResolvedFont::resolve(&geo_model(Some(10)));
    font.looks.default.underline = true;
    font
}

const IMAGE: (u32, u32) = (60, 20);

fn image_of(mode: WritingMode) -> (u32, u32) {
    match mode {
        WritingMode::HorizontalTb => IMAGE,
        _ => (IMAGE.1, IMAGE.0),
    }
}

fn canvas_of(text: &str) -> (ContentCanvas, VisibleWindow) {
    row_of(text, MODE)
}

fn row_of(text: &str, mode: WritingMode) -> (ContentCanvas, VisibleWindow) {
    let region = TextRegion::resolve(&geo_model(Some(10)), image_of(mode), mode);
    build(&glyph_items(text), &region, mode, 10.0)
}

/// 定位置に居る動いている字。
fn at_home(glyphs: &[(u32, f32)]) -> Vec<PosedGlyph> {
    let pose = GlyphPose {
        offset: (0.0, 0.0),
        tilt: 0.0,
        center: (0.0, 0.0),
    };
    glyphs
        .iter()
        .map(|&(glyph, opacity)| PosedGlyph {
            glyph,
            opacity,
            pose,
        })
        .collect()
}

/// 「あいう」1 行の住人を `exec` で組んだ描きの部品。
fn draw_line(
    exec: &mut ViewboxExecutor,
    font: &ResolvedFont,
) -> Result<LineDraw, crate::TextLayerError> {
    let (canvas, _) = canvas_of("あいう");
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
    vec![LineGlyphFade {
        line: 0,
        glyphs,
        moving: Vec::new(),
    }]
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

/// 行の文字の位置 `position` の行の中の向きの座標（横書きは x）。
fn inline_at(layout: &crate::bindings::IDWriteTextLayout, position: u32) -> f32 {
    let (mut x, mut y) = (0.0, 0.0);
    let mut metrics = crate::bindings::DWRITE_HIT_TEST_METRICS::default();
    // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の値。
    unsafe { layout.HitTestTextPosition(position, false, &mut x, &mut y, &mut metrics) }
        .ok()
        .expect("HitTestTextPosition");
    x
}

/// 効果の境はカーニングを切るので、カーニングの組を違う組の見分けの筆で割った行は、割れた後ろの字を
/// 差す前の位置へ戻すずれを持つ。同じ組の筆なら割れず、ずれは空。
#[test]
fn splitting_a_kerned_pair_records_the_shift_back_to_the_unmarked_position() {
    let mut rig = Rig::new();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let model = areka_parsers::balloon::parse_str(
        "font.name,Segoe UI
font.height,24
",
        None,
    );
    let font = ResolvedFont::resolve(&model);
    let region = TextRegion::resolve(&model, (400, 40), MODE);
    let (canvas, _) = build(&glyph_items("To"), &region, MODE, 24.0);
    let format = exec.ensure_format(&font, MODE).expect("書式が作れる");
    let draw = |exec: &mut ViewboxExecutor, fades: Vec<(usize, f32)>| {
        exec.set_line_fades(fade_of(fades));
        exec.line_draw(
            0,
            &canvas.residents[0],
            &format,
            &font,
            MODE,
            &StyleTable::default(),
            1.0,
            0.0,
            None,
        )
        .expect("描きの部品")
        .expect("字のある行")
    };
    let plain = draw(&mut exec, Vec::new());
    let unmarked = inline_at(&plain.layout, 1);
    assert!(plain.shift.is_empty(), "筆を差さない行はずれを持たない");

    let together = draw(&mut exec, vec![(0, 0.5), (1, 0.5)]);
    assert!(
        together.shift.is_empty(),
        "同じ組の筆はカーニングを切らない"
    );

    let apart = draw(&mut exec, vec![(0, 0.5), (1, 0.25)]);
    let moved = inline_at(&apart.layout, 1);
    assert!(
        (moved - unmarked).abs() > 0.5,
        "前提: 違う筆の境で T–o のカーニングが切れる（{unmarked} → {moved}）"
    );
    let back = moved + apart.shift.at(1).x;
    assert!(
        (back - unmarked).abs() < 1e-3,
        "ずれで差す前の位置へ戻る（{back} ≠ {unmarked}）"
    );
    rig.keep(exec);
}

/// 1 行目を、行の鍵に `fades` の欄を入れて焼き分けの記録へ通す（描き手にも同じ字を渡す）。
fn record_fading(
    exec: &mut ViewboxExecutor,
    font: &ResolvedFont,
    styles: &StyleTable,
    row: &(ContentCanvas, VisibleWindow),
    k: f32,
    fades: Vec<(usize, f32)>,
) -> RecordedLine {
    record_row(exec, font, styles, row, MODE, k, fades, Vec::new())
}

/// [`record_fading`] の、書字の向きと動いている字も渡す形。
#[allow(clippy::too_many_arguments)]
pub(super) fn record_row(
    exec: &mut ViewboxExecutor,
    font: &ResolvedFont,
    styles: &StyleTable,
    (canvas, window): &(ContentCanvas, VisibleWindow),
    mode: WritingMode,
    k: f32,
    glyphs: Vec<(usize, f32)>,
    moving: Vec<PosedGlyph>,
) -> RecordedLine {
    let contract = ScaleContract::new(k);
    let format = exec.ensure_format(font, mode).expect("書式が作れる");
    let overhangs: Vec<_> = canvas
        .residents
        .iter()
        .enumerate()
        .map(|(i, r)| {
            exec.line_overhang(i, r, &format, font, mode, styles, k)
                .expect("はみ出し")
        })
        .collect();
    let size = physical(image_of(mode), k);
    let mut spec = collect_lines(canvas, k, &overhangs, 0, mode, size).swap_remove(0);
    spec.key.set_fade(LineFade::new(&glyphs, &moving));
    exec.set_line_fades(vec![LineGlyphFade {
        line: 0,
        glyphs,
        moving,
    }]);
    let input = LineInput {
        canvas,
        window,
        font,
        mode,
        contract: &contract,
        size,
        margined: false,
        format: &format,
        overhangs: &overhangs,
        styles,
    };
    exec.record_fade_line(&spec, &input, None)
        .expect("焼き分けの記録")
}

/// 1 回の記録で焼いた（残りの絵, 字の絵）の数。
fn bakes(
    exec: &mut ViewboxExecutor,
    font: &ResolvedFont,
    text: &str,
    fades: Vec<(usize, f32)>,
) -> (usize, usize) {
    let before = (
        exec.fade_pictures.rest_bakes,
        exec.fade_pictures.glyph_bakes,
    );
    record_fading(
        exec,
        font,
        &StyleTable::default(),
        &canvas_of(text),
        1.0,
        fades,
    );
    (
        exec.fade_pictures.rest_bakes - before.0,
        exec.fade_pictures.glyph_bakes - before.1,
    )
}

/// 焼くのは行の中身か組の分け方が変わったフレームだけ。組が減っただけなら残りの絵だけを焼く。
#[test]
fn pictures_are_baked_only_when_the_line_or_its_groups_change() {
    let mut rig = Rig::new();
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    assert_eq!(
        bakes(&mut exec, &font, "あい", vec![(1, 0.3)]),
        (1, 1),
        "字が足されたフレームは残りの絵 1＋組の数"
    );
    assert_eq!(
        bakes(&mut exec, &font, "あい", vec![(1, 0.6)]),
        (0, 0),
        "不透明度だけのフレームは焼かない"
    );
    assert_eq!(
        bakes(&mut exec, &font, "あいう", vec![(1, 0.9), (2, 0.2)]),
        (1, 2),
        "字が足されたフレームは全部焼く"
    );
    assert_eq!(
        bakes(&mut exec, &font, "あいう", vec![(2, 0.5)]),
        (1, 0),
        "字が薄れ切ったフレームは残りの絵だけ"
    );
    rig.keep(exec);
}

/// 動いている字は、姿も不透明度も焼く判断に効かない。落ち着いただけなら残りの絵だけを焼き、薄れているだけの字に
/// なったときと新しく現れたときは全部焼く。字の絵は、枠の重ならない字で共にする。
#[test]
fn moving_glyphs_are_baked_only_when_their_set_changes() {
    let mut rig = Rig::new();
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    for mode in [MODE, VERTICAL] {
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        let mut bakes = |text: &str, fades: &[(usize, f32)], moving: Vec<PosedGlyph>| {
            let before = exec.fade_bakes();
            let styles = StyleTable::default();
            let row = row_of(text, mode);
            record_row(
                &mut exec,
                &font,
                &styles,
                &row,
                mode,
                1.0,
                fades.to_vec(),
                moving,
            );
            let after = exec.fade_bakes();
            (after.0 - before.0, after.1 - before.1)
        };
        assert_eq!(
            bakes("あいう", &[], at_home(&[(0, 1.0), (1, 1.0), (2, 1.0)])),
            (1, 2),
            "残りの絵 1 と、隣だけが重なる 3 字の絵 2"
        );
        let mut posed = at_home(&[(0, 0.2), (1, 0.3), (2, 0.4)]);
        for g in &mut posed {
            g.pose.offset = (3.0, -2.5);
            g.pose.tilt = 12.0;
        }
        assert_eq!(
            bakes("あいう", &[], posed),
            (0, 0),
            "姿と濃さだけのフレーム"
        );
        assert_eq!(
            bakes("あいう", &[], at_home(&[(1, 1.0), (2, 1.0)])),
            (1, 0),
            "先頭の字が落ち着いたフレームは残りの絵だけ"
        );
        assert_eq!(
            bakes("あいう", &[(1, 0.5)], at_home(&[(2, 1.0)])),
            (1, 2),
            "動きだけが終わった字は薄れの組の絵へ移る"
        );
        assert_eq!(
            bakes("あいうえ", &[(1, 0.5)], at_home(&[(2, 1.0), (3, 1.0)])),
            (1, 3),
            "字が足されたフレームは全部焼く"
        );
        assert_eq!(
            bakes("あいうえ", &[], at_home(&[(3, 1.0)])),
            (1, 0),
            "薄れの組と動いている字が同時に落ち着いたフレームも残りの絵だけ"
        );
        rig.keep(exec);
    }
}

/// 動いている字は、不透明度も差す前の効果も同じでも 1 字ずつ別の見分けの筆を持ち、番号は薄れの組の後ろに続く。
/// 記録から戻った行には残らない。
#[test]
fn every_moving_glyph_has_its_own_marker_brush_until_recorded() {
    let mut rig = Rig::new();
    let font = underlined_font();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    exec.set_line_fades(vec![LineGlyphFade {
        line: 0,
        glyphs: vec![(2, 1.0)],
        moving: at_home(&[(0, 1.0), (1, 1.0)]),
    }]);
    let marked = draw_line(&mut exec, &font).expect("描きの部品");
    let parts: Vec<_> = marked.marks.iter().map(|m| m.group).collect();
    assert_eq!(parts, [0, 1, 2]);
    assert_eq!(marked.strokes.len(), 3, "字の境で下線が割れる");
    assert_ne!(marked.marks[1].brush, marked.marks[2].brush);

    let styles = StyleTable::default();
    let moving = at_home(&[(0, 1.0), (1, 1.0)]);
    let row = canvas_of("あいう");
    record_row(
        &mut exec,
        &font,
        &styles,
        &row,
        MODE,
        1.0,
        vec![(2, 1.0)],
        moving,
    );
    exec.set_line_fades(Vec::new());
    let next = draw_line(&mut exec, &font).expect("描きの部品");
    assert_eq!(next.strokes.len(), 1, "見分けの筆が行に残らない");
    rig.keep(exec);
}

/// 同じ時刻にまとめて現れた字の行は字の絵 1 枚。
#[test]
fn a_zero_length_chunk_bakes_one_glyph_picture() {
    let mut rig = Rig::new();
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    assert_eq!(
        bakes(
            &mut exec,
            &font,
            "あいう",
            vec![(0, 0.4), (1, 0.4), (2, 0.4)]
        ),
        (1, 1)
    );
    rig.keep(exec);
}

/// 記録から戻った行の TextLayout に見分けの筆は残らない（次の描きの下線の走りの数はフェードしなかった行と同じ）。
#[test]
fn a_recorded_fading_line_keeps_no_marker_brush() {
    let mut rig = Rig::new();
    let font = underlined_font();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let unfaded = draw_line(&mut exec, &font)
        .expect("描きの部品")
        .strokes
        .len();
    record_fading(
        &mut exec,
        &font,
        &StyleTable::default(),
        &canvas_of("あいう"),
        1.0,
        vec![(1, 0.5)],
    );
    exec.set_line_fades(Vec::new());
    let next = draw_line(&mut exec, &font).expect("描きの部品");
    assert_eq!(next.strokes.len(), unfaded, "見分けの筆が行に残らない");
    rig.keep(exec);
}

/// 命令の列を `size` の的へ `PAD` だけずらして描き、読み戻す。
fn replay(
    exec: &ViewboxExecutor,
    size: (u32, u32),
    mode: ComposeMode,
    list: &D2D1CommandList,
) -> Vec<u8> {
    replay_at(exec, size, mode, list, (PAD, PAD))
}

/// [`replay`] の、ずらす量も渡す形。
pub(super) fn replay_at(
    exec: &ViewboxExecutor,
    size: (u32, u32),
    mode: ComposeMode,
    list: &D2D1CommandList,
    at: (f32, f32),
) -> Vec<u8> {
    let wrapped = exec.dc.clone();
    let dc = wrapped.as_interface::<ID2D1DeviceContext>();
    draw_offscreen_in(dc, size, mode, || {
        wrapped.set_transform(&Matrix3x2::translation(at.0, at.1));
        // SAFETY: 同じ DC で記録して閉じた命令の列を、BeginDraw の中で描く。
        unsafe {
            dc.DrawImage(
                list.as_interface::<ID2D1CommandList>(),
                None,
                None,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
        }
    })
}

/// 読み戻しの違う画素の数（ホバーの帯 `band` の上の字のインクの画素だけ 1 階調まで同じとみなす）。
fn differing(want: &[u8], got: &[u8], band: &[u8]) -> usize {
    let pixels = |bytes: &[u8]| bytes.as_chunks::<4>().0.to_vec();
    pixels(want)
        .iter()
        .zip(pixels(got))
        .zip(pixels(band))
        .filter(|((want, got), band)| {
            let ink_on_band = band.iter().any(|b| *b != 0) && *want != band;
            let slack = u8::from(ink_on_band);
            want.iter().zip(got).any(|(a, b)| a.abs_diff(*b) > slack)
        })
        .count()
}

const PAD: f32 = 8.0;
const DECORATION: (u8, u8, u8) = (30, 140, 60);
const HOVER: ChoicePaint = ChoicePaint {
    fill: Some((200, 210, 240)),
    frame: None,
    underline: None,
    text: Some((190, 40, 30)),
};

/// `choices` の字を、それぞれ 1 つの選択肢にした行。
fn hovered_over(
    plain: &(ContentCanvas, VisibleWindow),
    choices: &[(std::ops::RangeInclusive<usize>, ChoicePaint)],
) -> (ContentCanvas, VisibleWindow) {
    let canvas = choice_canvas_from(&plain.0, |run| {
        let segment = |(ordinal, choice): (usize, &(std::ops::RangeInclusive<usize>, _))| {
            let (first, last) = (&run.glyphs[*choice.0.start()], &run.glyphs[*choice.0.end()]);
            ChoiceRowSegment {
                ordinal,
                inline_range: (first.inline_pos, last.inline_pos + last.advance),
                paint: choice.1,
            }
        };
        ChoiceLineContent {
            run: run.clone(),
            segments: choices.iter().enumerate().map(segment).collect(),
            band_extent: run.size.1,
            band_offset: 0.0,
        }
    });
    (canvas, plain.1)
}

/// 既定の色・装飾の色・ホバーの文字の色の行で、残りの絵に字の絵を不透明度 1 で重ねた命令の列が、
/// 見分けの筆を差さずに焼いた行とバイトで同じ（ホバーの帯の上の字のインクの画素だけ 1 階調以内）。線の継ぎ目も含む。
/// ホバーの文字の色が既定の文字の色と同じ打ち消し線の行は、ホバーの区間と効果なしの区間が同じ筆になる。
#[test]
#[ignore = "real GPU"]
fn stacked_pictures_match_the_unmarked_bake_for_each_marker_color() {
    let mut rig = Rig::new();
    let font = underlined_font();
    let mut struck_font = ResolvedFont::resolve(&geo_model(Some(10)));
    struck_font.looks.default.strike = true;
    let mut look = font.looks.default.clone();
    look.color = DECORATION;
    let (decorated_styles, id) = table_with(&look, &font.looks.default);
    let plain = canvas_of("あいう");
    let mut decorated = plain.clone();
    if let ResidentContent::GlyphRun(run) = &mut decorated.0.residents[0].content {
        Arc::make_mut(&mut run.glyphs)[1].style = id;
    }
    let hovered = hovered_over(&plain, &[(1..=1, HOVER)]);
    let same_color = ChoicePaint {
        text: Some(struck_font.color),
        ..HOVER
    };
    let beside_hover = hovered_over(&plain, &[(0..=0, same_color)]);
    let inside_hover = hovered_over(&plain, &[(0..=1, same_color)]);
    let other = ChoicePaint {
        fill: Some((90, 60, 20)),
        frame: Some((20, 90, 200)),
        underline: Some(MarkerPen::Fixed((250, 220, 0))),
        text: Some((240, 240, 250)),
    };
    let lined = ChoicePaint {
        underline: Some(MarkerPen::Fixed((0, 90, 30))),
        ..HOVER
    };
    let two_choices = hovered_over(&plain, &[(0..=0, lined), (1..=2, other)]);
    let default_styles = StyleTable::default();
    let rows = [
        ("既定の色", &font, &plain, &default_styles),
        ("装飾の色", &font, &decorated, &decorated_styles),
        ("ホバーの文字の色", &font, &hovered, &default_styles),
        (
            "色の違う 2 つの選択肢",
            &font,
            &two_choices,
            &default_styles,
        ),
        (
            "打ち消し線・同じ色のホバーの隣",
            &struck_font,
            &beside_hover,
            &default_styles,
        ),
        (
            "打ち消し線・同じ色のホバーの中",
            &struck_font,
            &inside_hover,
            &default_styles,
        ),
    ];
    let mut failed = Vec::new();
    for compose in [ComposeMode::U8, ComposeMode::F16] {
        for k in [1.0, 1.25] {
            for (what, font, line, styles) in rows {
                let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
                exec.set_compose_mode(compose);
                let format = exec.ensure_format(font, MODE).expect("書式");
                let resident = &line.0.residents[0];
                let overhang = exec
                    .line_overhang(0, resident, &format, font, MODE, styles, k)
                    .expect("はみ出し");
                let range = crate::viewbox::line_range(resident, k, overhang).expect("行の範囲");
                let draw = exec
                    .line_draw(0, resident, &format, font, MODE, styles, k, 0.0, None)
                    .expect("描きの部品")
                    .expect("字のある行");
                let want = exec.record_line(&draw, range, k).expect("記録").list;
                let got = record_fading(&mut exec, font, styles, line, k, vec![(1, 1.0)]).list;
                let size = physical((IMAGE.0 + 16, IMAGE.1 + 16), k);
                let band = band_only(&exec, size, compose, &draw, k);
                let (want, got) = (
                    replay(&exec, size, compose, &want),
                    replay(&exec, size, compose, &got),
                );
                let over = differing(&want, &got, &band);
                if over != 0 {
                    failed.push(format!("{compose:?} k={k} {what}: {over} 画素が違う"));
                }
                rig.keep(exec);
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// 定位置に居る動いている字の行は、不透明なら見分けの筆を差さずに焼いた行と、薄れていれば同じ濃さの薄れているだけの字の行と、
/// バイトで同じ（不透明な行の、ホバーの帯の上の字のインクの画素だけ 1 階調以内）。線・印・色つきの字・ホバーの帯も含む。
#[test]
#[ignore = "real GPU"]
fn moving_glyphs_at_home_match_the_same_line_without_motion() {
    let mut rig = Rig::new();
    let mut lined = underlined_font();
    lined.looks.default.strike = true;
    let emoji = ResolvedFont::resolve(&live_diff_model_font(Some("Segoe UI Emoji"), Some(10)));
    let marked = format!("あ{MARKER_GLYPH}いう");
    let rows = [
        ("線つき", &lined, row_of("あいうえ", MODE), MODE),
        (
            "線つき・縦書き",
            &lined,
            row_of("あいうえ", VERTICAL),
            VERTICAL,
        ),
        ("印", &lined, row_of(&marked, MODE), MODE),
        ("印・縦書き", &lined, row_of(&marked, VERTICAL), VERTICAL),
        (
            "色つきの字",
            &emoji,
            row_of("\u{1f600}\u{1f34e}AB", MODE),
            MODE,
        ),
        (
            "ホバーの帯",
            &lined,
            hovered_over(&row_of("あいうえ", MODE), &[(0..=1, HOVER)]),
            MODE,
        ),
    ];
    let styles = StyleTable::default();
    let mut failed = Vec::new();
    for compose in [ComposeMode::U8, ComposeMode::F16] {
        for k in [1.0, 1.25] {
            for (what, font, row, mode) in &rows {
                let (font, mode) = (*font, *mode);
                let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
                exec.set_compose_mode(compose);
                let format = exec.ensure_format(font, mode).expect("書式");
                let resident = &row.0.residents[0];
                let overhang = exec
                    .line_overhang(0, resident, &format, font, mode, &styles, k)
                    .expect("はみ出し");
                let range = crate::viewbox::line_range(resident, k, overhang).expect("行の範囲");
                let draw = exec
                    .line_draw(0, resident, &format, font, mode, &styles, k, 0.0, None)
                    .expect("描きの部品")
                    .expect("字のある行");
                let plain = exec.record_line(&draw, range, k).expect("記録").list;
                let image = image_of(mode);
                let size = physical((image.0 + 16, image.1 + 16), k);
                let band = band_only(&exec, size, compose, &draw, k);
                let clear = vec![0; band.len()];
                let plain = replay(&exec, size, compose, &plain);
                assert!(plain.iter().any(|b| *b != 0), "前提: {what} に画素が在る");
                for (opacities, at) in [([1.0; 3], "不透明"), ([0.5, 0.25, 0.75], "途中")] {
                    let moving = [0, 1, 2].map(|i| (i as u32, opacities[i]));
                    let mut record = |glyphs, moving| {
                        let list =
                            record_row(&mut exec, font, &styles, row, mode, k, glyphs, moving).list;
                        replay(&exec, size, compose, &list)
                    };
                    let got = record(Vec::new(), at_home(&moving));
                    let over = if opacities == [1.0; 3] {
                        differing(&plain, &got, &band)
                    } else {
                        let faded = record(opacities.into_iter().enumerate().collect(), Vec::new());
                        assert_ne!(faded, plain, "前提: {what} が薄れている");
                        differing(&faded, &got, &clear)
                    };
                    if over != 0 {
                        failed.push(format!("{compose:?} k={k} {what} {at}: {over} 画素が違う"));
                    }
                }
                rig.keep(exec);
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// ホバーの帯だけを、行の記録と同じ変換で `size` の的へ塗って読み戻す（帯の無い行は透明のまま）。
fn band_only(
    exec: &ViewboxExecutor,
    size: (u32, u32),
    mode: ComposeMode,
    draw: &LineDraw,
    k: f32,
) -> Vec<u8> {
    let wrapped = exec.dc.clone();
    draw_offscreen_in(
        wrapped.as_interface::<ID2D1DeviceContext>(),
        size,
        mode,
        || {
            wrapped.set_transform(&Matrix3x2 {
                m11: k,
                m22: k,
                m31: PAD,
                m32: PAD,
                ..Matrix3x2::identity()
            });
            for (rect, fill, _) in &draw.bands {
                wrapped.fill_rectangle(rect, fill);
            }
        },
    )
}

/// 打ち消し線の片の差す前の効果は、受け手に届いた区間の効果で決まる（塗る筆が既定の文字の筆と同じでも、効果があれば印の色）。
#[test]
fn a_struck_piece_is_classified_by_its_received_effect() {
    let mut rig = Rig::new();
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let draw = draw_line(&mut exec, &font).expect("描きの部品");
    let text: ID2D1Brush = draw
        .text_brush
        .as_interface::<ID2D1SolidColorBrush>()
        .clone()
        .into();
    let text_id = text.cast::<IUnknown>().expect("同一性");
    let line = |effect: Option<IUnknown>| StruckLine {
        rect: D2D_RECT_F {
            left: 0.0,
            top: 3.0,
            right: 10.0,
            bottom: 4.0,
        },
        transform: Matrix3x2::identity(),
        brush: text.clone(),
        effect,
    };
    let pieces = line_pieces(
        &draw,
        vec![line(None), line(Some(text_id.clone()))],
        Matrix3x2::identity(),
        &[(text_id, [1; 4])],
    )
    .expect("片");
    let before: Vec<_> = pieces.iter().map(|p| p.before).collect();
    assert_eq!(
        before,
        [ReplacedEffect::None, ReplacedEffect::Marker([1; 4])]
    );
    rig.keep(exec);
}

/// 見分けの筆が無ければ 1 本だった継ぎ目だけが装置の画素の境へ丸まる（回して逆向きに写す変換でも同じ）。
/// 線の外の端と、差す前の効果が違う継ぎ目は動かない。
#[test]
fn only_seams_split_by_a_marker_round_to_device_pixels() {
    let mut rig = Rig::new();
    let exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let brush: ID2D1Brush = exec
        .dc
        .create_solid_color_brush(&wintf::ecs::types::ColorF {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        })
        .expect("筆")
        .as_interface::<ID2D1SolidColorBrush>()
        .clone()
        .into();
    let along = |transform: Matrix3x2| {
        let piece = |left: f32, right: f32, mark: Option<usize>, before| LinePiece {
            rect: D2D_RECT_F {
                left,
                top: 3.0,
                right,
                bottom: 4.0,
            },
            transform,
            brush: brush.clone(),
            mark,
            before,
            pen: None,
        };
        vec![
            piece(0.0, 10.1, None, ReplacedEffect::None),
            piece(10.1, 20.0, Some(0), ReplacedEffect::None),
            piece(20.0, 30.0, None, ReplacedEffect::Marker([1; 4])),
        ]
    };
    let edges = |pieces: &[LinePiece]| -> Vec<(f32, f32)> {
        pieces.iter().map(|p| (p.rect.left, p.rect.right)).collect()
    };
    let near = |got: &[(f32, f32)], want: [(f32, f32); 3]| {
        got.iter()
            .zip(want)
            .all(|(g, w)| (g.0 - w.0).abs() < 1e-4 && (g.1 - w.1).abs() < 1e-4)
    };

    let mut across = along(Matrix3x2 {
        m11: 1.25,
        m22: 1.25,
        m31: 0.5,
        ..Matrix3x2::identity()
    });
    round_seams(&mut across, true);
    let got = edges(&across);
    // 継ぎ目は装置の 13.125 → 13 ＝ 局所の 10.0。
    assert!(
        near(&got, [(0.0, 10.0), (10.0, 20.0), (20.0, 30.0)]),
        "横: {got:?}"
    );

    let mut down = along(Matrix3x2 {
        m11: 0.0,
        m12: -1.25,
        m21: 1.25,
        m22: 0.0,
        m31: 0.0,
        m32: 100.0,
    });
    round_seams(&mut down, false);
    let got = edges(&down);
    // 継ぎ目は装置の 87.375 → 87 ＝ 局所の 10.4。
    assert!(
        near(&got, [(0.0, 10.4), (10.4, 20.0), (20.0, 30.0)]),
        "縦: {got:?}"
    );
    rig.keep(exec);
}

/// 絵の覚えは行が薄れている途中の字を持つ間だけ。無くなったフレームは今の道 1 回で空になり、
/// 消去と合成の色空間の替わりの後は覚えに当たらず焼き直す。
#[test]
fn the_picture_cache_lives_only_while_the_line_is_fading() {
    let mut rig = Rig::new();
    let mut surface = rig.attach(IMAGE, 1.0);
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let (canvas, window) = canvas_of("あいう");
    let contract = ScaleContract::new(1.0);
    let styles = StyleTable::default();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let mut frame = |exec: &mut ViewboxExecutor, fades: Vec<(usize, f32)>| {
        let before = (exec.stats().line_records, exec.fade_pictures.rest_bakes);
        exec.set_line_fades(if fades.is_empty() {
            Vec::new()
        } else {
            fade_of(fades)
        });
        exec.render_styled(
            &canvas,
            &window,
            &font,
            MODE,
            &contract,
            &mut surface,
            rig.tree_world(),
            &styles,
        )
        .expect("render_styled 失敗");
        (
            exec.stats().line_records - before.0,
            exec.fade_pictures.rest_bakes - before.1,
            exec.fade_pictures.len(),
        )
    };

    assert_eq!(
        frame(&mut exec, vec![(2, 0.3)]),
        (1, 1, 1),
        "焼き分けて覚える"
    );
    assert_eq!(
        frame(&mut exec, vec![(2, 0.6)]),
        (1, 0, 1),
        "不透明度だけのフレームは置き直すだけ"
    );
    assert_eq!(
        frame(&mut exec, Vec::new()),
        (1, 0, 0),
        "薄れている途中の字が無くなったフレームは今の道 1 回で覚えが空"
    );

    frame(&mut exec, vec![(2, 0.3)]);
    exec.request_clear();
    assert_eq!(exec.fade_pictures.len(), 0, "消去で覚えが空");
    assert_eq!(
        frame(&mut exec, vec![(2, 0.3)]),
        (1, 1, 1),
        "消去の後は覚えに当たらず焼き直す"
    );
    exec.set_compose_mode(ComposeMode::F16);
    assert_eq!(
        frame(&mut exec, vec![(2, 0.3)]),
        (1, 1, 1),
        "合成の色空間が替わった後は覚えに当たらず焼き直す"
    );
    rig.keep(exec);
}
