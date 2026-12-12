//! 動く字の置き方と切り抜き（COM 層）。

use super::render::LineDraw;
use super::underline::{GlyphInk, glyph_inks};
use crate::TextLayerError;
use crate::bindings::{ID2D1DeviceContext, ID2D1SolidColorBrush, IDWriteFactory2};
use crate::viewbox::PxRect;
use crate::writing::WritingMode;

/// 枠を測る字 1 つ（その字だけに差した見分けの筆と、行の中の向きの送りの区間（`LineDraw::origin` 込みの image px））。
pub(super) struct MarkedGlyph<'a> {
    pub brush: &'a ID2D1SolidColorBrush,
    pub advance: (f32, f32),
}

/// 字の絵の番号と、その絵の中の字の枠（行の範囲と同じ座標の物理ピクセル）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GlyphPicture {
    pub picture: usize,
    pub cell: PxRect,
}

/// 字の枠を測り、枠が重ならない字を同じ絵へ割り当てる（並びは `glyphs` の順）。行の書体の顔が絵の形の字形を持つかも返す。
#[cfg_attr(not(test), expect(dead_code))]
pub(super) fn glyph_pictures(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    draw: &LineDraw,
    k: f32,
    range: PxRect,
    mode: WritingMode,
    glyphs: &[MarkedGlyph],
) -> Result<(Vec<GlyphPicture>, bool), TextLayerError> {
    let marks: Vec<_> = glyphs.iter().map(|g| g.brush).collect();
    let origin = (draw.origin.x, draw.origin.y);
    let (inks, bitmap_faces) =
        glyph_inks(dc, factory, &draw.layout, k, origin, &draw.shift, &marks)?;
    let cells: Vec<_> = glyphs
        .iter()
        .zip(&inks)
        .map(|(g, ink)| glyph_cell(range, k, mode, g.advance, ink))
        .collect();
    let pictures = share_pictures(&cells)
        .into_iter()
        .zip(cells)
        .map(|(picture, cell)| GlyphPicture { picture, cell })
        .collect();
    Ok((pictures, bitmap_faces))
}

/// 字の枠（行の中の向きは送りの幅とインクの和の外側へ 1 物理ピクセル・行に直交する向きは行の範囲の全部）。
fn glyph_cell(
    range: PxRect,
    k: f32,
    mode: WritingMode,
    advance: (f32, f32),
    ink: &GlyphInk,
) -> PxRect {
    let inline_x = mode == WritingMode::HorizontalTb;
    let (mut start, mut end) = (advance.0 * k, advance.1 * k);
    if let Some(b) = ink.bounds {
        let (near, far) = if inline_x {
            (b.left, b.right)
        } else {
            (b.top, b.bottom)
        };
        (start, end) = (start.min(near), end.max(far));
    }
    // 測りが色つきの字形の層を全部含むとは限らない。
    let spread = ink.color_em * 0.5 * k;
    let start = ((start - spread).floor() as i32).saturating_sub(1);
    let end = ((end + spread).ceil() as i32).saturating_add(1);
    let within = |v: i32, low: i32, high: i32| v.max(low).min(high);
    if inline_x {
        PxRect {
            left: within(start, range.left, range.right),
            right: within(end, range.left, range.right),
            ..range
        }
    } else {
        PxRect {
            top: within(start, range.top, range.bottom),
            bottom: within(end, range.top, range.bottom),
            ..range
        }
    }
}

/// 枠が重ならない最初の絵の番号を、枠の並びの順に決める（入る絵が無ければ 1 枚足す）。
pub(super) fn share_pictures(cells: &[PxRect]) -> Vec<usize> {
    let overlap = |a: &PxRect, b: &PxRect| {
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
    };
    let mut pictures: Vec<Vec<&PxRect>> = Vec::new();
    cells
        .iter()
        .map(|cell| {
            let free = pictures
                .iter()
                .position(|held| held.iter().all(|other| !overlap(other, cell)));
            let picture = free.unwrap_or_else(|| {
                pictures.push(Vec::new());
                pictures.len() - 1
            });
            pictures[picture].push(cell);
            picture
        })
        .collect()
}

#[cfg(test)]
#[path = "viewbox_draw_pose_tests.rs"]
mod tests;
