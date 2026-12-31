//! 動く字の置き方と切り抜き（COM 層）。

use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::{D2D1Bitmap1, D2D1CommandList, D2D1DeviceContext};
use wintf::numerics::RectF;

use super::device_err;
use super::fade::FadeRow;
use super::nodes::RecordedLine;
use super::pictures::Picture;
use super::render::LineDraw;
use super::underline::{ClassOf, GlyphInk, RowFaces, glyph_inks};
use crate::TextLayerError;
use crate::bindings::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Image,
    ID2D1SolidColorBrush, IDWriteFactory2,
};
use crate::viewbox::{GlyphPose, LineFade, PxRect};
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

/// 1 行の字の絵（1 枚ごとに、残りの絵の区切りと同じ並びの絵を持つ）。
pub(super) struct GlyphBitmaps {
    /// 薄れの組の字の番号の並びごとの絵。
    pub groups: Vec<(Vec<u32>, Vec<Picture>)>,
    /// 動いている字の番号と、`shared` の中のその字の置き場。
    pub moving: Vec<(u32, GlyphPicture)>,
    /// 枠の重ならない動いている字を共に焼いた絵。
    pub shared: Vec<Vec<Picture>>,
}

impl GlyphBitmaps {
    /// `fade` の組と動いている字が全部ここに在れば、その字の絵。
    pub(super) fn reuse(self, fade: &LineFade) -> Option<GlyphBitmaps> {
        let held = |glyph: u32| self.moving.iter().any(|(g, _)| *g == glyph);
        if !fade.moving().iter().all(|g| held(g.glyph)) {
            return None;
        }
        let groups = fade
            .groups()
            .iter()
            .map(|(_, members)| self.groups.iter().find(|(m, _)| m == members).cloned())
            .collect::<Option<_>>()?;
        Some(GlyphBitmaps { groups, ..self })
    }
}

/// どの字をどの字の絵に焼くか（番号は、薄れの組の絵の後ろに、動いている字の絵が続く）。
pub(super) struct PicturePlan {
    /// 動いている字の番号と、動いている字の絵の中の置き場。
    pub moving: Vec<(u32, GlyphPicture)>,
    /// [`LineFade::parts`] の集まりごとの、焼く絵の番号（焼かないなら `None`）。
    pub picture_of: Vec<Option<usize>>,
    /// 焼く絵の枚数。
    pub count: usize,
    /// 行の書体の顔と字形の形。
    pub faces: RowFaces,
}

/// 見分けの筆を差した行 `draw` の、途中の字を焼く絵を決める（`fresh` が偽なら、どの字の絵も焼かない）。
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_pictures(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    draw: &LineDraw,
    k: f32,
    range: PxRect,
    mode: WritingMode,
    fade: &LineFade,
    fresh: bool,
    class: &mut ClassOf,
) -> Result<PicturePlan, TextLayerError> {
    let grouped = fade.groups().len();
    let origin = match mode {
        WritingMode::HorizontalTb => draw.origin.x,
        WritingMode::VerticalRl | WritingMode::VerticalLr => draw.origin.y,
    };
    let (parts, marked): (Vec<usize>, Vec<_>) = draw
        .marks
        .iter()
        .filter(|m| fresh && m.group as usize >= grouped)
        .map(|m| {
            let advance = (origin + m.advance.0, origin + m.advance.1);
            let brush = &m.brush;
            (m.group as usize, MarkedGlyph { brush, advance })
        })
        .unzip();
    let (pictures, faces) = glyph_pictures(dc, factory, draw, k, range, mode, &marked, class)?;
    let mut plan = PicturePlan {
        moving: Vec::with_capacity(pictures.len()),
        picture_of: vec![None; grouped + fade.moving().len()],
        count: if fresh { grouped } else { 0 },
        faces,
    };
    for (part, picture) in plan.picture_of.iter_mut().take(plan.count).enumerate() {
        *picture = Some(part);
    }
    for (part, at) in parts.into_iter().zip(pictures) {
        let picture = grouped + at.picture;
        plan.picture_of[part] = Some(picture);
        plan.count = plan.count.max(picture + 1);
        plan.moving.push((fade.moving()[part - grouped].glyph, at));
    }
    Ok(plan)
}

/// 字の枠を測り、枠が重ならない字を同じ絵へ割り当てる（並びは `glyphs` の順）。行の書体の顔と字形の形も返す。
#[allow(clippy::too_many_arguments)]
pub(super) fn glyph_pictures(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    draw: &LineDraw,
    k: f32,
    range: PxRect,
    mode: WritingMode,
    glyphs: &[MarkedGlyph],
    class: &mut ClassOf,
) -> Result<(Vec<GlyphPicture>, RowFaces), TextLayerError> {
    let marks: Vec<_> = glyphs.iter().map(|g| g.brush).collect();
    let origin = (draw.origin.x, draw.origin.y);
    let (inks, faces) = glyph_inks(
        dc,
        factory,
        &draw.layout,
        k,
        origin,
        &draw.shift,
        &marks,
        class,
    )?;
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
    Ok((pictures, faces))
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

/// 区切り `tile` の絵 `bitmap` の `at` の部分を置く（変形は呼び手が決める）。
fn put(
    dc: &D2D1DeviceContext,
    at: PxRect,
    tile: PxRect,
    bitmap: &ID2D1Bitmap1,
    opacity: f32,
    how: i32,
) {
    let rect = |r: PxRect| RectF {
        left: r.left as f32,
        top: r.top as f32,
        right: r.right as f32,
        bottom: r.bottom as f32,
    };
    dc.draw_bitmap(
        D2D1Bitmap1::from_ref(bitmap),
        Some(&rect(at)),
        opacity,
        how,
        Some(&rect(at.translate(-tile.left, -tile.top))),
    );
}

/// 区切り `tile` の絵 `bitmap` の、`settled` の中の部分だけを 1:1 で置く。
pub(super) fn put_still(
    dc: &D2D1DeviceContext,
    settled: PxRect,
    tile: PxRect,
    bitmap: &ID2D1Bitmap1,
    opacity: f32,
) {
    if let Some(at) = settled.intersect(tile) {
        let how = D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR;
        put(dc, at, tile, bitmap, opacity, how);
    }
}

/// 定位置の字の絵を姿の所へ運ぶ変形と補間（ずれだけなら整数の物理ピクセルの平行移動、傾きがあれば中心のまわりに回してからずらす）。
fn posed(pose: &GlyphPose, k: f32) -> (Matrix3x2, i32) {
    let (dx, dy) = (pose.offset.0 * k, pose.offset.1 * k);
    if pose.tilt == 0.0 {
        let whole = Matrix3x2::translation(dx.round(), dy.round());
        return (whole, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR);
    }
    let center = Vector2 {
        x: pose.center.0 * k,
        y: pose.center.1 * k,
    };
    let turned = Matrix3x2::rotation_around(pose.tilt, center) * Matrix3x2::translation(dx, dy);
    (turned, D2D1_INTERPOLATION_MODE_LINEAR)
}

/// `drawn` と、字の枠を `to` で運んだ先の外接矩形（外向きに丸めて 1 物理ピクセル足す）の和。
fn reach(mut drawn: PxRect, cell: PxRect, to: &Matrix3x2) -> PxRect {
    for x in [cell.left as f32, cell.right as f32] {
        for y in [cell.top as f32, cell.bottom as f32] {
            let (x, y) = (
                x * to.m11 + y * to.m21 + to.m31,
                x * to.m12 + y * to.m22 + to.m32,
            );
            drawn.left = drawn.left.min((x.floor() as i32).saturating_sub(1));
            drawn.top = drawn.top.min((y.floor() as i32).saturating_sub(1));
            drawn.right = drawn.right.max((x.ceil() as i32).saturating_add(1));
            drawn.bottom = drawn.bottom.max((y.ceil() as i32).saturating_add(1));
        }
    }
    drawn
}

/// 焼いた絵を置く命令の列（印の矩形と枠の絵 → 残りの絵 → 薄れの組の並びの順 → 動いている字の番号の順。どの字も今の不透明度で、0 なら置かない）。
/// 動いている字のほかは 1:1 で、動いている字は拡大率 `k` の今の姿で置く。定位置の字は `settled`（行の範囲か、
/// 文字の領域の縁で切った所）の中だけに置き、描く範囲は `settled` から、動いた字の届く所まで広げる。
pub(super) fn place(
    dc: &D2D1DeviceContext,
    row: &FadeRow,
    fade: &LineFade,
    settled: PxRect,
    k: f32,
) -> Result<RecordedLine, TextLayerError> {
    let raw = dc.as_interface::<ID2D1DeviceContext>();
    // SAFETY: 生きている DC から命令の列を作るだけ。
    let list = unsafe { raw.CreateCommandList() }
        .map_err(device_err("CreateCommandList(途中の字のある行の記録)"))?;
    // SAFETY: 的は直後の EndDraw の後に必ず外す。
    unsafe {
        raw.SetTarget(&list);
        raw.BeginDraw();
    }
    dc.set_transform(&Matrix3x2::identity());
    for b in &row.boxes {
        let opacity = b.opacity(fade).unwrap_or(1.0);
        let Some(within) = settled.intersect(b.cell).filter(|_| opacity > 0.0) else {
            continue;
        };
        for ((tile, _), picture) in row.rest.iter().zip(&row.box_pictures[b.picture]) {
            put_still(dc, within, *tile, &picture.bitmap, opacity);
        }
    }
    for (tile, picture) in &row.rest {
        put_still(dc, settled, *tile, &picture.bitmap, 1.0);
    }
    for ((bits, _), (_, pictures)) in fade.groups().iter().zip(&row.glyphs.groups) {
        let opacity = f32::from_bits(*bits);
        if opacity <= 0.0 {
            continue;
        }
        for ((tile, _), picture) in row.rest.iter().zip(pictures) {
            put_still(dc, settled, *tile, &picture.bitmap, opacity);
        }
    }
    let split = row.rest.len() > 1;
    if split {
        // 縁をなめらかにしたままでは、傾いた字の区切りの境が両側とも薄まり、すき間の線が出る。
        // SAFETY: 描いている最中の DC の縁の描き方を替えるだけ。ループの後で戻す。
        unsafe { raw.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED) };
    }
    let mut content = settled;
    for g in fade.moving().iter().filter(|g| g.opacity > 0.0) {
        let Some((_, at)) = row.glyphs.moving.iter().find(|(n, _)| *n == g.glyph) else {
            continue;
        };
        let (transform, how) = posed(&g.pose, k);
        dc.set_transform(&transform);
        let within = if g.pose.offset == (0.0, 0.0) && g.pose.tilt == 0.0 {
            settled
        } else {
            content = reach(content, at.cell, &transform);
            at.cell
        };
        for ((tile, _), picture) in row.rest.iter().zip(&row.glyphs.shared[at.picture]) {
            let shown = at.cell.intersect(within);
            if let Some(part) = shown.and_then(|shown| shown.intersect(*tile)) {
                put(dc, part, *tile, &picture.bitmap, g.opacity, how);
            }
        }
    }
    dc.set_transform(&Matrix3x2::identity());
    if split {
        // SAFETY: 描いている最中の DC の縁の描き方を既定へ戻すだけ。
        unsafe { raw.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    }
    // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
    let end = unsafe { raw.EndDraw(None, None) }.ok();
    // SAFETY: 的を外すだけ。
    unsafe { raw.SetTarget(None::<&ID2D1Image>) };
    end.map_err(device_err("EndDraw(途中の字のある行の記録)"))?;
    let list = D2D1CommandList::new(list);
    list.close()
        .map_err(device_err("Close(途中の字のある行の記録)"))?;
    let glyphs = row.glyphs.groups.iter().map(|(_, tiles)| tiles);
    let glyphs = glyphs.chain(&row.glyphs.shared).chain(&row.box_pictures);
    let glyphs = glyphs.flatten();
    let pictures = row.rest.iter().map(|(_, picture)| picture).chain(glyphs);
    Ok(RecordedLine {
        list,
        content,
        range_independent: row.range_independent
            && fade.moving().iter().all(|g| g.pose.tilt == 0.0),
        holds: pictures.map(|p| p.hold.clone()).collect(),
    })
}

#[cfg(test)]
#[path = "viewbox_draw_pose_tests.rs"]
mod tests;
