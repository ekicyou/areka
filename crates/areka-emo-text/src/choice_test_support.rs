//! 選択肢のテストの共有の部品（`choice_*_tests.rs` が引く・写しを 1 つに）。

use super::{LineChoiceSegment, ResolvedChoiceStyle, choice_paints};
use crate::anchor_look::{AnchorStyle, VisitedAnchors};
use crate::color::ChoicePaint;
use crate::layout::test_support::model_rect;
use crate::layout::{LineRect, PositionedGlyph, PositionedLine};
use crate::look::{GlyphStyles, StyleId, StyleTable, TextLook};
use crate::region::TextRegion;
use crate::state::{ChoiceSpan, SpanKind, TextItem};
use crate::writing::WritingMode;
use areka_parsers::balloon::{BalloonAnchor, BalloonCursor, CursorColor};

/// 帯の寄せ＝0（行ボックス丈 ＝ 帯の丈のフォント＝既定 ＭＳ ゴシックと同じ関係）。
/// 帯は行矩形の block 近端に揃い、寄せを入れる前と完全一致する（非退行）。
pub(crate) const NO_OFFSET: f32 = 0.0;

/// validrect 原点 (left, top) を持つ横書きの `TextRegion`（画像原寸 400×224）。
pub(crate) fn region(left: i32, top: i32, right: i32, bottom: i32) -> TextRegion {
    region_in(WritingMode::HorizontalTb, left, top, right, bottom)
}

/// 書字方向 `mode` で解いた `TextRegion`（画像原寸 400×224）。
pub(crate) fn region_in(
    mode: WritingMode,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> TextRegion {
    let model = model_rect(
        (None, None),
        (Some(top), Some(bottom), Some(left), Some(right)),
    );
    TextRegion::resolve(&model, (400, 224), mode)
}

/// 行矩形（絶対 image px）と、(行内軸の位置, 送りの幅) の字の列を持つ行。
pub(crate) fn line(rect: (f32, f32, f32, f32), glyphs: &[(f32, f32)]) -> PositionedLine {
    PositionedLine {
        rect: LineRect {
            left: rect.0,
            top: rect.1,
            right: rect.2,
            bottom: rect.3,
        },
        glyphs: glyphs
            .iter()
            .map(|&(inline_pos, advance)| PositionedGlyph {
                text: "あ".into(),
                inline_pos,
                advance,
                style: StyleId::DEFAULT,
            })
            .collect(),
        ink_overhang: 0.0,
        ink_top_inset: 0.0,
    }
}

/// `(line_index, ordinal, inline_range)` の [`LineChoiceSegment`]。
pub(crate) fn seg(line_index: usize, ordinal: usize, range: (f32, f32)) -> LineChoiceSegment {
    LineChoiceSegment {
        line_index,
        ordinal,
        inline_range: range,
    }
}

/// glyph_range だけを指定した選択肢の [`ChoiceSpan`]（id/label/references は最小値）。
pub(crate) fn span(ordinal: usize, glyph_range: core::ops::Range<usize>) -> ChoiceSpan {
    ChoiceSpan {
        kind: SpanKind::Choice,
        ordinal,
        id: String::new(),
        label: String::new(),
        references: vec![],
        glyph_range,
        marker: Default::default(),
    }
}

/// 塗りと文字の色だけの、印を描く結果。
pub(crate) fn filled(fill: (u8, u8, u8), text: (u8, u8, u8)) -> ChoicePaint {
    ChoicePaint {
        fill: Some(fill),
        text: Some(text),
        ..Default::default()
    }
}

/// 塗り (105,25,25)・同じ色の線・白文字の `square` を書いた定義の値。
pub(crate) fn square_fill() -> ResolvedChoiceStyle {
    let fill = CursorColor::new(Some(105), Some(25), Some(25));
    let text = CursorColor::new(Some(255), Some(255), Some(255));
    let selected = BalloonCursor::new(Some("square".to_string()), fill, fill, text, None);
    ResolvedChoiceStyle::resolve(&selected, &BalloonCursor::default(), (0, 0, 0))
}

/// 選択肢 `count` 個のうち `hover` に乗せたときの、印を描く結果の列。
pub(crate) fn hover_paints(
    count: usize,
    hover: Option<usize>,
    style: ResolvedChoiceStyle,
) -> Vec<ChoicePaint> {
    let spans: Vec<_> = (0..count).map(|ordinal| span(ordinal, 0..0)).collect();
    plain_paints(&spans, hover, &style)
}

/// アンカーの指定も覚えた飛び先も字の飾りも無いときの、印を描く結果の列。
pub(crate) fn plain_paints(
    spans: &[ChoiceSpan],
    hover: Option<usize>,
    style: &ResolvedChoiceStyle,
) -> Vec<ChoicePaint> {
    let look = TextLook::ukadoc_default();
    choice_paints(
        spans,
        hover,
        style,
        &AnchorStyle::resolve(&BalloonAnchor::default(), style.selected, look.color),
        &VisitedAnchors::default(),
        &GlyphStyles {
            table: &StyleTable::default(),
            ids: &[],
            default: &look,
        },
    )
}

/// 「は い ⏎ い い え」の字の列と、「はい」「いいえ」の選択肢 2 つ。
pub(crate) fn yes_no() -> (Vec<TextItem>, [ChoiceSpan; 2]) {
    let items = vec![
        TextItem::glyph("は"),
        TextItem::glyph("い"),
        TextItem::LineBreak { ratio: 1.0 },
        TextItem::glyph("い"),
        TextItem::glyph("い"),
        TextItem::glyph("え"),
    ];
    (items, [span(0, 0..2), span(1, 2..5)])
}
