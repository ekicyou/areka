//! 途中の字の絵の覚え・焼き分け・見分けの筆の差し外し。

use std::collections::BTreeMap;

use windows_core::{IUnknown, Interface};
use windows_numerics::Matrix3x2;
use wintf::com::shared::D2D1Bitmap1;
use wintf::ecs::color::{ComposeMode, brush_color, intermediate_format, prepare_dc};
use wintf::ecs::types::ColorF;
use wintf::numerics::RectF;

use super::decoration::{marker_ranges, segment_glyphs};
use super::glyphs::{ColorPath, GlyphTarget, MarkShift, StruckLine, draw_layout_split_at};
use super::nodes::RecordedLine;
use super::pictures::{Picture, PictureUse};
use super::pose::{GlyphBitmaps, PicturePlan, place, plan_pictures, share_pictures};
use super::record::{LineInput, row_tiles};
use super::render::{LineDraw, MarkerPaint, text_points};
use super::underline::paint_level;
use super::{ViewboxExecutor, color_f, device_err, none_err};
use crate::TextLayerError;
use crate::bindings::{
    D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, DWRITE_TEXT_RANGE, ID2D1Bitmap1, ID2D1Brush,
    ID2D1DeviceContext, ID2D1Image, ID2D1SolidColorBrush, IDWriteTextLayout,
};
use crate::canvas::{Resident, ResidentContent};
use crate::draw::ResolvedFont;
use crate::inline_marker::MARKER_GLYPH;
use crate::layout::PositionedGlyph;
use crate::look::{StyleId, StyleTable};
use crate::viewbox::{LineFade, LineGlyphFade, LineKey, LineSpec, PxRect, glyph_text_range};
use crate::writing::WritingMode;

/// 途中の字（薄れている字・動いている字）のある行の焼いた絵の覚え（行の番号ごと）。焼いた絵は書き換えない。
#[derive(Default)]
pub(super) struct FadePictures {
    pub(super) rows: BTreeMap<usize, FadeRow>,
    /// テスト観測用: 残りの絵を焼いた回数（行ごとに 1）。
    #[cfg(test)]
    pub(super) rest_bakes: usize,
    /// テスト観測用: 字の絵を焼いた枚数（薄れの組ごとに 1 と、動いている字の絵ごとに 1）。
    #[cfg(test)]
    pub(super) glyph_bakes: usize,
}

#[cfg(test)]
impl FadePictures {
    /// 覚えている行の数。
    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }
}

/// 1 行の焼いた絵（区切りごとの残りの絵と、字の絵と、印の矩形と枠の絵）。絵を持つ間は、その札も持つ。
pub(super) struct FadeRow {
    key: LineKey,
    pub rest: Vec<(PxRect, Picture)>,
    pub glyphs: GlyphBitmaps,
    /// 残りの絵の下に置く、選択肢ごとの矩形と枠（描く順）。
    pub boxes: Vec<FadeBox>,
    /// `boxes` を焼いた絵（1 枚ごとに、残りの絵の区切りと同じ並びの絵を持つ）。
    pub box_pictures: Vec<Vec<Picture>>,
    pub range_independent: bool,
}

/// 選択肢 1 つの矩形と枠。
pub(super) struct FadeBox {
    /// 選択肢の行の中の番号（`LineDraw::bands` の 3 つ目の値）。
    segment: usize,
    /// 選択肢の字の番号。
    glyphs: Vec<u32>,
    /// 焼いた絵の番号と、その絵の中の枠（行の範囲と同じ座標の物理ピクセル）。
    pub picture: usize,
    pub cell: PxRect,
}

impl FadeBox {
    /// 最も濃い字の不透明度（途中でない字を含むか、字が無ければ `None`）。
    pub(super) fn opacity(&self, fade: &LineFade) -> Option<f32> {
        let mut most = None;
        for &glyph in &self.glyphs {
            most = Some(fade.opacity(glyph)?.max(most.unwrap_or(0.0)));
        }
        most
    }
}

/// 途中の字を含む選択肢が在る行の、選択肢ごとの矩形と枠（無ければ空で、矩形と枠は残りの絵へ焼く）。
///
/// 字の絵へ焼くと、ほかの字の絵より上に重なるので、どの字よりも下に置く別の絵へ焼く。
fn fading_boxes(
    draw: &LineDraw,
    resident: &Resident,
    glyphs: &[PositionedGlyph],
    fade: &LineFade,
    k: f32,
) -> Vec<FadeBox> {
    let ResidentContent::Choice(choice) = &resident.content else {
        return Vec::new();
    };
    let mut boxes: Vec<FadeBox> = Vec::new();
    for (rect, _, segment) in &draw.bands {
        let cell = PxRect {
            left: (rect.left * k).floor() as i32,
            top: (rect.top * k).floor() as i32,
            right: (rect.right * k).ceil() as i32,
            bottom: (rect.bottom * k).ceil() as i32,
        };
        match boxes.last_mut().filter(|b| b.segment == *segment) {
            Some(FadeBox { cell: held, .. }) => {
                *held = PxRect {
                    left: held.left.min(cell.left),
                    top: held.top.min(cell.top),
                    right: held.right.max(cell.right),
                    bottom: held.bottom.max(cell.bottom),
                }
            }
            None => boxes.push(FadeBox {
                segment: *segment,
                glyphs: segment_glyphs(glyphs, &choice.segments[*segment]),
                picture: 0,
                cell,
            }),
        }
    }
    if boxes.iter().all(|b| b.opacity(fade).is_none()) {
        return Vec::new();
    }
    let cells: Vec<_> = boxes.iter().map(|b| b.cell).collect();
    for (b, picture) in boxes.iter_mut().zip(share_pictures(&cells)) {
        b.picture = picture;
    }
    boxes
}

/// 焼き分けで塗る線 1 片（下線か打ち消し線）。
pub(super) struct LinePiece {
    pub rect: D2D_RECT_F,
    pub transform: Matrix3x2,
    pub brush: ID2D1Brush,
    /// 区間の効果だった見分けの筆の並びの中の番号（見分けの筆でなければ `None`）。
    pub mark: Option<usize>,
    /// 見分けの筆を差す前の効果。
    pub before: ReplacedEffect,
    /// 印の線の色（作者の線は `None`）。
    pub pen: Option<[u32; 4]>,
}

/// 差す前にその区間に差さっていた効果の見分け（線の継ぎ目の決まりが比べる）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplacedEffect {
    /// 効果なし（既定の文字の色）。
    None,
    /// 印が決めた文字の色の筆（合成の色空間へ直した色の 4 成分のビット）。
    Marker([u32; 4]),
    /// 装飾の色の筆（合成の色空間へ直した色の 4 成分のビット）。
    Decoration([u32; 4]),
}

/// 見分けの筆 1 本（集まりの番号・差した筆・差す前の効果）。
pub(super) struct FadeMark {
    /// [`LineFade::parts`] の並びの中の番号。
    pub group: u32,
    pub brush: ID2D1SolidColorBrush,
    pub replaced: ReplacedEffect,
    /// 差した字を含む、行の中の向きの区間（行の座標）。線の従う DirectWrite の差す前の位置と、印の従う配置の位置の両方を含む。
    pub advance: (f32, f32),
}

impl ViewboxExecutor {
    /// 焼いた（残りの絵, 字の絵）の累計（テストだけの読み口）。
    #[cfg(test)]
    pub(crate) fn fade_bakes(&self) -> (usize, usize) {
        (
            self.fade_pictures.rest_bakes,
            self.fade_pictures.glyph_bakes,
        )
    }

    /// このフレームの行ごとの途中の字を渡す（空なら今と同じ道）。
    pub(crate) fn set_line_fades(&mut self, fades: Vec<LineGlyphFade>) {
        self.line_fades = fades;
    }

    /// 集めた行の鍵に途中の字の欄を入れる。
    pub(super) fn apply_fades(&mut self, specs: &mut [LineSpec]) {
        for spec in specs {
            let fade = self
                .line_fades
                .iter()
                .find(|f| f.line == spec.index)
                .and_then(|f| LineFade::new(&f.glyphs, &f.moving));
            spec.key.set_fade(fade);
        }
    }

    /// このフレームで欄を持たなかった行の覚えを捨てる。
    pub(super) fn retire_fade_pictures(&mut self, specs: &[LineSpec]) {
        self.fade_pictures.rows.retain(|index, _| {
            specs
                .iter()
                .any(|spec| spec.index == *index && spec.key.fade().is_some())
        });
    }

    /// 絵の覚えを全部捨てる（消去・合成の色空間や書式の替わり・記録の失敗）。
    pub(super) fn forget_fade_pictures(&mut self) {
        self.fade_pictures.rows.clear();
    }

    /// 行 `index` の途中の字へ見分けの筆を差し（動いている字は 1 字に 1 本）、差して動いた字を戻すずれと返す（無ければ空を返し、何も差さない）。
    ///
    /// 筆の色は `line_draw` がその字に差したのと同じ決め方（印の文字の色 → 装飾の色 → 既定の文字の色）で引く。
    pub(super) fn mark_fading(
        &mut self,
        index: usize,
        layout: &IDWriteTextLayout,
        resident: &Resident,
        font: &ResolvedFont,
        styles: &StyleTable,
        mode: WritingMode,
    ) -> Result<(Vec<FadeMark>, MarkShift), TextLayerError> {
        let Some(fade) = self
            .line_fades
            .iter()
            .find(|f| f.line == index)
            .and_then(|f| LineFade::new(&f.glyphs, &f.moving))
        else {
            return Ok(Default::default());
        };
        let (run, choice) = match &resident.content {
            ResidentContent::GlyphRun(run) => (run, None),
            ResidentContent::Choice(choice) => (&choice.run, Some(choice)),
            ResidentContent::Image(_) | ResidentContent::Surface(_) => {
                return Ok(Default::default());
            }
        };
        let marked = choice.map_or_else(Vec::new, |choice| {
            marker_ranges(&run.glyphs, &choice.segments).text
        });
        let bits = |rgb| color_bits(brush_color(color_f(rgb), self.compose));
        let default = &font.looks.default;
        let length = run
            .glyphs
            .iter()
            .map(|g| g.text.encode_utf16().count() as u32)
            .sum();
        let before = text_points(layout, length)?;
        let vertical = mode != WritingMode::HorizontalTb;
        let inline = |at: u32| {
            let point = before[at as usize];
            if vertical { point.y } else { point.x }
        };
        let mut marks: Vec<FadeMark> = Vec::new();
        for (group, members) in fade.parts().enumerate() {
            let group = group as u32;
            for &glyph in members {
                let Some(g) = run.glyphs.get(glyph as usize) else {
                    continue;
                };
                let (start, length) = glyph_text_range(&run.glyphs, glyph as usize);
                let text = marked
                    .iter()
                    .find(|(r, _)| start >= r.startPosition && start < r.startPosition + r.length)
                    .map(|(_, text)| *text);
                let look = styles.resolve(g.style, default);
                let decorated = (g.style != StyleId::DEFAULT && look.color != default.color)
                    .then_some(look.color);
                let (rgb, replaced) = match (text, decorated) {
                    (Some(rgb), _) => (rgb, ReplacedEffect::Marker(bits(rgb))),
                    (None, Some(rgb)) => (rgb, ReplacedEffect::Decoration(bits(rgb))),
                    (None, None) => (font.color, ReplacedEffect::None),
                };
                let at = match marks
                    .iter()
                    .position(|m| m.group == group && m.replaced == replaced)
                {
                    Some(at) => at,
                    None => {
                        // 筆の覚えは通さない: 組ごとに別の同一性が要る。
                        let brush = self
                            .dc
                            .create_solid_color_brush(&brush_color(color_f(rgb), self.compose))
                            .map_err(device_err("CreateSolidColorBrush(見分けの筆)"))?;
                        marks.push(FadeMark {
                            group,
                            brush: brush.as_interface::<ID2D1SolidColorBrush>().clone(),
                            replaced,
                            advance: (f32::INFINITY, f32::NEG_INFINITY),
                        });
                        marks.len() - 1
                    }
                };
                let spans = [
                    inline(start),
                    inline(start + length),
                    g.inline_pos,
                    g.inline_pos + g.advance,
                ];
                marks[at].advance = spans
                    .into_iter()
                    .fold(marks[at].advance, |(a, b), v| (a.min(v), b.max(v)));
                let range = DWRITE_TEXT_RANGE {
                    startPosition: start,
                    length,
                };
                // SAFETY: Windows API 境界。生きている行の区間へ生きている筆を差す。
                unsafe { layout.SetDrawingEffect(&marks[at].brush, range) }
                    .ok()
                    .map_err(device_err("SetDrawingEffect(見分けの筆)"))?;
            }
        }
        let after = text_points(layout, length)?;
        Ok((marks, MarkShift::new(&before, &after, vertical)))
    }

    /// 欄のある行を記録する（絵の覚えに当たれば焼かない）。
    ///
    /// 覚えに行の中身と途中の字の分け方が同じ行があれば置き直すだけ。行の中身が同じで覚えに無い組と動いている字が無ければ
    /// 字の絵を使い回して残りの絵だけを焼き、それ以外は全部焼く。焼いた後は成否によらず見分けの筆を外す。
    pub(super) fn record_fade_line(
        &mut self,
        spec: &LineSpec,
        input: &LineInput,
        pull: Option<((f32, f32), f32)>,
    ) -> Result<RecordedLine, TextLayerError> {
        let fade = spec
            .key
            .fade()
            .ok_or_else(|| none_err("record_fade_line: 途中の字の欄"))?;
        prepare_dc(self.dc.as_interface::<ID2D1DeviceContext>(), self.compose);
        let hit = self
            .fade_pictures
            .rows
            .get(&spec.index)
            .is_some_and(|row| row.key.same_pictures(&spec.key));
        if !hit {
            let old = self.fade_pictures.rows.remove(&spec.index);
            let row = self.bake_fade_row(spec, input, pull, fade, old)?;
            self.fade_pictures.rows.insert(spec.index, row);
        }
        let row = &self.fade_pictures.rows[&spec.index];
        place(
            &self.dc,
            row,
            fade,
            spec.settled_range(),
            input.contract.scale,
        )
    }

    fn bake_fade_row(
        &mut self,
        spec: &LineSpec,
        input: &LineInput,
        pull: Option<((f32, f32), f32)>,
        fade: &LineFade,
        old: Option<FadeRow>,
    ) -> Result<FadeRow, TextLayerError> {
        let k = input.contract.scale;
        let resident = &spec.key.resident();
        let draw = self
            .line_draw(
                spec.index,
                resident,
                input.format,
                input.font,
                input.mode,
                input.styles,
                k,
                0.0,
                pull,
            )?
            .ok_or_else(|| none_err("record_fade_line: 字のある行の描きの部品"))?;
        let kept = old
            .filter(|old| old.key.same_content(&spec.key))
            .and_then(|old| old.glyphs.reuse(fade));
        let glyphs = match &resident.content {
            ResidentContent::GlyphRun(run) => &run.glyphs[..],
            ResidentContent::Choice(choice) => &choice.run.glyphs[..],
            ResidentContent::Image(_) | ResidentContent::Surface(_) => &[],
        };
        let baked = self.bake_split(&draw, spec, k, input.mode, resident, glyphs, fade, kept);
        let unmarked = unmark(&draw.layout, glyphs, fade);
        if unmarked.is_err() {
            self.line_store.forget(spec.index);
        }
        let row = baked?;
        unmarked?;
        Ok(row)
    }

    /// 行の範囲を区切りごとに残りの絵と字の絵へ焼く（`kept` があれば残りの絵だけを焼き、字の絵はそれを使う）。
    #[allow(clippy::too_many_arguments)]
    fn bake_split(
        &mut self,
        draw: &LineDraw,
        spec: &LineSpec,
        k: f32,
        mode: WritingMode,
        resident: &Resident,
        glyphs: &[PositionedGlyph],
        fade: &LineFade,
        kept: Option<GlyphBitmaps>,
    ) -> Result<FadeRow, TextLayerError> {
        let mut dots = Vec::new();
        for marker in &draw.markers {
            if let MarkerPaint::Dot(ellipse, fill) = marker {
                dots.push(self.dot_bitmap(ellipse, fill, k)?);
            }
        }
        let inline_x = mode == WritingMode::HorizontalTb;
        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        let paint = paint_level(dc, &self.dwrite);
        let plan = plan_pictures(
            dc,
            &self.dwrite,
            draw,
            k,
            spec.range,
            mode,
            fade,
            kept.is_none(),
            &mut |face, glyph| self.class_of(face, glyph, paint),
        )?;
        let marker_groups: Vec<Option<usize>> = glyphs
            .iter()
            .enumerate()
            .filter(|(_, g)| &*g.text == MARKER_GLYPH)
            .map(|(i, _)| fade.parts().position(|m| m.contains(&(i as u32))))
            .collect();
        let boxes = fading_boxes(draw, resident, glyphs, fade, k);
        let box_count = boxes.iter().map(|b| b.picture + 1).max().unwrap_or(0);
        let tile = TileInput {
            draw,
            boxes: &boxes,
            box_count,
            dots: &dots,
            k,
            plan: &plan,
            grouped: fade.groups().len(),
            exact: draw.needs_exact(plan.faces),
            marker_groups: &marker_groups,
            inline_x,
            marker_texts: &self.marker_text_ids(resident)?,
        };
        // SAFETY: 生きている DC の値を読むだけ。
        let max = unsafe {
            self.dc
                .as_interface::<ID2D1DeviceContext>()
                .GetMaximumBitmapSize()
        };
        let mut rest = Vec::new();
        let mut pictures = vec![Vec::new(); plan.count + box_count];
        for at in row_tiles(spec.range, max) {
            let (bitmap, baked) = self.bake_fade_tile(&tile, at)?;
            rest.push((at, bitmap));
            for (tiles, picture) in pictures.iter_mut().zip(baked) {
                tiles.push(picture);
            }
        }
        let box_pictures = pictures.split_off(plan.count);
        #[cfg(test)]
        {
            self.fade_pictures.rest_bakes += 1;
            self.fade_pictures.glyph_bakes += plan.count;
        }
        let glyphs = kept.unwrap_or_else(|| {
            let shared = pictures.split_off(fade.groups().len());
            let members = fade.groups().iter().map(|(_, members)| members.clone());
            GlyphBitmaps {
                groups: members.zip(pictures).collect(),
                moving: plan.moving,
                shared,
            }
        });
        Ok(FadeRow {
            key: spec.key.clone(),
            rest,
            glyphs,
            boxes,
            box_pictures,
            range_independent: !draw.has_image() && !plan.faces.bitmap,
        })
    }

    /// 印の文字の色として `line_draw` が差した筆の同一性と色（色を持つ選択肢の無い行は空）。
    pub(super) fn marker_text_ids(
        &self,
        resident: &Resident,
    ) -> Result<Vec<(IUnknown, [u32; 4])>, TextLayerError> {
        let ResidentContent::Choice(choice) = &resident.content else {
            return Ok(Vec::new());
        };
        choice
            .segments
            .iter()
            .filter_map(|seg| {
                self.solid_brushes
                    .get(&color_bits(color_f(seg.paint.text?)))
            })
            .map(|brush| {
                let brush = brush.as_interface::<ID2D1SolidColorBrush>();
                Ok((brush.cast::<IUnknown>()?, brush_bits(brush)?))
            })
            .collect::<windows_core::Result<_>>()
            .map_err(device_err("印の文字の色の筆の同一性"))
    }

    /// 区切り `tile` の残りの絵と、字の絵に矩形と枠の絵を続けた並びを、控えから借りて焼く（`bake_tile` と同じ変換で、帯 → 字形 → 打ち消し線 → 下線 → 印の順）。
    fn bake_fade_tile(
        &self,
        input: &TileInput,
        tile: PxRect,
    ) -> Result<(Picture, Vec<Picture>), TextLayerError> {
        let draw = input.draw;
        let size = (
            (tile.right - tile.left) as u32,
            (tile.bottom - tile.top) as u32,
        );
        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        let format = intermediate_format(self.compose);
        let take = |of, exact, what: &'static str| {
            let taken = self.pictures.take(dc, size, format, of, exact);
            taken.map_err(device_err(what))
        };
        let rest = take(PictureUse::Rest, input.exact, "CreateBitmap(残りの絵)")?;
        let count = input.plan.count;
        let pictures = (0..count + input.box_count)
            .map(|at| {
                // 動いている字は後で傾くことがあり、傾けて置くと、絵の寸が違うだけで画素が変わる。
                let (of, exact, what) = if at >= count {
                    (PictureUse::Rest, input.exact, "CreateBitmap(矩形と枠の絵)")
                } else if at < input.grouped {
                    (PictureUse::Group, input.exact, "CreateBitmap(字の絵)")
                } else {
                    (PictureUse::Moving, true, "CreateBitmap(字の絵)")
                };
                take(of, exact, what)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let picture_of = |part: usize| input.plan.picture_of[part].map(|at| &pictures[at].bitmap);
        // SAFETY: 的は直後の EndDraw の後に必ず外す。
        unsafe {
            dc.SetTarget(&rest.bitmap);
            dc.BeginDraw();
        }
        self.dc.clear(None);
        for picture in &pictures {
            // SAFETY: 描いている最中の DC の的を、生きている絵へ替える。
            unsafe { dc.SetTarget(&picture.bitmap) };
            self.dc.clear(None);
        }
        let (left, top) = (-tile.left as f32, -tile.top as f32);
        let shift = Matrix3x2::translation(left, top);
        let scale = Matrix3x2 {
            m11: input.k,
            m22: input.k,
            m31: left,
            m32: top,
            ..Matrix3x2::identity()
        };
        self.dc.set_transform(&scale);
        for (rect, fill, segment) in &draw.bands {
            let apart = input.boxes.iter().find(|b| b.segment == *segment);
            let to = apart.map_or(&rest, |b| &pictures[count + b.picture]);
            // SAFETY: 描いている最中の DC の的を、生きている絵へ替える。
            unsafe { dc.SetTarget(&to.bitmap) };
            self.dc.fill_rectangle(rect, fill);
        }
        // SAFETY: 的を残りの絵へ戻す。
        unsafe { dc.SetTarget(&rest.bitmap) };
        let color = if self.text_draw_options() & D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT == 0 {
            ColorPath::Mono
        } else if self.compose == ComposeMode::F16 {
            ColorPath::Art
        } else {
            ColorPath::Direct
        };
        let marked: Vec<(&ID2D1SolidColorBrush, GlyphTarget)> = draw
            .marks
            .iter()
            .map(|m| {
                let to = match picture_of(m.group as usize) {
                    Some(picture) => GlyphTarget::Picture(picture),
                    None => GlyphTarget::Skip,
                };
                (&m.brush, to)
            })
            .collect();
        let text_brush = draw.text_brush.as_interface::<ID2D1SolidColorBrush>();
        let faces = input.plan.faces;
        let painted = draw_layout_split_at(
            dc,
            &self.dwrite,
            &rest.bitmap,
            size,
            &draw.layout,
            draw.origin,
            text_brush,
            scale,
            color,
            &marked,
            &draw.shift,
            faces.color.then(|| self.reuse(draw, &scale, faces)),
        )
        .and_then(|struck| {
            let mut pieces = line_pieces(draw, struck, scale, input.marker_texts)?;
            round_seams(&mut pieces, input.inline_x);
            for piece in &pieces {
                let to = match piece.mark {
                    Some(m) => match picture_of(draw.marks[m].group as usize) {
                        Some(picture) => picture,
                        None => continue,
                    },
                    None => &rest.bitmap,
                };
                // SAFETY: 描いている最中の DC の的を生きている絵へ替え、生きている筆で矩形を塗る。
                unsafe {
                    dc.SetTarget(to);
                    dc.SetTransform(&piece.transform);
                    dc.FillRectangle(&piece.rect, &piece.brush);
                }
            }
            Ok(())
        });
        let mut dots = input.dots.iter();
        for (marker, group) in draw.markers.iter().zip(input.marker_groups) {
            let dot = matches!(marker, MarkerPaint::Dot(..))
                .then(|| dots.next())
                .flatten();
            let to = match group {
                Some(g) => match picture_of(*g) {
                    Some(picture) => picture,
                    None => continue,
                },
                None => &rest.bitmap,
            };
            // SAFETY: 描いている最中の DC の的を、生きている絵へ替える。
            unsafe { dc.SetTarget(to) };
            match marker {
                MarkerPaint::Dot(..) => {
                    let Some((rect, bitmap)) = dot else {
                        continue;
                    };
                    self.dc.set_transform(&shift);
                    self.dc.draw_bitmap(
                        D2D1Bitmap1::from_ref(bitmap),
                        Some(rect),
                        1.0,
                        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                        None,
                    );
                }
                MarkerPaint::Image(rect, bitmap) => {
                    self.dc.set_transform(&scale);
                    self.dc.draw_bitmap(
                        D2D1Bitmap1::from_ref(bitmap),
                        Some(rect),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
            }
        }
        // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
        let end = unsafe { dc.EndDraw(None, None) }.ok();
        // SAFETY: 的を外すだけ。
        unsafe { dc.SetTarget(None::<&ID2D1Image>) };
        let painted = painted.map_err(device_err("字形の走りの描き(焼き分け)"));
        let end = end.map_err(device_err("EndDraw(焼き分け)"));
        painted.and(end)?;
        self.pictures.finish_art();
        Ok((rest, pictures))
    }
}

/// 区切りによらない焼き分けの入力。
struct TileInput<'a> {
    draw: &'a LineDraw,
    /// 残りの絵と別に焼く矩形と枠と、その絵の枚数。
    boxes: &'a [FadeBox],
    box_count: usize,
    dots: &'a [(RectF, ID2D1Bitmap1)],
    k: f32,
    plan: &'a PicturePlan,
    /// 薄れの組の絵の枚数（焼く絵の番号がこれ以上なら、動いている字の絵）。
    grouped: usize,
    /// 残りの絵と薄れの組の絵を、寸ちょうどで借りるか。
    exact: bool,
    /// 行の中の印ごとの、その字の集まりの番号（途中の字でなければ `None`）。
    marker_groups: &'a [Option<usize>],
    inline_x: bool,
    marker_texts: &'a [(IUnknown, [u32; 4])],
}

/// 集めた打ち消し線と下線を、見分けの筆と差す前の効果つきの片へ並べる（打ち消し線 → 下線の順）。
pub(super) fn line_pieces(
    draw: &LineDraw,
    struck: Vec<StruckLine>,
    scale: Matrix3x2,
    marker_texts: &[(IUnknown, [u32; 4])],
) -> windows_core::Result<Vec<LinePiece>> {
    let marks = draw
        .marks
        .iter()
        .map(|m| m.brush.cast::<IUnknown>())
        .collect::<windows_core::Result<Vec<_>>>()?;
    let text: ID2D1Brush = draw
        .text_brush
        .as_interface::<ID2D1SolidColorBrush>()
        .clone()
        .into();
    let piece = |rect: D2D_RECT_F,
                 transform: Matrix3x2,
                 brush: ID2D1Brush,
                 effect: Option<IUnknown>,
                 pen: Option<&ID2D1Brush>| {
        let mark = effect
            .as_ref()
            .and_then(|id| marks.iter().position(|m| m == id));
        let before = match (mark, &effect) {
            (Some(m), _) => draw.marks[m].replaced,
            (None, None) => ReplacedEffect::None,
            (None, Some(id)) => match marker_texts.iter().find(|(text, _)| text == id) {
                Some((_, bits)) => ReplacedEffect::Marker(*bits),
                None => ReplacedEffect::Decoration(brush_bits(id)?),
            },
        };
        Ok::<_, windows_core::Error>(LinePiece {
            rect,
            transform,
            brush,
            mark,
            before,
            pen: pen.map(brush_bits).transpose()?,
        })
    };
    let mut pieces = Vec::with_capacity(struck.len() + draw.strokes.len());
    for line in struck {
        pieces.push(piece(
            line.rect,
            line.transform,
            line.brush,
            line.effect,
            None,
        )?);
    }
    for stroke in &draw.strokes {
        let rect = D2D_RECT_F {
            left: stroke.rect.left,
            top: stroke.rect.top,
            right: stroke.rect.right,
            bottom: stroke.rect.bottom,
        };
        let effect = stroke.effect.as_ref().map(|b| b.cast::<IUnknown>());
        let effect = effect.transpose()?;
        let brush = stroke.brush().unwrap_or(&text).clone();
        pieces.push(piece(rect, scale, brush, effect, stroke.pen.as_ref())?);
    }
    Ok(pieces)
}

/// 見分けの筆が無ければ 1 本だった継ぎ目だけを、行の中の向き（`inline_x` なら装置の x・でなければ y）の装置の画素の境へ丸める。
///
/// そういう継ぎ目は、見分けの筆が違い・差す前の効果と印の線の色が同じで・太さとずれが同じで・端が接する 2 片の間。
/// 線の外の端と、差す前の効果か印の線の色が違う継ぎ目（見分けの筆が無くても割れている）は動かさない。
pub(super) fn round_seams(pieces: &mut [LinePiece], inline_x: bool) {
    const EPS: f32 = 1e-3;
    let near = |a: f32, b: f32| (a - b).abs() < EPS;
    let spans: Vec<_> = pieces.iter().map(|p| device_spans(p, inline_x)).collect();
    let mut moves = Vec::new();
    for (i, a) in pieces.iter().enumerate() {
        for (j, b) in pieces.iter().enumerate() {
            let ((_, a_end), a_cross) = spans[i];
            let ((b_start, _), b_cross) = spans[j];
            let joined = a.mark != b.mark
                && a.before == b.before
                && a.pen == b.pen
                && near(a_cross.0, b_cross.0)
                && near(a_cross.1, b_cross.1)
                && near(a_end, b_start);
            if joined {
                let seam = ((a_end + b_start) * 0.5).round();
                moves.push((i, true, seam));
                moves.push((j, false, seam));
            }
        }
    }
    for (i, end, to) in moves {
        move_edge(&mut pieces[i], inline_x, end, to);
    }
}

/// 片の装置の上の（行の中の向きの区間, 交わる向きの区間）。
fn device_spans(p: &LinePiece, inline_x: bool) -> ((f32, f32), (f32, f32)) {
    let m = &p.transform;
    let r = &p.rect;
    let corners = [
        (r.left, r.top),
        (r.right, r.top),
        (r.left, r.bottom),
        (r.right, r.bottom),
    ]
    .map(|(x, y)| (m.m11 * x + m.m21 * y + m.m31, m.m12 * x + m.m22 * y + m.m32));
    let span = |pick: fn(&(f32, f32)) -> f32| {
        corners
            .iter()
            .map(pick)
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let (xs, ys) = (span(|c| c.0), span(|c| c.1));
    if inline_x { (xs, ys) } else { (ys, xs) }
}

/// 片の行の中の向きの装置の上の端（`end` なら大きい側）を `to` へ動かす（変換は 90 度の倍の回転と拡大と平行移動）。
fn move_edge(p: &mut LinePiece, inline_x: bool, end: bool, to: f32) {
    let ((start_at, end_at), _) = device_spans(p, inline_x);
    let delta = to - if end { end_at } else { start_at };
    let m = &p.transform;
    let (by_x, by_y) = if inline_x {
        (m.m11, m.m21)
    } else {
        (m.m12, m.m22)
    };
    let r = &mut p.rect;
    let (d, low, high) = if by_x.abs() >= by_y.abs() {
        (by_x, &mut r.left, &mut r.right)
    } else {
        (by_y, &mut r.top, &mut r.bottom)
    };
    let edge = if end == (d > 0.0) { high } else { low };
    *edge += delta / d;
}

/// 見分けの筆を差した字の区間の効果を外す（装飾と印の色は次の描きの部品が差し直す）。
fn unmark(
    layout: &IDWriteTextLayout,
    glyphs: &[PositionedGlyph],
    fade: &LineFade,
) -> Result<(), TextLayerError> {
    for &glyph in fade.parts().flatten() {
        if glyph as usize >= glyphs.len() {
            continue;
        }
        let (start, length) = glyph_text_range(glyphs, glyph as usize);
        let range = DWRITE_TEXT_RANGE {
            startPosition: start,
            length,
        };
        // SAFETY: Windows API 境界。生きている行の区間の効果を外す。
        unsafe { layout.SetDrawingEffect(None::<&IUnknown>, range) }
            .ok()
            .map_err(device_err("SetDrawingEffect(見分けの筆を外す)"))?;
    }
    Ok(())
}

/// 筆の色（合成の色空間へ直した後）の 4 成分のビット。
fn brush_bits(brush: &impl Interface) -> windows_core::Result<[u32; 4]> {
    let brush = brush.cast::<ID2D1SolidColorBrush>()?;
    // SAFETY: 生きている筆の色を読むだけ。
    let c = unsafe { brush.GetColor() };
    Ok([c.r, c.g, c.b, c.a].map(f32::to_bits))
}

fn color_bits(c: ColorF) -> [u32; 4] {
    [c.r, c.g, c.b, c.a].map(f32::to_bits)
}
