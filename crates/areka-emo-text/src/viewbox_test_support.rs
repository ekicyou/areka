use crate::canvas::{
    ChoiceLineContent, ChoiceRowSegment, ContentCanvas, GlyphRunContent, RegionTransform, Resident,
    ResidentContent, TextEffects,
};
use crate::color::ChoicePaint;
use crate::layout::test_support::layout_all;
use crate::layout::{PositionedGlyph, PositionedLine};
use crate::look::StyleId;
use crate::region::TextRegion;
use crate::state::TextItem;
use crate::writing::WritingMode;
use areka_sakura::cluster::{cluster_count, clusters};

/// items→(行, canvas) の通し（visible は全量）。canvas・描き直しの計画・描画のテストが共用する。
pub(crate) fn layout_canvas(
    items: &[TextItem],
    region: &TextRegion,
    mode: WritingMode,
    font_height: f32,
) -> (Vec<PositionedLine>, ContentCanvas) {
    let lines = layout_all(items, region, mode, font_height);
    let canvas = ContentCanvas::from_layout(&lines, region, mode);
    (lines, canvas)
}

/// 行内のグリフ住人の中身（inline_pos 連番・全角 advance 10・丈 10）。
/// `ids` は字ごとの装飾番号の列で、空なら全部 [`StyleId::DEFAULT`]。空でなければ長さは文字数と
/// 一致させる（配置が `glyph_styles[ordinal]` を写す不変条件と同じ形）。
pub(super) fn run_content(text: &str, ids: &[u32]) -> GlyphRunContent {
    let count = cluster_count(text);
    assert!(
        ids.is_empty() || count == ids.len(),
        "番号列の長さは文字数と一致させる"
    );
    let glyphs = clusters(text)
        .enumerate()
        .map(|(i, ch)| PositionedGlyph {
            text: ch.into(),
            inline_pos: i as f32 * 10.0,
            advance: 10.0,
            style: ids.get(i).map_or(StyleId::DEFAULT, |&id| StyleId(id)),
        })
        .collect();
    GlyphRunContent {
        glyphs,
        size: (count as f32 * 10.0, 10.0),
    }
}

/// GlyphRun 住人（非 Choice・ブロック軸位置 dy・装飾番号の列は [`run_content`] と同じ）。
pub(super) fn glyph_resident(text: &str, dy: f32, ids: &[u32]) -> Resident {
    Resident {
        content: ResidentContent::GlyphRun(run_content(text, ids)),
        transform: RegionTransform::translation(0.0, dy),
        effects: TextEffects::default(),
    }
}

/// Choice 住人（印の塗りの色 `fill`・ブロック軸位置 dy・`None` の素描画は GlyphRun と同一）。
pub(super) fn choice_resident(
    text: &str,
    dy: f32,
    ids: &[u32],
    fill: Option<(u8, u8, u8)>,
) -> Resident {
    let run = run_content(text, ids);
    let w = run.size.0;
    Resident {
        content: ResidentContent::Choice(ChoiceLineContent {
            run,
            segments: vec![ChoiceRowSegment {
                ordinal: 0,
                inline_range: (0.0, w),
                paint: ChoicePaint {
                    fill,
                    ..Default::default()
                },
            }]
            .into(),
            // 帯の広げは COM 層 `expand_overhang_for_band` の領分——ここでは em ボックス丈で足りる。
            band_extent: 10.0,
            band_offset: 0.0,
        }),
        transform: RegionTransform::translation(0.0, dy),
        effects: TextEffects::default(),
    }
}
