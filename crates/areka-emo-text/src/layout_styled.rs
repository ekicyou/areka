//! # layout_styled — 装飾入りの配置（純粋層・`layout.rs` の子）
//!
//! 公開の入口 [`LayoutEngine::layout_styled`] と、その入口が使う 3 つの決め方を持つ:
//! [`glyph_style_advance`]（1 文字ぶんの装飾番号・送り幅・em の大きさ）、
//! [`LineHeights`]（行の丈の追跡）、[`line_pitch_of`]（行送り）。
//!
//! 純粋層: `windows` 系 crate へ依存しない。

use dola::cue::ActorKey;

use crate::cursor_tag::CursorWarnGuard;
use crate::look::{GlyphStyles, StyleId};
use crate::region::TextRegion;
use crate::state::TextItem;
use crate::writing::WritingMode;

use super::{GlyphInk, GlyphMetrics, LayoutEngine, PositionedLine, WrapPlan};

impl LayoutEngine {
    /// 装飾（グリフ序数 → 見た目）つきの配置。装飾を持つ台本の唯一の入口で、
    /// 番号列が既定だけなら出力は [`LayoutEngine::layout`] と一致する（`layout_styled_tests.rs` が見張る）。
    #[allow(clippy::too_many_arguments)]
    pub fn layout_styled(
        items: &[TextItem],
        visible_count: usize,
        region: &TextRegion,
        mode: WritingMode,
        font_height: f32,
        metrics: &dyn GlyphMetrics,
        wrap: WrapPlan<'_>,
        styles: GlyphStyles<'_>,
        actor: &ActorKey,
        warn: &mut CursorWarnGuard,
    ) -> Vec<PositionedLine> {
        Self::layout_inner(
            items,
            visible_count,
            region,
            mode,
            font_height,
            metrics,
            wrap,
            Some((actor, warn)),
            Some(styles),
        )
    }
}

/// 1 文字ぶんの `(装飾番号, 送り幅, em の大きさ)`。配置ループと塊の送り幅合計
/// （`layout::line_ops::segment_advance_sum`）がこの関数だけを通る。
///
/// 番号列が無い経路と既定の番号の文字は `advance(text, font_height)` で測り、高さも
/// `font_height` を返す。既定の見た目の高さが `font_height` と食い違う登録前の一瞬でも、
/// 装飾なしの出力を動かさないため。
pub(super) fn glyph_style_advance(
    text: &str,
    ordinal: usize,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    styles: Option<&GlyphStyles<'_>>,
) -> (StyleId, f32, f32) {
    let id = styles.map_or(StyleId::DEFAULT, |s| s.id_of(ordinal));
    style_advance(text, id, font_height, metrics, styles)
}

/// [`glyph_style_advance`] の本体。通し番号を持たない字（書き足しの境目の残り）は、装飾番号で直に測る。
pub(super) fn style_advance(
    text: &str,
    id: StyleId,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    styles: Option<&GlyphStyles<'_>>,
) -> (StyleId, f32, f32) {
    // 目印の字は全角の空白として測る（描くときと同じ）。
    let text = crate::inline_marker::stand_in(text);
    match styles {
        Some(s) if id != StyleId::DEFAULT => {
            let look = s.table.resolve(id, s.default);
            (id, metrics.advance_styled(text, look), look.height)
        }
        _ => (
            StyleId::DEFAULT,
            metrics.advance(text, font_height),
            font_height,
        ),
    }
}

/// 1 文字ぶんのインク。見た目の引き方は [`glyph_style_advance`] と同じ。
fn glyph_style_ink(
    text: &str,
    ordinal: usize,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    styles: Option<&GlyphStyles<'_>>,
) -> GlyphInk {
    let text = crate::inline_marker::stand_in(text);
    match styles {
        Some(s) if s.id_of(ordinal) != StyleId::DEFAULT => {
            metrics.horizontal_ink_styled(text, s.look_of(ordinal))
        }
        _ => metrics.horizontal_ink(text, font_height),
    }
}

/// 横書きの行ごとに [`PositionedLine::ink_overhang`] と [`PositionedLine::ink_top_inset`] を埋める。
///
/// 字ごとの模型: 行の基線＝字の基線の最大、下がり＝字の「インクの下端−基線」の最大、
/// 上がり＝字の「基線−インクの上端」の最大。表示しない空白（空文字の字）は測らない。
pub(super) fn fill_line_ink(
    lines: &mut [PositionedLine],
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    styles: Option<&GlyphStyles<'_>>,
) {
    let mut ordinal = 0;
    for line in lines {
        let (mut baseline, mut descent, mut rise) = (f32::MIN, f32::MIN, f32::MIN);
        for glyph in &line.glyphs {
            let at = ordinal;
            ordinal += 1;
            if glyph.text.is_empty() {
                continue;
            }
            let ink = glyph_style_ink(&glyph.text, at, font_height, metrics, styles);
            baseline = baseline.max(ink.baseline);
            descent = descent.max(ink.ink_bottom - ink.baseline);
            rise = rise.max(ink.baseline - ink.ink_top);
        }
        let height = line.rect.bottom - line.rect.top;
        line.ink_overhang = (baseline + descent - height).max(0.0);
        line.ink_top_inset = (baseline - rise).max(0.0);
    }
}

/// 行の丈——閉じる行に置かれた文字の em の最大値を追う。
///
/// [`LineHeights::close`] は次の優先順で返す:
///
/// 1. 閉じる行に文字が置かれていれば、その行の最大 em。
/// 2. 文字の無い行（改行だけの行）は、後ろに置かれる文字の大きさ。
/// 3. 後ろにも文字が無いときだけ `font_height`（配置の結果に出ない）。
pub(super) struct LineHeights {
    /// 後ろに字が無いときの丈（`font_height`）。
    fallback: f32,
    /// まだ閉じていない行に置かれた文字の最大 em（文字が無ければ `None`）。
    line_max: Option<f32>,
}

impl LineHeights {
    /// 追跡を始める。
    pub(super) fn new(font_height: f32) -> LineHeights {
        LineHeights {
            fallback: font_height,
            line_max: None,
        }
    }

    /// 文字を 1 つ置いた（行内最大 em の更新）。
    pub(super) fn place(&mut self, height: f32) {
        self.line_max = Some(self.line_max.map_or(height, |m| m.max(height)));
    }

    /// 開いている行を閉じて丈を返す。`next` は後ろに置かれる文字の大きさ（無ければ `None`）。
    pub(super) fn close(&mut self, next: Option<f32>) -> f32 {
        self.line_max.take().or(next).unwrap_or(self.fallback)
    }

    /// いま閉じたとしたら返る丈を、閉じずに覗く（`\_l` の実効位置の先読み用）。
    /// `close` と別の規則を持つと、`\_l` を挟んだ行だけ行送りが食い違う（`layout_styled_tests.rs` の
    /// `the_cursor_preview_of_a_pending_newline_uses_the_closing_lines_pitch` が見張る）。
    pub(super) fn peek(&self, next: Option<f32>) -> f32 {
        self.line_max.or(next).unwrap_or(self.fallback)
    }
}

/// 行送り——配置層で `TextLayerConfig::line_pitch` へ届く唯一の点。
///
/// 装飾は渡す高さだけを変え、式には触れない。
pub(super) fn line_pitch_of(metrics: &dyn GlyphMetrics, height: f32) -> f32 {
    metrics.line_pitch(height)
}
