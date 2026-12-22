//! 文章の窓の中に、塊の列を上から順に並べて描く部品。

use windows_reactor::{
    AutomationHeadingLevel, Border, Color, Grid, GridLength, RichText, RichTextBlock,
    RichTextInline, RichTextRun, StackPanel, TextBlock, TextWrapping, Thickness, View,
};

use super::text::{BODY_FONT_SIZE, zoomed};
use crate::api::{Block, BlockBody, TextRun};

/// 字下げ 1 段の幅。拡大率を掛けると、深い段が窓の幅を超える。
const INDENT: f64 = 20.0;
const QUOTE_LINE: f64 = 3.0;
const MARKER_GAP: f64 = 4.0;
/// 塊の上下の余白。塊の間を空けずに積むので、続く引用の線がつながる。
const BLOCK_PADDING: f64 = 4.0;
const CODE_PADDING: f64 = 8.0;
const FILL: Color = Color::argb(0x20, 0x80, 0x80, 0x80);
const LINE: Color = Color::argb(0x80, 0x80, 0x80, 0x80);

/// 塊の列を縦に積む。
pub(super) fn stack<'a>(blocks: impl IntoIterator<Item = &'a Block>, zoom: usize) -> StackPanel {
    let rows: Vec<View> = blocks.into_iter().map(|b| block_view(b, zoom)).collect();
    StackPanel::new().children(rows)
}

/// 文とコードの長さの和（バイト）。
pub(super) fn text_bytes<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> usize {
    blocks
        .into_iter()
        .map(|block| match &block.body {
            BlockBody::Text(runs) => runs.iter().map(|run| run.text.len()).sum(),
            BlockBody::Code(text) => text.len(),
            BlockBody::Table { rows, .. } => rows.iter().flatten().map(text_bytes).sum(),
            BlockBody::Image(_) | BlockBody::Rule | BlockBody::Link { .. } => 0,
        })
        .sum()
}

fn font_size(heading: u8) -> f64 {
    match heading {
        0 => BODY_FONT_SIZE,
        1 => 28.0,
        2 => 22.0,
        3 => 18.0,
        _ => 16.0,
    }
}

fn heading_level(heading: u8) -> AutomationHeadingLevel {
    match heading {
        0 => AutomationHeadingLevel::None,
        1 => AutomationHeadingLevel::Level1,
        2 => AutomationHeadingLevel::Level2,
        3 => AutomationHeadingLevel::Level3,
        4 => AutomationHeadingLevel::Level4,
        5 => AutomationHeadingLevel::Level5,
        _ => AutomationHeadingLevel::Level6,
    }
}

/// 文を太字・斜体・改行で分ける。見出しは全部を太字にする。
fn inlines(runs: &[TextRun], heading: bool) -> Vec<RichTextInline> {
    let mut inlines = Vec::new();
    for run in runs {
        for (index, line) in run.text.split('\n').enumerate() {
            if index > 0 {
                inlines.push(RichTextInline::LineBreak);
            }
            if !line.is_empty() {
                inlines.push(RichTextInline::Run(RichTextRun {
                    text: line.to_string(),
                    is_bold: heading || run.bold,
                    is_italic: run.italic,
                }));
            }
        }
    }
    inlines
}

/// 字下げと引用の左の線を持つ塊 1 つ。記号は字下げの最後の 1 段に置く。
fn block_view(block: &Block, zoom: usize) -> View {
    let marked = !block.marker.is_empty();
    let steps = block.depth.saturating_sub(u8::from(marked));
    let indent = f64::from(steps) * INDENT;
    let line = if block.quoted { QUOTE_LINE } else { 0.0 };
    let frame = Border::new().padding(Thickness::new(
        (indent - line).max(0.0),
        BLOCK_PADDING,
        0.0,
        BLOCK_PADDING,
    ));
    let frame = if block.quoted {
        frame
            .border_brush(LINE)
            .border_thickness(Thickness::new(line, 0.0, 0.0, 0.0))
    } else {
        frame
    };
    if !marked {
        return frame.content(body_view(block, zoom, 0)).into();
    }
    let marker = TextBlock::new()
        .text(&block.marker)
        .font_size(zoomed(font_size(block.heading), zoom))
        .min_width(INDENT)
        .padding(Thickness::new(0.0, 0.0, MARKER_GAP, 0.0));
    frame
        .content(
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .children((marker, body_view(block, zoom, 1))),
        )
        .into()
}

/// 塊の中身。`column` は記号の隣に置くときの列。
fn body_view(block: &Block, zoom: usize, column: i32) -> View {
    let size = zoomed(font_size(block.heading), zoom);
    let plain = |text: &str| {
        TextBlock::new()
            .text(text)
            .font_size(size)
            .is_text_selection_enabled(true)
            .text_wrapping(TextWrapping::Wrap)
    };
    match &block.body {
        BlockBody::Text(runs) => {
            let heading = block.heading > 0;
            let text = RichTextBlock::new()
                .paragraphs(RichText::single_paragraph(inlines(runs, heading)))
                .font_size(size)
                .is_text_selection_enabled(true)
                .text_wrapping(TextWrapping::Wrap)
                .grid_column(column);
            if heading {
                text.automation_heading_level(heading_level(block.heading))
                    .into()
            } else {
                text.into()
            }
        }
        BlockBody::Code(text) => Border::new()
            .background(FILL)
            .padding(CODE_PADDING)
            .grid_column(column)
            .content(plain(text).font_family("Consolas, MS Gothic"))
            .into(),
        BlockBody::Rule => Border::new()
            .height(1.0)
            .background(LINE)
            .grid_column(column)
            .into(),
        // shortcut: 表はマスを縦に並べ、画像とリンクは字だけを出す。表・画像・リンクの部品を作るときに置き換える。
        BlockBody::Table { rows, .. } => stack(rows.iter().flatten().flatten(), zoom)
            .grid_column(column)
            .into(),
        BlockBody::Image(image) => plain(&image.fallback).grid_column(column).into(),
        BlockBody::Link { text, .. } => plain(text).grid_column(column).into(),
    }
}

#[cfg(test)]
#[path = "blocks_tests.rs"]
mod tests;
