//! 薄れている途中の字の絵の覚え・焼き分け・見分けの筆の差し外し。

use wintf::ecs::color::brush_color;

use super::render::segment_text_range;
use super::{ViewboxExecutor, color_f, device_err};
use crate::TextLayerError;
use crate::bindings::{DWRITE_TEXT_RANGE, ID2D1SolidColorBrush, IDWriteTextLayout};
use crate::canvas::{Resident, ResidentContent};
use crate::draw::ResolvedFont;
use crate::look::{StyleId, StyleTable};
use crate::viewbox::{LineFade, LineGlyphFade, glyph_text_range};

/// 差す前にその区間に差さっていた効果の見分け（線の継ぎ目の決まりが比べる）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplacedEffect {
    /// 効果なし（既定の文字の色）。
    None,
    /// ホバーの文字の筆。
    Hover,
    /// 装飾の色の筆（色の 4 成分のビット）。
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
    /// このフレームの行ごとの薄れている途中の字を渡す（空なら今と同じ道）。
    #[cfg_attr(not(test), expect(dead_code, reason = "提示がまだ渡さない"))]
    pub(crate) fn set_line_fades(&mut self, fades: Vec<LineGlyphFade>) {
        self.line_fades = fades;
    }

    /// 行 `index` の薄れている途中の字へ見分けの筆を差す（無ければ空を返し、何も差さない）。
    ///
    /// 筆の色は `line_draw` がその字に差したのと同じ決め方（ホバー中の選択肢の字 → 装飾の色 → 既定の文字の色）で引く。
    pub(super) fn mark_fading(
        &mut self,
        index: usize,
        layout: &IDWriteTextLayout,
        resident: &Resident,
        font: &ResolvedFont,
        styles: &StyleTable,
    ) -> Result<Vec<FadeMark>, TextLayerError> {
        let Some(fade) = self
            .line_fades
            .iter()
            .find(|f| f.line == index)
            .and_then(|f| LineFade::new(&f.glyphs))
        else {
            return Ok(Vec::new());
        };
        let (run, choice) = match &resident.content {
            ResidentContent::GlyphRun(run) => (run, None),
            ResidentContent::Choice(choice) => (&choice.run, Some(choice)),
            ResidentContent::Image(_) | ResidentContent::Surface(_) => return Ok(Vec::new()),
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
                        ReplacedEffect::Decoration({
                            let c = color_f(rgb);
                            [c.r, c.g, c.b, c.a].map(f32::to_bits)
                        }),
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
        Ok(marks)
    }
}
