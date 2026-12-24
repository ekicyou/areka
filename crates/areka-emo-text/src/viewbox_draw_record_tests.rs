//! 1 行の命令の列の記録と、既定の丸の印の焼いた絵（実 GPU の D2D の的へ再生して読み戻す）。

use crate::bindings::IDWriteFactory2;
use std::sync::Arc;

use crate::bindings::D2D1_COMPOSITE_MODE_SOURCE_OVER;
use crate::bindings::{
    D2D1_BUFFER_PRECISION, D2D1_BUFFER_PRECISION_16BPC_FLOAT, D2D1_BUFFER_PRECISION_UNKNOWN,
    D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_RENDERING_CONTROLS,
    ID2D1CommandList, ID2D1DeviceContext,
};
use crate::bindings::{
    DWRITE_GLYPH_IMAGE_FORMATS, DWRITE_GLYPH_IMAGE_FORMATS_CFF, DWRITE_GLYPH_IMAGE_FORMATS_COLR,
    DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE, DWRITE_GLYPH_IMAGE_FORMATS_JPEG,
    DWRITE_GLYPH_IMAGE_FORMATS_PNG, DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8,
    DWRITE_GLYPH_IMAGE_FORMATS_SVG, DWRITE_GLYPH_IMAGE_FORMATS_TIFF,
    DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
};
use crate::bindings::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT};
use areka_emo_present::balloon_marker::MarkerImage;
use areka_parsers::balloon::BalloonModel;
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::color::ComposeMode;

use super::ViewboxExecutor;
use super::record::row_tiles;
use super::render::LineDraw;
use super::test_support::{
    Rig, choice_canvas_from, draw_offscreen_in, glyph_items, layout_frame, live_diff_model_font,
    same_pixels, table_with,
};
use super::underline::{has_bitmap_formats, has_unproven_formats};
use crate::actor::test_support::physical;
use crate::canvas::{
    ChoiceLineContent, ChoiceRowSegment, ContentCanvas, HighlightPaint, ResidentContent,
};
use crate::draw::{DWriteMetrics, ResolvedFont};
use crate::inline_marker::{InlineMarkerLook, MARKER_GLYPH};
use crate::layout::WrapPlan;
use crate::look::StyleTable;
use crate::region::TextRegion;
use crate::state::TextLayerConfig;
use crate::viewbox::{PxRect, line_range};
use crate::writing::WritingMode;

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];
/// 台詞の区画（画像の画素）と、再生する面（区画より広い）の寸。
const REGION: (u32, u32) = (120, 120);
const CANVAS: (u32, u32) = (260, 260);
/// 区画の外へ出る墨も面に残るように、再生の原点を面の内側へずらす量（物理ピクセル）。
const PAD: i32 = 16;

impl ViewboxExecutor {
    /// 丸の印の絵を作った枚数。
    pub(crate) fn dots_baked(&self) -> usize {
        self.dots_baked
    }
}

/// 1 行目の描きの部品と行の範囲（送りを含まない区画の座標）を、本番と同じ実測の送り幅で組む。
fn first_line(
    rig: &mut Rig,
    exec: &mut ViewboxExecutor,
    mode: WritingMode,
    k: f32,
    text: &str,
    look: InlineMarkerLook,
    underline: bool,
) -> (LineDraw, PxRect) {
    all_lines(rig, exec, mode, k, text, look, underline).swap_remove(0)
}

/// 全部の行の描きの部品と行の範囲（送りを含まない区画の座標）を、本番と同じ実測の送り幅で組む。
fn all_lines(
    rig: &mut Rig,
    exec: &mut ViewboxExecutor,
    mode: WritingMode,
    k: f32,
    text: &str,
    look: InlineMarkerLook,
    underline: bool,
) -> Vec<(LineDraw, PxRect)> {
    let mut font = ResolvedFont::resolve(&line_model());
    font.inline_marker = look;
    font.looks.default.underline = underline;
    let canvas = line_canvas(rig, &font, mode, text);
    lines_of(exec, &canvas, &font, mode, &StyleTable::default(), k)
}

/// 書き始めを書字の角に委ねる（縦書きの右から左の列が区画の内側に来る）。
fn line_model() -> BalloonModel {
    live_diff_model_font(None, Some(20))
}

fn line_canvas(rig: &mut Rig, font: &ResolvedFont, mode: WritingMode, text: &str) -> ContentCanvas {
    let region = TextRegion::resolve(&line_model(), REGION, mode);
    let factory = rig
        .core()
        .dwrite_factory()
        .expect("GraphicsCore::dwrite_factory 失敗")
        .clone();
    let metrics = DWriteMetrics::new(
        factory.as_interface::<IDWriteFactory2>(),
        font,
        mode,
        &TextLayerConfig::default(),
    )
    .expect("DWriteMetrics::new 失敗");
    let items = glyph_items(text);
    let (_, canvas, _) = layout_frame(
        &items,
        items.len(),
        &region,
        mode,
        20.0,
        &metrics,
        WrapPlan::CharByChar,
    );
    canvas
}

fn lines_of(
    exec: &mut ViewboxExecutor,
    canvas: &ContentCanvas,
    font: &ResolvedFont,
    mode: WritingMode,
    styles: &StyleTable,
    k: f32,
) -> Vec<(LineDraw, PxRect)> {
    let format = exec.ensure_format(font, mode).expect("書式");
    canvas
        .residents
        .iter()
        .enumerate()
        .map(|(index, resident)| {
            let overhang = exec
                .line_overhang(index, resident, &format, font, mode, styles, k)
                .expect("はみ出し");
            let draw = exec
                .line_draw(index, resident, &format, font, mode, styles, k, 0.0, None)
                .expect("描きの部品")
                .expect("字のある行");
            (draw, line_range(resident, k, overhang).expect("行の範囲"))
        })
        .collect()
}

/// 命令の列を wintf と同じく `offset` の平行移動の変換・`NEAREST_NEIGHBOR` で `size` の D2D の的へ描き、読み戻す。
fn replay(
    exec: &mut ViewboxExecutor,
    size: (u32, u32),
    list: &D2D1CommandList,
    offset: (i32, i32),
) -> Vec<u8> {
    replay_in(exec, size, ComposeMode::U8, list, offset)
}

/// [`replay`] の的を合成の色空間 `mode` の形式にする（読み戻しは 8 ビットの BGRA）。
fn replay_in(
    exec: &mut ViewboxExecutor,
    size: (u32, u32),
    mode: ComposeMode,
    list: &D2D1CommandList,
    offset: (i32, i32),
) -> Vec<u8> {
    let wrapped = exec.dc.clone();
    let dc = wrapped.as_interface::<ID2D1DeviceContext>();
    draw_offscreen_in(dc, size, mode, || {
        wrapped.set_transform(&Matrix3x2::translation(offset.0 as f32, offset.1 as f32));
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

fn assert_on_surface(rect: PxRect, (w, h): (u32, u32)) {
    assert!(
        rect.left >= 0 && rect.top >= 0 && rect.right as u32 <= w && rect.bottom as u32 <= h,
        "矩形 {rect:?} は面 {w}x{h} の内側"
    );
}

fn crop(bytes: &[u8], (w, h): (u32, u32), rect: PxRect) -> Vec<u8> {
    assert_on_surface(rect, (w, h));
    let (w, left, right) = (w as usize, rect.left as usize, rect.right as usize);
    (rect.top as usize..rect.bottom as usize)
        .flat_map(|y| bytes[(y * w + left) * 4..(y * w + right) * 4].to_vec())
        .collect()
}

/// 字・下線・既定の丸の印・色つきの字の行を記録して再生した墨は、行の範囲に収まり、宣言は真。
#[test]
fn recorded_ink_stays_inside_the_line_range_and_declares_range_independence() {
    let mut rig = Rig::new();
    for mode in MODES {
        for k in SCALES {
            let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
            let size = physical(CANVAS, k);
            let (draw, range) = first_line(
                &mut rig,
                &mut exec,
                mode,
                k,
                &format!("{MARKER_GLYPH}あgj😀"),
                InlineMarkerLook::Dot,
                true,
            );
            let recorded = exec.record_line(&draw, range, k).expect("記録");
            assert!(recorded.range_independent, "{mode:?} k={k}: 宣言は真");
            let px = replay(&mut exec, size, &recorded.list, (PAD, PAD));
            let (w, _) = size;
            let inside = range.translate(PAD, PAD);
            assert_on_surface(inside, size);
            let mut ink = 0;
            for (i, p) in px.as_chunks::<4>().0.iter().enumerate() {
                if p[3] == 0 {
                    continue;
                }
                ink += 1;
                let (x, y) = ((i as u32 % w) as i32, (i as u32 / w) as i32);
                assert!(
                    x >= inside.left && x < inside.right && y >= inside.top && y < inside.bottom,
                    "{mode:?} k={k}: 墨 ({x}, {y}) が行の範囲 {inside:?} の外"
                );
            }
            assert!(ink > 0, "{mode:?} k={k}: 墨が出た");
        }
    }
}

/// 行の中の印の絵を描く行は宣言が偽。
#[test]
fn image_marker_line_does_not_declare_range_independence() {
    let mut rig = Rig::new();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let green = Arc::new(MarkerImage {
        asset: Default::default(),
        width: 4,
        height: 4,
        bgra: [0u8, 255, 0, 255].repeat(16),
    });
    let (draw, range) = first_line(
        &mut rig,
        &mut exec,
        WritingMode::HorizontalTb,
        1.5,
        &format!("{MARKER_GLYPH}あ"),
        InlineMarkerLook::Image(green),
        false,
    );
    let recorded = exec.record_line(&draw, range, 1.5).expect("記録");
    assert!(!recorded.range_independent, "印の絵の行は宣言しない");
}

/// 同じ鍵の丸の絵は作り直さず、置く矩形は整数の物理ピクセルで一辺 2(⌈半径⌉+1)+1。
#[test]
fn dot_bitmap_is_baked_once_per_key_and_placed_on_whole_pixels() {
    let mut rig = Rig::new();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let (draw, range) = first_line(
        &mut rig,
        &mut exec,
        WritingMode::HorizontalTb,
        1.25,
        &format!("{MARKER_GLYPH}あ"),
        InlineMarkerLook::Dot,
        false,
    );
    let _first = exec.record_line(&draw, range, 1.25).expect("記録");
    let _second = exec.record_line(&draw, range, 1.25).expect("記録");
    assert_eq!(exec.dots_baked, 1, "同じ行を 2 回記録しても丸の絵は 1 枚");

    let brush = draw.text_brush.clone();
    let dot = |x: f32, y: f32, r: f32| D2D1_ELLIPSE {
        point: Vector2 { x, y },
        radiusX: r,
        radiusY: r,
    };
    for k in SCALES {
        for (x, y, r) in [(10.3, 7.7, 5.0), (31.0, 2.25, 3.5), (0.6, 40.1, 7.0)] {
            let (rect, _) = exec.dot_bitmap(&dot(x, y, r), &brush, k).expect("丸の絵");
            let side = 2.0 * ((r * k).ceil() + 1.0) + 1.0;
            assert_eq!(rect.left.fract(), 0.0, "k={k} ({x}, {y}): 左は整数");
            assert_eq!(rect.top.fract(), 0.0, "k={k} ({x}, {y}): 上は整数");
            assert_eq!(rect.right - rect.left, side, "k={k}: 幅");
            assert_eq!(rect.bottom - rect.top, side, "k={k}: 丈");
        }
    }
    let baked = exec.dots_baked;
    let _ = exec
        .dot_bitmap(&dot(10.3, 7.7, 5.0), &brush, 2.0)
        .expect("丸の絵");
    assert_eq!(exec.dots_baked, baked, "同じ鍵は作り直さない");
    let _ = exec
        .dot_bitmap(&dot(10.4, 7.7, 5.0), &brush, 2.0)
        .expect("丸の絵");
    assert_eq!(exec.dots_baked, baked + 1, "位相が違えば焼く");
    for k in [1.0, 2.0] {
        let _ = exec
            .dot_bitmap(&dot(12.0, 9.0, 4.0), &brush, k)
            .expect("丸の絵");
    }
    assert_eq!(
        exec.dots_baked,
        baked + 3,
        "中心が整数でも、拡大率が違えば焼く"
    );
}

/// 文字の色 `color` の「丸 あ 丸 い」の行を記録し、再生した行の範囲の画素を返す。
fn two_dot_row(rig: &mut Rig, exec: &mut ViewboxExecutor, color: (u8, u8, u8)) -> Vec<u8> {
    let (mode, k) = (WritingMode::HorizontalTb, 1.33);
    let mut font = ResolvedFont::resolve(&line_model());
    font.inline_marker = InlineMarkerLook::Dot;
    font.color = color;
    font.looks.default.color = color;
    let text = format!("{MARKER_GLYPH}あ{MARKER_GLYPH}い");
    let canvas = line_canvas(rig, &font, mode, &text);
    let (draw, range) =
        lines_of(exec, &canvas, &font, mode, &StyleTable::default(), k).swap_remove(0);
    let recorded = exec.record_line(&draw, range, k).expect("記録");
    let size = physical(CANVAS, k);
    let px = replay(exec, size, &recorded.list, (PAD, PAD));
    crop(&px, size, range.translate(PAD, PAD))
}

fn assert_same_row(what: &str, want: &[u8], got: &[u8]) {
    let size = ((want.len() / 4) as u32, 1);
    same_pixels(what, size, ComposeMode::U8, want, got);
}

/// 丸の絵は台詞の切れ目をまたいで残り、見た目の違う台詞は自分の絵を持つ。
#[test]
fn dot_pictures_outlive_the_talk_and_a_new_look_gets_its_own() {
    const RED: (u8, u8, u8) = (200, 0, 0);
    const BLUE: (u8, u8, u8) = (0, 0, 200);
    let mut rig = Rig::new();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let first = two_dot_row(&mut rig, &mut exec, RED);
    let baked = exec.dots_baked;
    assert!(baked > 0, "1 回目は焼く");

    exec.request_clear();
    let again = two_dot_row(&mut rig, &mut exec, RED);
    assert_eq!(exec.dots_baked, baked, "同じ台詞の 2 回目は焼かない");
    assert_same_row("2 回目の台詞", &first, &again);

    exec.request_clear();
    let blue = two_dot_row(&mut rig, &mut exec, BLUE);
    assert_eq!(exec.dots_baked, baked * 2, "色の違う台詞は焼く");
    let mut fresh = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let want = two_dot_row(&mut rig, &mut fresh, BLUE);
    assert_same_row("色の違う台詞", &want, &blue);
}

/// 丸の絵の覚えは 64 枚を超えず、行の途中で空になっても先の丸は行に残る。
#[test]
fn dot_pictures_are_emptied_before_the_65th() {
    let mut rig = Rig::new();
    let mut fresh = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let color = (0, 0, 0);
    let want = two_dot_row(&mut rig, &mut fresh, color);
    assert_eq!(fresh.dots.len(), 2, "行の丸 2 つは別の絵");

    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let brush = fresh.solid_brushes.values().next().expect("筆").clone();
    for i in 0..63 {
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 { x: 10.0, y: 10.0 },
            radiusX: 2.0 + i as f32 / 16.0,
            radiusY: 2.0 + i as f32 / 16.0,
        };
        exec.dot_bitmap(&ellipse, &brush, 1.0).expect("丸の絵");
    }
    assert_eq!(exec.dots.len(), 63);

    // 行の 1 つ目の丸が 64 枚目、2 つ目が 65 枚目。
    let got = two_dot_row(&mut rig, &mut exec, color);
    assert_eq!(exec.dots_baked, 65);
    assert_eq!(exec.dots.len(), 1, "65 枚目を足す前に空にする");
    assert_same_row("空にした行", &want, &got);
}

/// 丸の印の行を送りの位置（整数の物理ピクセル）を変えて再生した画素は、どの位置でもバイトで一致する。
#[test]
fn dot_line_pixels_match_byte_for_byte_at_shifted_scroll_positions() {
    let mut rig = Rig::new();
    for mode in MODES {
        for k in SCALES {
            let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
            let size = physical(CANVAS, k);
            let (draw, range) = first_line(
                &mut rig,
                &mut exec,
                mode,
                k,
                &format!("{MARKER_GLYPH}あ{MARKER_GLYPH}い"),
                InlineMarkerLook::Dot,
                false,
            );
            let recorded = exec.record_line(&draw, range, k).expect("記録");
            let shots: Vec<Vec<u8>> = [0, 37, 61]
                .into_iter()
                .map(|s| {
                    let offset = match mode {
                        WritingMode::HorizontalTb => (PAD, PAD + s),
                        _ => (PAD + s, PAD),
                    };
                    let px = replay(&mut exec, size, &recorded.list, offset);
                    crop(&px, size, range.translate(offset.0, offset.1))
                })
                .collect();
            assert!(
                shots[0].as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                "墨が出た"
            );
            assert!(
                shots.iter().all(|s| *s == shots[0]),
                "{mode:?} k={k}: 送りの位置で画素が変わらない"
            );
        }
    }
}

/// 字・下線・色つきの字の行を送りの位置（整数の物理ピクセル）を変えて再生した画素は、どの位置でもバイトで一致する。
#[test]
fn text_line_pixels_match_byte_for_byte_at_shifted_scroll_positions() {
    let mut rig = Rig::new();
    for mode in MODES {
        for k in SCALES {
            let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
            let size = physical(CANVAS, k);
            let lines = all_lines(
                &mut rig,
                &mut exec,
                mode,
                k,
                "まだ続くよまだ続くgj😀まだまだ続く続く続く",
                InlineMarkerLook::Dot,
                true,
            );
            assert!(lines.len() > 2, "何行かに折れる");
            for (line, (draw, range)) in lines.iter().enumerate() {
                let recorded = exec.record_line(draw, *range, k).expect("記録");
                let shots: Vec<Vec<u8>> = [0, 1, 18, 37, 61, 105, 123]
                    .into_iter()
                    .map(|s| {
                        let offset = match mode {
                            WritingMode::HorizontalTb => (PAD, PAD + s),
                            _ => (PAD + s, PAD),
                        };
                        let px = replay(&mut exec, size, &recorded.list, offset);
                        crop(&px, size, range.translate(offset.0, offset.1))
                    })
                    .collect();
                assert!(
                    shots[0].as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                    "墨が出た"
                );
                for (i, shot) in shots.iter().enumerate() {
                    assert!(
                        *shot == shots[0],
                        "{mode:?} k={k} 行 {line}: {i} 番目の送りの位置で画素が変わらない"
                    );
                }
            }
        }
    }
}

/// 絵の形の字形を持つ顔だけが宣言を妨げる（輪郭・層の形の色つきの字は妨げない）。
#[test]
fn only_bitmap_glyph_formats_block_the_declaration() {
    let formats = |bits: &[DWRITE_GLYPH_IMAGE_FORMATS]| bits.iter().fold(0, |acc, f| acc | f);
    assert!(!has_bitmap_formats(formats(&[
        DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE
    ])));
    assert!(!has_bitmap_formats(formats(&[
        DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
        DWRITE_GLYPH_IMAGE_FORMATS_COLR,
        DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE,
    ])));
    assert!(has_bitmap_formats(formats(&[
        DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
        DWRITE_GLYPH_IMAGE_FORMATS_PNG,
    ])));
    assert!(has_bitmap_formats(formats(&[
        DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8
    ])));
}

/// 的の絵の寸で画素が変わらないと確かめた形式は、輪郭と層と塗りの木だけ。
#[test]
fn glyph_formats_drawn_as_images_need_a_picture_of_the_exact_size() {
    for proven in [
        DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
        DWRITE_GLYPH_IMAGE_FORMATS_CFF,
        DWRITE_GLYPH_IMAGE_FORMATS_COLR,
        DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE,
    ] {
        assert!(!has_unproven_formats(proven), "{proven:#x}");
    }
    for unproven in [
        DWRITE_GLYPH_IMAGE_FORMATS_SVG,
        DWRITE_GLYPH_IMAGE_FORMATS_PNG,
        DWRITE_GLYPH_IMAGE_FORMATS_JPEG,
        DWRITE_GLYPH_IMAGE_FORMATS_TIFF,
        DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8,
    ] {
        let formats = unproven | DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE;
        assert!(has_unproven_formats(formats), "{unproven:#x}");
    }
}

/// 行の範囲の区切りは、どの辺も最大の寸以下で、範囲を重ならず隙間なく覆う。
#[test]
fn row_tiles_cover_the_range_exactly_within_the_maximum_size() {
    let rect = |left, top, right, bottom| PxRect {
        left,
        top,
        right,
        bottom,
    };
    let exact = rect(-3, 5, 16_381, 40);
    assert_eq!(
        row_tiles(exact, 16_384),
        vec![exact],
        "ちょうど最大なら 1 枚"
    );
    assert_eq!(
        row_tiles(rect(-3, 5, 16_382, 40), 16_384),
        vec![rect(-3, 5, 16_381, 40), rect(16_381, 5, 16_382, 40)],
        "最大＋1 なら 2 枚"
    );
    for (range, max) in [
        (rect(-7, -2, 30, 11), 8),
        (rect(0, 0, 9, 25), 4),
        (rect(5, 5, 6, 6), 1),
        (rect(-20_000, 3, 20_001, 40_000), 16_384),
    ] {
        let tiles = row_tiles(range, max);
        let mut area = 0i64;
        for (i, t) in tiles.iter().enumerate() {
            assert!(
                t.right > t.left && t.bottom > t.top,
                "{range:?}: 空の区切り {t:?}"
            );
            assert!(
                (t.right - t.left) as u32 <= max && (t.bottom - t.top) as u32 <= max,
                "{range:?}: {t:?} が最大 {max} を越える"
            );
            assert!(
                t.left >= range.left
                    && t.top >= range.top
                    && t.right <= range.right
                    && t.bottom <= range.bottom,
                "{range:?}: {t:?} が範囲の外"
            );
            for u in &tiles[i + 1..] {
                assert!(
                    t.right <= u.left
                        || u.right <= t.left
                        || t.bottom <= u.top
                        || u.bottom <= t.top,
                    "{range:?}: {t:?} と {u:?} が重なる"
                );
            }
            area += (t.right - t.left) as i64 * (t.bottom - t.top) as i64;
        }
        let whole = (range.right - range.left) as i64 * (range.bottom - range.top) as i64;
        assert_eq!(area, whole, "{range:?}: 区切りが範囲を隙間なく覆う");
    }
}

/// 焼く絵の形式と DC の精度は合成の色空間に従い（`U8` は 8 ビット・既定の精度、`F16` は f16・16 ビットの
/// 浮動小数）、`F16` で焼いた行も f16 の的へ再生して読み戻すと墨が行の範囲に出る。替えれば丸の絵を焼き直す。
#[test]
fn bake_follows_the_compose_mode() {
    const CASES: [(ComposeMode, DXGI_FORMAT, D2D1_BUFFER_PRECISION); 3] = [
        (
            ComposeMode::U8,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            D2D1_BUFFER_PRECISION_UNKNOWN,
        ),
        (
            ComposeMode::F16,
            DXGI_FORMAT_R16G16B16A16_FLOAT,
            D2D1_BUFFER_PRECISION_16BPC_FLOAT,
        ),
        (
            ComposeMode::U8,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            D2D1_BUFFER_PRECISION_UNKNOWN,
        ),
    ];
    let k = 1.25;
    let mut rig = Rig::new();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let (draw, range) = first_line(
        &mut rig,
        &mut exec,
        WritingMode::HorizontalTb,
        k,
        &format!("{MARKER_GLYPH}あgj😀"),
        InlineMarkerLook::Dot,
        true,
    );
    let size = physical(CANVAS, k);
    let ellipse = D2D1_ELLIPSE {
        point: Vector2 { x: 10.3, y: 7.7 },
        radiusX: 5.0,
        radiusY: 5.0,
    };
    for (mode, format, precision) in CASES {
        exec.set_compose_mode(mode);
        let before = exec.dots_baked;
        let recorded = exec.record_line(&draw, range, k).expect("記録");
        assert_eq!(
            exec.dots_baked,
            before + 1,
            "{mode:?}: 替えた色空間で丸の絵を焼き直す"
        );
        let mut controls = D2D1_RENDERING_CONTROLS::default();
        // SAFETY: 生きている DC の設定を、生きている局所の構造体へ読むだけ。
        unsafe {
            exec.dc
                .as_interface::<ID2D1DeviceContext>()
                .GetRenderingControls(&mut controls)
        };
        assert_eq!(controls.bufferPrecision, precision, "{mode:?}: DC の精度");
        let (_, dot) = exec
            .dot_bitmap(&ellipse, &draw.text_brush, k)
            .expect("丸の絵");
        // SAFETY: 生きている絵の性質を読むだけ。
        let baked = unsafe { dot.GetPixelFormat() }.format;
        assert_eq!(baked, format, "{mode:?}: 焼く絵の形式");

        let px = replay_in(&mut exec, size, mode, &recorded.list, (PAD, PAD));
        let ink = |bytes: &[u8]| bytes.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        assert!(
            ink(&crop(&px, size, range.translate(PAD, PAD))),
            "{mode:?}: 行の範囲に墨が出る"
        );
        let outside: Vec<u8> = px
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let (x, y) = ((i % size.0 as usize) as i32, (i / size.0 as usize) as i32);
                let r = range.translate(PAD, PAD);
                !(r.left..r.right).contains(&x) || !(r.top..r.bottom).contains(&y)
            })
            .flat_map(|(_, p)| *p)
            .collect();
        assert!(!ink(&outside), "{mode:?}: 行の範囲の外に墨が出ない");
    }
}

/// 数の色（既定の字・装飾の色の字・重ね表示の帯と字）は筆を作る所で合成の色空間へ入り、`F16` の的の
/// 読み戻し（ガンマのかけ直し）でも `U8` と同じ sRGB の値（±1）に戻る。替えた後の筆は前の色空間の筆を使わない。
#[test]
fn numeric_colors_read_back_as_their_srgb_value_in_both_modes() {
    const GRAY: (u8, u8, u8) = (0x80, 0x80, 0x80);
    const DARK: (u8, u8, u8) = (0x40, 0x40, 0x40);
    let k = 2.0;
    let mode = WritingMode::HorizontalTb;
    let mut rig = Rig::new();
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let mut font = ResolvedFont::resolve(&line_model());
    font.color = GRAY;
    font.looks.default.color = GRAY;
    let mut look = font.looks.default.clone();
    look.color = DARK;
    let (styles, dark) = table_with(&look, &font.looks.default);
    let mut canvas = line_canvas(&mut rig, &font, mode, "■■■");
    let mut hovered = (0.0, 0.0);
    for r in &mut canvas.residents {
        if let ResidentContent::GlyphRun(run) = &mut r.content {
            Arc::make_mut(&mut run.glyphs)[1].style = dark;
            let g = &run.glyphs[2];
            hovered = (g.inline_pos, g.inline_pos + g.advance);
        }
    }
    let canvas = choice_canvas_from(&canvas, |run| ChoiceLineContent {
        run: run.clone(),
        segments: vec![ChoiceRowSegment {
            ordinal: 0,
            inline_range: hovered,
        }]
        .into(),
        hovered: Some(0),
        highlight: Some(HighlightPaint {
            fill: GRAY,
            text: GRAY,
        }),
        band_extent: run.size.1,
        band_offset: 0.0,
    });
    let size = physical(CANVAS, k);
    for compose in [ComposeMode::U8, ComposeMode::F16, ComposeMode::U8] {
        exec.set_compose_mode(compose);
        let (draw, range) = lines_of(&mut exec, &canvas, &font, mode, &styles, k).swap_remove(0);
        let recorded = exec.record_line(&draw, range, k).expect("記録");
        let px = replay_in(&mut exec, size, compose, &recorded.list, (PAD, PAD));
        let opaque: Vec<[u8; 4]> = crop(&px, size, range.translate(PAD, PAD))
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .filter(|p| p[3] == 255)
            .collect();
        let near = |p: &[u8; 4], (v, _, _): (u8, u8, u8)| p[..3].iter().all(|c| c.abs_diff(v) <= 1);
        for value in [GRAY, DARK] {
            assert!(
                opaque.iter().any(|p| near(p, value)),
                "{compose:?}: {value:?} の不透明な画素が出る"
            );
        }
        let stray: Vec<_> = opaque
            .iter()
            .filter(|p| !near(p, GRAY) && !near(p, DARK))
            .collect();
        assert!(
            stray.is_empty(),
            "{compose:?}: 不透明な画素は数の色の sRGB の値に戻る（外れ {} 個・例 {:?}）",
            stray.len(),
            stray.first()
        );
    }
}
