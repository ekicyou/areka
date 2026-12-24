//! 設定の窓の行・見出し・注の部品。見た目だけを持ち、値と知らせを知らない。

use windows_reactor::{
    AutomationHeadingLevel, Border, FontWeight, Grid, GridLength, HorizontalAlignment, Orientation,
    StackPanel, TextBlock, TextWrapping, Thickness, VerticalAlignment, View,
};

use crate::reactor_thread::metrics::{
    BODY_FONT, COLUMN_GAP, HEADING_LINE, LINE_BELOW, NOTE_FONT, NOTE_LINE, PART_GAP, PART_WIDTH,
    ROW_HEIGHT,
};

/// 題名が左、部品が右の 1 行。`title_drop` は題名の下の余白。
pub(super) fn row(title: &str, title_drop: f64, part: View, scale: f64) -> View {
    Grid::new()
        .columns([GridLength::STAR, GridLength::Pixel(PART_WIDTH * scale)])
        .column_spacing(COLUMN_GAP)
        .min_height(ROW_HEIGHT)
        .children((
            text(title, title_drop),
            Border::new()
                .grid_column(1)
                .horizontal_alignment(HorizontalAlignment::Left)
                .vertical_alignment(VerticalAlignment::Center)
                .content(part),
        ))
        .into()
}

/// 行の中の字。`drop` は下の余白。
pub(super) fn text(text: &str, drop: f64) -> View {
    TextBlock::new()
        .text(text)
        .text_wrapping(TextWrapping::Wrap)
        .vertical_alignment(VerticalAlignment::Center)
        .margin(Thickness::new(0.0, 0.0, 0.0, drop))
        .into()
}

/// 部品の列の中で、部品を横に並べる。
pub(super) fn parts(children: Vec<View>) -> View {
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(PART_GAP)
        .children(children)
        .into()
}

/// 見出し。
pub(super) fn heading(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(BODY_FONT)
        .font_weight(FontWeight::SEMI_BOLD)
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .text_wrapping(TextWrapping::Wrap)
        .min_height(HEADING_LINE)
        .margin(Thickness::new(0.0, 0.0, 0.0, LINE_BELOW))
        .into()
}

/// 注。
pub(super) fn note(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(NOTE_FONT)
        .text_wrapping(TextWrapping::Wrap)
        .min_height(NOTE_LINE)
        .margin(Thickness::new(0.0, 0.0, 0.0, LINE_BELOW))
        .into()
}
