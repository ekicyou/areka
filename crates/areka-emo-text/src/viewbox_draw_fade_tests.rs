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
    Rig, build, choice_canvas_from, draw_offscreen_in, geo_model, glyph_items, table_with,
};
use crate::actor::test_support::physical;
use crate::bindings::{
    D2D_RECT_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    ID2D1Brush, ID2D1CommandList, ID2D1DeviceContext, ID2D1SolidColorBrush,
};
use crate::canvas::{
    ChoiceLineContent, ChoiceRowSegment, ContentCanvas, HighlightPaint, ResidentContent,
};
use crate::draw::ResolvedFont;
use crate::layout::VisibleWindow;
use crate::look::StyleTable;
use crate::region::{ScaleContract, TextRegion};
use crate::viewbox::{LineFade, LineGlyphFade, collect_lines};
use crate::writing::WritingMode;

const MODE: WritingMode = WritingMode::HorizontalTb;

/// 既定の見た目が下線つきの書体（既定だけの行でも線を集める＝下線の集めの失敗の仕掛けが効く）。
fn underlined_font() -> ResolvedFont {
    let mut font = ResolvedFont::resolve(&geo_model(Some(10)));
    font.looks.default.underline = true;
    font
}

const IMAGE: (u32, u32) = (60, 20);

fn canvas_of(text: &str) -> (ContentCanvas, VisibleWindow) {
    let region = TextRegion::resolve(&geo_model(Some(10)), IMAGE, MODE);
    build(&glyph_items(text), &region, MODE, 10.0)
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
    (canvas, window): &(ContentCanvas, VisibleWindow),
    k: f32,
    fades: Vec<(usize, f32)>,
) -> RecordedLine {
    let contract = ScaleContract::new(k, None);
    let format = exec.ensure_format(font, MODE).expect("書式が作れる");
    let overhangs: Vec<_> = canvas
        .residents
        .iter()
        .enumerate()
        .map(|(i, r)| {
            exec.line_overhang(i, r, &format, font, MODE, styles, k)
                .expect("はみ出し")
        })
        .collect();
    let size = physical(IMAGE, k);
    let mut spec = collect_lines(canvas, k, &overhangs, 0, MODE, size).swap_remove(0);
    spec.key.set_fade(LineFade::new(&fades, &[]));
    exec.set_line_fades(fade_of(fades));
    let input = LineInput {
        canvas,
        window,
        font,
        mode: MODE,
        contract: &contract,
        size,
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
    let wrapped = exec.dc.clone();
    let dc = wrapped.as_interface::<ID2D1DeviceContext>();
    draw_offscreen_in(dc, size, mode, || {
        wrapped.set_transform(&Matrix3x2::translation(PAD, PAD));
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

const PAD: f32 = 8.0;
const DECORATION: (u8, u8, u8) = (30, 140, 60);
const HOVER: HighlightPaint = HighlightPaint {
    fill: (200, 210, 240),
    text: (190, 40, 30),
};

/// 「あいう」の字 `glyphs` を 1 つの選択肢にしてホバーさせた行。
fn hovered_over(
    plain: &(ContentCanvas, VisibleWindow),
    glyphs: std::ops::RangeInclusive<usize>,
    paint: HighlightPaint,
) -> (ContentCanvas, VisibleWindow) {
    let canvas = choice_canvas_from(&plain.0, |run| {
        let (first, last) = (&run.glyphs[*glyphs.start()], &run.glyphs[*glyphs.end()]);
        ChoiceLineContent {
            run: run.clone(),
            segments: vec![ChoiceRowSegment {
                ordinal: 0,
                inline_range: (first.inline_pos, last.inline_pos + last.advance),
            }]
            .into(),
            hovered: Some(0),
            highlight: Some(paint),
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
    let hovered = hovered_over(&plain, 1..=1, HOVER);
    let same_color = HighlightPaint {
        fill: HOVER.fill,
        text: struck_font.color,
    };
    let beside_hover = hovered_over(&plain, 0..=0, same_color);
    let inside_hover = hovered_over(&plain, 0..=1, same_color);
    let default_styles = StyleTable::default();
    let rows = [
        ("既定の色", &font, &plain, &default_styles),
        ("装飾の色", &font, &decorated, &decorated_styles),
        ("ホバーの文字の色", &font, &hovered, &default_styles),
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
                let pixel = want.len() / (size.0 * size.1) as usize;
                let over = want
                    .chunks(pixel)
                    .zip(got.chunks(pixel))
                    .zip(band.chunks(pixel))
                    .filter(|((want, got), band)| {
                        let ink_on_band = band.iter().any(|b| *b != 0) && want != band;
                        let slack = u8::from(ink_on_band);
                        want.iter().zip(*got).any(|(a, b)| a.abs_diff(*b) > slack)
                    })
                    .count();
                if over != 0 {
                    failed.push(format!("{compose:?} k={k} {what}: {over} 画素が違う"));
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
            if let Some(hover) = &draw.hover {
                for rect in &hover.rects {
                    wrapped.fill_rectangle(rect, &hover.fill);
                }
            }
        },
    )
}

/// 打ち消し線の片の差す前の効果は、受け手に届いた区間の効果で決まる（塗る筆が既定の文字の筆と同じでも、効果があればホバー）。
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
        Some(&text_id),
    )
    .expect("片");
    let before: Vec<_> = pieces.iter().map(|p| p.before).collect();
    assert_eq!(before, [ReplacedEffect::None, ReplacedEffect::Hover]);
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
        };
        vec![
            piece(0.0, 10.1, None, ReplacedEffect::None),
            piece(10.1, 20.0, Some(0), ReplacedEffect::None),
            piece(20.0, 30.0, None, ReplacedEffect::Hover),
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
    let contract = ScaleContract::new(1.0, None);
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
