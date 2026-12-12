//! 薄れている途中の字の絵の覚え・焼き分け・見分けの筆の差し外し。

use std::collections::BTreeMap;

use windows_core::{IUnknown, Interface};
use windows_numerics::Matrix3x2;
use wintf::com::shared::{D2D1Bitmap1, D2D1CommandList, D2D1DeviceContext};
use wintf::ecs::color::{ComposeMode, brush_color, prepare_dc};
use wintf::ecs::types::ColorF;
use wintf::numerics::RectF;

use super::glyphs::{ColorPath, GlyphTarget, MarkShift, StruckLine, draw_layout_split_at};
use super::nodes::RecordedLine;
use super::record::{LineInput, row_tiles, target_props};
use super::render::{LineDraw, MarkerPaint, segment_text_range, text_points};
use super::underline::draws_bitmap_glyphs;
use super::{ViewboxExecutor, color_f, device_err, none_err};
use crate::TextLayerError;
use crate::bindings::{
    D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_SIZE_U, DWRITE_TEXT_RANGE, ID2D1Bitmap1,
    ID2D1Brush, ID2D1DeviceContext, ID2D1Image, ID2D1SolidColorBrush, IDWriteTextLayout,
};
use crate::canvas::{Resident, ResidentContent};
use crate::draw::ResolvedFont;
use crate::inline_marker::MARKER_GLYPH;
use crate::layout::PositionedGlyph;
use crate::look::{StyleId, StyleTable};
use crate::viewbox::{LineFade, LineGlyphFade, LineKey, LineSpec, PxRect, glyph_text_range};
use crate::writing::WritingMode;

/// 薄れている途中の字のある行の焼いた絵の覚え（行の番号ごと）。焼いた絵は書き換えない。
#[derive(Default)]
pub(super) struct FadePictures {
    rows: BTreeMap<usize, FadeRow>,
    /// テスト観測用: 残りの絵を焼いた回数（行ごとに 1）。
    #[cfg(test)]
    pub(super) rest_bakes: usize,
    /// テスト観測用: 字の絵を焼いた枚数（組ごとに 1）。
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

/// 1 行の焼いた絵（区切りごとの残りの絵と、組の字の番号の並びごとの、区切りと同じ並びの字の絵）。
struct FadeRow {
    key: LineKey,
    rest: Vec<(PxRect, ID2D1Bitmap1)>,
    groups: Vec<(Vec<u32>, Vec<ID2D1Bitmap1>)>,
    range_independent: bool,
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
}

/// 差す前にその区間に差さっていた効果の見分け（線の継ぎ目の決まりが比べる）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplacedEffect {
    /// 効果なし（既定の文字の色）。
    None,
    /// ホバーの文字の筆。
    Hover,
    /// 装飾の色の筆（合成の色空間へ直した色の 4 成分のビット）。
    Decoration([u32; 4]),
}

/// 見分けの筆 1 本（組の番号・差した筆・差す前の効果）。
pub(super) struct FadeMark {
    /// `LineFade` の組の並びの中の番号。
    pub group: u32,
    pub brush: ID2D1SolidColorBrush,
    pub replaced: ReplacedEffect,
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

    /// このフレームの行ごとの薄れている途中の字を渡す（空なら今と同じ道）。
    pub(crate) fn set_line_fades(&mut self, fades: Vec<LineGlyphFade>) {
        self.line_fades = fades;
    }

    /// 集めた行の鍵に薄れている途中の字の欄を入れる。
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

    /// 行 `index` の薄れている途中の字へ見分けの筆を差し、差して動いた字を戻すずれと返す（無ければ空を返し、何も差さない）。
    ///
    /// 筆の色は `line_draw` がその字に差したのと同じ決め方（ホバー中の選択肢の字 → 装飾の色 → 既定の文字の色）で引く。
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
        let hover: Option<((u8, u8, u8), Vec<DWRITE_TEXT_RANGE>)> = choice.and_then(|choice| {
            let paint = choice.highlight?;
            let ranges = choice
                .segments
                .iter()
                .filter(|seg| Some(seg.ordinal) == choice.hovered)
                .filter_map(|seg| segment_text_range(&run.glyphs, seg.inline_range))
                .collect();
            Some((paint.text, ranges))
        });
        let default = &font.looks.default;
        let length = run
            .glyphs
            .iter()
            .map(|g| g.text.encode_utf16().count() as u32)
            .sum();
        let before = text_points(layout, length)?;
        let mut marks: Vec<FadeMark> = Vec::new();
        for (group, (_, members)) in fade.groups().iter().enumerate() {
            let group = group as u32;
            for &glyph in members {
                let Some(g) = run.glyphs.get(glyph as usize) else {
                    continue;
                };
                let (start, length) = glyph_text_range(&run.glyphs, glyph as usize);
                let hovered = hover.as_ref().and_then(|(text, ranges)| {
                    ranges
                        .iter()
                        .any(|r| start >= r.startPosition && start < r.startPosition + r.length)
                        .then_some(*text)
                });
                let look = styles.resolve(g.style, default);
                let decorated = (g.style != StyleId::DEFAULT && look.color != default.color)
                    .then_some(look.color);
                let (rgb, replaced) = match (hovered, decorated) {
                    (Some(text), _) => (text, ReplacedEffect::Hover),
                    (None, Some(rgb)) => (
                        rgb,
                        ReplacedEffect::Decoration(color_bits(brush_color(
                            color_f(rgb),
                            self.compose,
                        ))),
                    ),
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
                        });
                        marks.len() - 1
                    }
                };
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
        Ok((
            marks,
            MarkShift::new(&before, &after, mode != WritingMode::HorizontalTb),
        ))
    }

    /// 欄のある行を記録する（絵の覚えに当たれば焼かない）。
    ///
    /// 覚えに行の中身と組の分け方が同じ行があれば置き直すだけ。行の中身が同じで覚えに無い組が無ければ
    /// 字の絵を使い回して残りの絵だけを焼き、それ以外は全部焼く。焼いた後は成否によらず見分けの筆を外す。
    /// 命令の列は、残りの絵を不透明度 1・字の絵を組の並びの順にそれぞれの不透明度で 1:1 に置く。
    pub(super) fn record_fade_line(
        &mut self,
        spec: &LineSpec,
        input: &LineInput,
        pull: Option<((f32, f32), f32)>,
    ) -> Result<RecordedLine, TextLayerError> {
        let fade = spec
            .key
            .fade()
            .ok_or_else(|| none_err("record_fade_line: 薄れている途中の字の欄"))?;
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
        place(&self.dc, &self.fade_pictures.rows[&spec.index], fade)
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
        let resident = &input.canvas.residents[spec.index];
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
        let groups = fade.groups();
        let kept: Vec<Option<Vec<ID2D1Bitmap1>>> = match old {
            Some(old)
                if old.key.same_content(&spec.key)
                    && groups
                        .iter()
                        .all(|(_, m)| old.groups.iter().any(|(g, _)| g == m)) =>
            {
                groups
                    .iter()
                    .map(|(_, m)| {
                        old.groups
                            .iter()
                            .find(|(g, _)| g == m)
                            .map(|(_, p)| p.clone())
                    })
                    .collect()
            }
            _ => vec![None; groups.len()],
        };
        let glyphs = match &resident.content {
            ResidentContent::GlyphRun(run) => &run.glyphs[..],
            ResidentContent::Choice(choice) => &choice.run.glyphs[..],
            ResidentContent::Image(_) | ResidentContent::Surface(_) => &[],
        };
        let baked = self.bake_split(
            &draw, spec.range, k, input.mode, resident, glyphs, fade, &kept,
        );
        let unmarked = unmark(&draw.layout, glyphs, fade);
        if unmarked.is_err() {
            self.line_store.forget(spec.index);
        }
        let (rest, fresh, range_independent) = baked?;
        unmarked?;
        #[cfg(test)]
        {
            self.fade_pictures.rest_bakes += 1;
            self.fade_pictures.glyph_bakes += kept.iter().filter(|k| k.is_none()).count();
        }
        let groups = groups
            .iter()
            .zip(kept)
            .zip(fresh)
            .map(|(((_, members), kept), fresh)| (members.clone(), kept.unwrap_or(fresh)))
            .collect();
        Ok(FadeRow {
            key: spec.key.clone(),
            rest,
            groups,
            range_independent,
        })
    }

    /// 行の範囲を区切りごとに残りの絵と（使い回さない組の）字の絵へ焼き、区切りの並びと組ごとの字の絵の並び・描く範囲に依らない宣言を返す。
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn bake_split(
        &mut self,
        draw: &LineDraw,
        range: PxRect,
        k: f32,
        mode: WritingMode,
        resident: &Resident,
        glyphs: &[PositionedGlyph],
        fade: &LineFade,
        kept: &[Option<Vec<ID2D1Bitmap1>>],
    ) -> Result<(Vec<(PxRect, ID2D1Bitmap1)>, Vec<Vec<ID2D1Bitmap1>>, bool), TextLayerError> {
        let mut dots = Vec::new();
        for marker in &draw.markers {
            if let MarkerPaint::Dot(ellipse, fill) = marker {
                dots.push(self.dot_bitmap(ellipse, fill, k)?);
            }
        }
        let has_image = draw
            .markers
            .iter()
            .any(|m| matches!(m, MarkerPaint::Image(..)));
        let bitmap_faces = draws_bitmap_glyphs(&draw.layout, k, (draw.origin.x, draw.origin.y))?;
        let marker_groups: Vec<Option<usize>> = glyphs
            .iter()
            .enumerate()
            .filter(|(_, g)| &*g.text == MARKER_GLYPH)
            .map(|(i, _)| {
                fade.groups()
                    .iter()
                    .position(|(_, m)| m.contains(&(i as u32)))
            })
            .collect();
        let fresh: Vec<bool> = kept.iter().map(Option::is_none).collect();
        let tile = TileInput {
            draw,
            dots: &dots,
            k,
            fresh: &fresh,
            marker_groups: &marker_groups,
            inline_x: mode == WritingMode::HorizontalTb,
            hover_text: self.hover_text_id(resident),
        };
        // SAFETY: 生きている DC の値を読むだけ。
        let max = unsafe {
            self.dc
                .as_interface::<ID2D1DeviceContext>()
                .GetMaximumBitmapSize()
        };
        let mut rest = Vec::new();
        let mut pictures = vec![Vec::new(); kept.len()];
        for at in row_tiles(range, max) {
            let (bitmap, baked) = self.bake_fade_tile(&tile, at)?;
            rest.push((at, bitmap));
            for (group, picture) in pictures.iter_mut().zip(baked) {
                group.extend(picture);
            }
        }
        Ok((rest, pictures, !has_image && !bitmap_faces))
    }

    /// ホバー中の選択肢の字に `line_draw` が差した筆の同一性（ホバーの無い行は `None`）。
    fn hover_text_id(&self, resident: &Resident) -> Option<IUnknown> {
        let ResidentContent::Choice(choice) = &resident.content else {
            return None;
        };
        let paint = choice.highlight.filter(|_| choice.hovered.is_some())?;
        self.solid_brushes
            .get(&color_bits(color_f(paint.text)))?
            .as_interface::<ID2D1SolidColorBrush>()
            .cast::<IUnknown>()
            .ok()
    }

    /// 区切り `tile` の残りの絵と字の絵を焼く（`bake_tile` と同じ変換で、帯 → 字形 → 打ち消し線 → 下線 → 印の順）。
    fn bake_fade_tile(
        &self,
        input: &TileInput,
        tile: PxRect,
    ) -> Result<(ID2D1Bitmap1, Vec<Option<ID2D1Bitmap1>>), TextLayerError> {
        let draw = input.draw;
        let size = D2D1_SIZE_U {
            width: (tile.right - tile.left) as u32,
            height: (tile.bottom - tile.top) as u32,
        };
        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        let props = target_props(self.compose);
        let create = |what: &'static str| {
            // SAFETY: 中身を渡さない（null）で作る。性質は呼び出しの間だけ生きる。
            unsafe { dc.CreateBitmap(size, None, 0, &props) }.map_err(device_err(what))
        };
        let rest = create("CreateBitmap(残りの絵)")?;
        let pictures = input
            .fresh
            .iter()
            .map(|&fresh| fresh.then(|| create("CreateBitmap(字の絵)")).transpose())
            .collect::<Result<Vec<_>, _>>()?;
        // SAFETY: 的は直後の EndDraw の後に必ず外す。
        unsafe {
            dc.SetTarget(&rest);
            dc.BeginDraw();
        }
        self.dc.clear(None);
        for picture in pictures.iter().flatten() {
            // SAFETY: 描いている最中の DC の的を、同じ寸の生きている絵へ替える。
            unsafe { dc.SetTarget(picture) };
            self.dc.clear(None);
        }
        // SAFETY: 的を残りの絵へ戻す。
        unsafe { dc.SetTarget(&rest) };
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
        if let Some(hover) = &draw.hover {
            for rect in &hover.rects {
                self.dc.fill_rectangle(rect, &hover.fill);
            }
        }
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
                let to = match &pictures[m.group as usize] {
                    Some(picture) => GlyphTarget::Picture(picture),
                    None => GlyphTarget::Skip,
                };
                (&m.brush, to)
            })
            .collect();
        let text_brush = draw.text_brush.as_interface::<ID2D1SolidColorBrush>();
        let painted = draw_layout_split_at(
            dc,
            &self.dwrite,
            &rest,
            &draw.layout,
            draw.origin,
            text_brush,
            scale,
            color,
            &marked,
            &draw.shift,
        )
        .and_then(|struck| {
            let mut pieces = line_pieces(draw, struck, scale, input.hover_text.as_ref())?;
            round_seams(&mut pieces, input.inline_x);
            for piece in &pieces {
                let to = match piece.mark {
                    Some(m) => match &pictures[draw.marks[m].group as usize] {
                        Some(picture) => picture,
                        None => continue,
                    },
                    None => &rest,
                };
                // SAFETY: 描いている最中の DC の的を同じ寸の生きている絵へ替え、生きている筆で矩形を塗る。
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
                Some(g) => match &pictures[*g] {
                    Some(picture) => picture,
                    None => continue,
                },
                None => &rest,
            };
            // SAFETY: 描いている最中の DC の的を、同じ寸の生きている絵へ替える。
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
        Ok((rest, pictures))
    }
}

/// 区切りによらない焼き分けの入力。
struct TileInput<'a> {
    draw: &'a LineDraw,
    dots: &'a [(RectF, ID2D1Bitmap1)],
    k: f32,
    /// 組ごとに、字の絵を焼くか（使い回す組は偽）。
    fresh: &'a [bool],
    /// 行の中の印ごとの、その字の組（薄れている途中でなければ `None`）。
    marker_groups: &'a [Option<usize>],
    inline_x: bool,
    hover_text: Option<IUnknown>,
}

/// 集めた打ち消し線と下線を、見分けの筆と差す前の効果つきの片へ並べる（打ち消し線 → 下線の順）。
pub(super) fn line_pieces(
    draw: &LineDraw,
    struck: Vec<StruckLine>,
    scale: Matrix3x2,
    hover_text: Option<&IUnknown>,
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
    let piece =
        |rect: D2D_RECT_F, transform: Matrix3x2, brush: ID2D1Brush, effect: Option<IUnknown>| {
            let mark = effect
                .as_ref()
                .and_then(|id| marks.iter().position(|m| m == id));
            let before = match (mark, &effect) {
                (Some(m), _) => draw.marks[m].replaced,
                (None, None) => ReplacedEffect::None,
                (None, Some(id)) if Some(id) == hover_text => ReplacedEffect::Hover,
                (None, Some(_)) => ReplacedEffect::Decoration(
                    brush
                        .cast::<ID2D1SolidColorBrush>()
                        // SAFETY: 生きている筆の色を読むだけ。
                        .map(|b| unsafe { b.GetColor() })
                        .map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits))
                        .unwrap_or_default(),
                ),
            };
            LinePiece {
                rect,
                transform,
                brush,
                mark,
                before,
            }
        };
    let mut pieces = Vec::with_capacity(struck.len() + draw.strokes.len());
    for line in struck {
        pieces.push(piece(line.rect, line.transform, line.brush, line.effect));
    }
    for (rect, brush) in &draw.strokes {
        let rect = D2D_RECT_F {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        };
        let effect = brush.as_ref().map(|b| b.cast::<IUnknown>()).transpose()?;
        let brush = brush.clone().unwrap_or_else(|| text.clone());
        pieces.push(piece(rect, scale, brush, effect));
    }
    Ok(pieces)
}

/// 見分けの筆が無ければ 1 本だった継ぎ目だけを、行の中の向き（`inline_x` なら装置の x・でなければ y）の装置の画素の境へ丸める。
///
/// そういう継ぎ目は、見分けの筆が違い・差す前の効果が同じで・太さとずれが同じで・端が接する 2 片の間。
/// 線の外の端と、差す前の効果が違う継ぎ目（見分けの筆が無くても割れている）は動かさない。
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

/// 焼いた絵を、残りの絵を不透明度 1・字の絵を組の並びの順にそれぞれの不透明度で 1:1 に置く命令の列（不透明度 0 の組は置かない）。
fn place(
    dc: &D2D1DeviceContext,
    row: &FadeRow,
    fade: &LineFade,
) -> Result<RecordedLine, TextLayerError> {
    let raw = dc.as_interface::<ID2D1DeviceContext>();
    // SAFETY: 生きている DC から命令の列を作るだけ。
    let list = unsafe { raw.CreateCommandList() }
        .map_err(device_err("CreateCommandList(薄れている行の記録)"))?;
    // SAFETY: 的は直後の EndDraw の後に必ず外す。
    unsafe {
        raw.SetTarget(&list);
        raw.BeginDraw();
    }
    dc.set_transform(&Matrix3x2::identity());
    let put = |tile: &PxRect, bitmap: &ID2D1Bitmap1, opacity: f32| {
        dc.draw_bitmap(
            D2D1Bitmap1::from_ref(bitmap),
            Some(&RectF {
                left: tile.left as f32,
                top: tile.top as f32,
                right: tile.right as f32,
                bottom: tile.bottom as f32,
            }),
            opacity,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            None,
        );
    };
    for (tile, bitmap) in &row.rest {
        put(tile, bitmap, 1.0);
    }
    for ((bits, _), (_, pictures)) in fade.groups().iter().zip(&row.groups) {
        let opacity = f32::from_bits(*bits);
        if opacity <= 0.0 {
            continue;
        }
        for ((tile, _), picture) in row.rest.iter().zip(pictures) {
            put(tile, picture, opacity);
        }
    }
    // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
    let end = unsafe { raw.EndDraw(None, None) }.ok();
    // SAFETY: 的を外すだけ。
    unsafe { raw.SetTarget(None::<&ID2D1Image>) };
    end.map_err(device_err("EndDraw(薄れている行の記録)"))?;
    let list = D2D1CommandList::new(list);
    list.close()
        .map_err(device_err("Close(薄れている行の記録)"))?;
    Ok(RecordedLine {
        list,
        range_independent: row.range_independent,
    })
}

/// 見分けの筆を差した字の区間の効果を外す（色とホバーの効果は次の描きの部品が差し直す）。
fn unmark(
    layout: &IDWriteTextLayout,
    glyphs: &[PositionedGlyph],
    fade: &LineFade,
) -> Result<(), TextLayerError> {
    for &glyph in fade.groups().iter().flat_map(|(_, members)| members) {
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

fn color_bits(c: ColorF) -> [u32; 4] {
    [c.r, c.g, c.b, c.a].map(f32::to_bits)
}
