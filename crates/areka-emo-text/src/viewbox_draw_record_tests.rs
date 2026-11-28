//! 1 行の命令の列の記録と、既定の丸の印の焼いた絵（実 GPU で再生して読み戻す）。

use std::sync::Arc;

use areka_emo_present::balloon_marker::MarkerImage;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COMPOSITE_MODE_SOURCE_OVER;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1CommandList, ID2D1Image,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_GLYPH_IMAGE_FORMATS, DWRITE_GLYPH_IMAGE_FORMATS_COLR,
    DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE, DWRITE_GLYPH_IMAGE_FORMATS_PNG,
    DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8, DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::d2d::D2D1DeviceContextExt;

use super::ViewboxExecutor;
use super::render::LineDraw;
use super::test_support::{Rig, glyph_items, layout_frame, live_diff_model_font};
use super::underline::has_bitmap_formats;
use crate::draw::{DWriteMetrics, ResolvedFont};
use crate::inline_marker::{InlineMarkerLook, MARKER_GLYPH};
use crate::layout::WrapPlan;
use crate::look::StyleTable;
use crate::region::TextRegion;
use crate::state::TextLayerConfig;
use crate::surface::TextSurface;
use crate::viewbox::{PxRect, line_range};
use crate::writing::WritingMode;

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];
/// 台詞の区画（画像の画素）と、再生する面（区画より広い）の寸。
const REGION: (u32, u32) = (120, 120);
const CANVAS: (u32, u32) = (260, 260);
/// 区画の外へ出る墨も面に残るように、再生の原点を面の内側へずらす量（物理ピクセル）。
const PAD: i32 = 16;

/// 1 行目の描きの部品と行の範囲（送りを含まない区画の座標）を、本番と同じ実測の送り幅で組む。
fn first_line(
    rig: &Rig,
    exec: &mut ViewboxExecutor,
    mode: WritingMode,
    k: f32,
    text: &str,
    look: InlineMarkerLook,
    underline: bool,
) -> (LineDraw, PxRect) {
    // 書き始めを書字の角に委ねる（縦書きの右から左の列が区画の内側に来る）。
    let model = live_diff_model_font(None, Some(20));
    let mut font = ResolvedFont::resolve(&model);
    font.inline_marker = look;
    font.looks.default.underline = underline;
    let region = TextRegion::resolve(&model, REGION, mode);
    let styles = StyleTable::default();
    let factory = rig
        .core
        .dwrite_factory()
        .expect("GraphicsCore::dwrite_factory 失敗")
        .clone();
    let metrics = DWriteMetrics::new(&factory, &font, mode, &TextLayerConfig::default())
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
    let resident = &canvas.residents[0];
    let format = exec.ensure_format(&font, mode).expect("書式");
    let overhang = exec
        .line_overhang(0, resident, &format, &font, mode, &styles, k)
        .expect("はみ出し");
    let draw = exec
        .line_draw(0, resident, &format, &font, mode, &styles, k, 0.0, None)
        .expect("描きの部品")
        .expect("字のある行");
    let range = line_range(resident, k, overhang).expect("行の範囲");
    (draw, range)
}

/// 命令の列を恒等の変換・`NEAREST_NEIGHBOR` で `offset` に置いて面へ描き、読み戻す。
fn replay(
    exec: &mut ViewboxExecutor,
    surface: &mut TextSurface,
    list: &ID2D1CommandList,
    offset: (i32, i32),
) -> Vec<u8> {
    let surface = surface.legacy_mut().expect("自前の供給面");
    let target = exec.target_for(surface.back_tex()).expect("描き先");
    // SAFETY: 生きている DC と描き先。描いた後に的を外す。
    unsafe {
        exec.dc.SetTarget(&target);
        exec.dc.BeginDraw();
    }
    exec.dc.clear(None);
    exec.dc.set_transform(&Matrix3x2::identity());
    // SAFETY: 同じ DC で記録して閉じた命令の列を、BeginDraw の中で描く。
    unsafe {
        exec.dc.DrawImage(
            list,
            Some(&Vector2 {
                X: offset.0 as f32,
                Y: offset.1 as f32,
            }),
            None,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        );
        let end = exec.dc.EndDraw(None, None);
        exec.dc.SetTarget(None::<&ID2D1Image>);
        end.expect("EndDraw(再生)");
    }
    surface.flip();
    surface.read_back().expect("read_back")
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
            let mut exec = ViewboxExecutor::new(&rig.core).expect("ViewboxExecutor::new 失敗");
            let mut surface = rig.attach_legacy(CANVAS, k);
            let (draw, range) = first_line(
                &rig,
                &mut exec,
                mode,
                k,
                &format!("{MARKER_GLYPH}あgj😀"),
                InlineMarkerLook::Dot,
                true,
            );
            let recorded = exec.record_line(&draw, k).expect("記録");
            assert!(recorded.range_independent, "{mode:?} k={k}: 宣言は真");
            let px = replay(&mut exec, &mut surface, &recorded.list, (PAD, PAD));
            let (w, _) = surface.size();
            let inside = range.translate(PAD, PAD);
            assert_on_surface(inside, surface.size());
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
    let rig = Rig::new();
    let mut exec = ViewboxExecutor::new(&rig.core).expect("ViewboxExecutor::new 失敗");
    let green = Arc::new(MarkerImage {
        width: 4,
        height: 4,
        bgra: [0u8, 255, 0, 255].repeat(16),
    });
    let (draw, _) = first_line(
        &rig,
        &mut exec,
        WritingMode::HorizontalTb,
        1.5,
        &format!("{MARKER_GLYPH}あ"),
        InlineMarkerLook::Image(green),
        false,
    );
    let recorded = exec.record_line(&draw, 1.5).expect("記録");
    assert!(!recorded.range_independent, "印の絵の行は宣言しない");
}

/// 同じ鍵の丸の絵は作り直さず、置く矩形は整数の物理ピクセルで一辺 2(⌈半径⌉+1)+1。
#[test]
fn dot_bitmap_is_baked_once_per_key_and_placed_on_whole_pixels() {
    let rig = Rig::new();
    let mut exec = ViewboxExecutor::new(&rig.core).expect("ViewboxExecutor::new 失敗");
    let (draw, _) = first_line(
        &rig,
        &mut exec,
        WritingMode::HorizontalTb,
        1.25,
        &format!("{MARKER_GLYPH}あ"),
        InlineMarkerLook::Dot,
        false,
    );
    let _first = exec.record_line(&draw, 1.25).expect("記録");
    let _second = exec.record_line(&draw, 1.25).expect("記録");
    assert_eq!(exec.dots_baked, 1, "同じ行を 2 回記録しても丸の絵は 1 枚");

    let brush = draw.text_brush.clone();
    let dot = |x: f32, y: f32, r: f32| D2D1_ELLIPSE {
        point: Vector2 { X: x, Y: y },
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
}

/// 丸の印の行を送りの位置（整数の物理ピクセル）を変えて再生した画素は、どの位置でもバイトで一致する。
#[test]
fn dot_line_pixels_match_byte_for_byte_at_shifted_scroll_positions() {
    let mut rig = Rig::new();
    for mode in MODES {
        for k in SCALES {
            let mut exec = ViewboxExecutor::new(&rig.core).expect("ViewboxExecutor::new 失敗");
            let mut surface = rig.attach_legacy(CANVAS, k);
            let (draw, range) = first_line(
                &rig,
                &mut exec,
                mode,
                k,
                &format!("{MARKER_GLYPH}あ{MARKER_GLYPH}い"),
                InlineMarkerLook::Dot,
                false,
            );
            let recorded = exec.record_line(&draw, k).expect("記録");
            let size = surface.size();
            let shots: Vec<Vec<u8>> = [0, 37, 61]
                .into_iter()
                .map(|s| {
                    let offset = match mode {
                        WritingMode::HorizontalTb => (PAD, PAD + s),
                        _ => (PAD + s, PAD),
                    };
                    let px = replay(&mut exec, &mut surface, &recorded.list, offset);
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

/// 絵の形の字形を持つ顔だけが宣言を妨げる（輪郭・層の形の色つきの字は妨げない）。
#[test]
fn only_bitmap_glyph_formats_block_the_declaration() {
    let formats = |bits: &[DWRITE_GLYPH_IMAGE_FORMATS]| {
        DWRITE_GLYPH_IMAGE_FORMATS(bits.iter().fold(0, |acc, f| acc | f.0))
    };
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
