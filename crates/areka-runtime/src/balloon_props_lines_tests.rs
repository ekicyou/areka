use areka_emo_text::layout::{FixedMetrics, LayoutEngine, WrapPlan};
use areka_emo_text::region::TextRegion;
use areka_emo_text::state::{TextItem, TextLayerConfig};
use areka_emo_text::writing::WritingMode;
use areka_parsers::balloon::{
    BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
};

use super::fit_count;

const IMAGE: (u32, u32) = (600, 600);
const FONT: f32 = 20.0;

fn pitch() -> f32 {
    TextLayerConfig::default().line_pitch(FONT)
}

/// `validrect` の順は top, bottom, left, right。
fn region(mode: WritingMode, origin: (i32, i32), validrect: (i32, i32, i32, i32)) -> TextRegion {
    let model = BalloonModel::new(
        WindowPosition::new(None, None),
        Origin::new(Some(origin.0), Some(origin.1)),
        WordWrapPoint::new(None, None),
        ValidRect::new(
            Some(validrect.0),
            Some(validrect.1),
            Some(validrect.2),
            Some(validrect.3),
        ),
        Font::new(None, Some(FONT as u32), FontColor::new(None, None, None)),
        None,
        None,
    );
    TextRegion::resolve(&model, IMAGE, mode)
}

/// 書き始めの点から送りの向きへ測った、行（列）を置ける長さ。
fn extent_from_start(region: &TextRegion, mode: WritingMode) -> f32 {
    match mode {
        WritingMode::HorizontalTb => region.bottom() - region.start().1,
        WritingMode::VerticalRl => region.start().0 - region.left(),
        WritingMode::VerticalLr => region.right() - region.start().0,
    }
}

/// 表示の配置へ 1 字の行を 1 つずつ足し、あふれ（見える窓の送り）が初めて起きる直前の行の数。
/// 1 行目だけのあふれは見える窓に現れないので、1 行以上入る範囲で呼ぶ。
fn lines_shown_before_overflow(region: &TextRegion, mode: WritingMode) -> u32 {
    let mut items = vec![TextItem::glyph("あ")];
    for count in 1..=64usize {
        let lines = LayoutEngine::layout(
            &items,
            count,
            region,
            mode,
            FONT,
            &FixedMetrics,
            WrapPlan::CharByChar,
        );
        assert_eq!(lines.len(), count);
        if LayoutEngine::visible_window(&lines, region, mode).first_visible_line > 0 {
            return (count - 1) as u32;
        }
        items.push(TextItem::LineBreak { ratio: 1.0 });
        items.push(TextItem::glyph("あ"));
    }
    panic!("64 行でもあふれない: {mode:?}");
}

/// 行 `k` 本がちょうど入る長さと、その 1 画素前後。
fn boundary_extents() -> Vec<i32> {
    (2..=5)
        .flat_map(|k| {
            let exact = (FONT + (k - 1) as f32 * pitch()) as i32;
            [exact - 1, exact, exact + 1]
        })
        .collect()
}

fn assert_formula_matches_display(mode: WritingMode, region_for: impl Fn(i32) -> TextRegion) {
    for extent in boundary_extents() {
        let region = region_for(extent);
        assert_eq!(extent_from_start(&region, mode), extent as f32, "{mode:?}");
        assert_eq!(
            fit_count(extent as f32, FONT, pitch()),
            lines_shown_before_overflow(&region, mode),
            "{mode:?} extent {extent}",
        );
    }
}

#[test]
fn horizontal_line_count_matches_the_display_at_each_boundary() {
    assert_formula_matches_display(WritingMode::HorizontalTb, |extent| {
        region(
            WritingMode::HorizontalTb,
            (10, 30),
            (0, 30 + extent, 0, 500),
        )
    });
}

#[test]
fn vertical_rl_column_count_matches_the_display_at_each_boundary() {
    assert_formula_matches_display(WritingMode::VerticalRl, |extent| {
        region(
            WritingMode::VerticalRl,
            (470, 10),
            (0, 500, 470 - extent, 500),
        )
    });
}

#[test]
fn vertical_lr_column_count_matches_the_display_at_each_boundary() {
    assert_formula_matches_display(WritingMode::VerticalLr, |extent| {
        region(WritingMode::VerticalLr, (30, 10), (0, 500, 0, 30 + extent))
    });
}

#[test]
fn lines_are_counted_from_the_writing_start_not_the_whole_height() {
    let mode = WritingMode::HorizontalTb;
    let region = region(mode, (0, 50), (0, 200, 0, 400));
    assert_eq!(pitch(), 22.0);
    assert_eq!(lines_shown_before_overflow(&region, mode), 6);
    assert_eq!(
        fit_count(extent_from_start(&region, mode), FONT, pitch()),
        6
    );
    assert_eq!(fit_count(region.bottom() - region.top(), FONT, pitch()), 9);
}
