//! 文章の窓の中に、塊の列を上から順に並べて描く部品。

use std::collections::BTreeSet;

use windows_reactor::{
    AutomationHeadingLevel, Border, Callback, Color, EncodedImage, FontWeight, Grid, GridLength,
    HorizontalAlignment, HyperlinkButton, Image, RichText, RichTextBlock, RichTextInline,
    RichTextRun, StackPanel, Stretch, TextBlock, TextWrapping, Thickness, View,
};

use super::text::{BODY_FONT_SIZE, Message, zoomed};
use crate::api::{Block, BlockBody, BlockImage, CellAlign, TextRun};

/// 字下げ 1 段の幅。拡大率を掛けると、深い段が窓の幅を超える。
const INDENT: f64 = 20.0;
const QUOTE_LINE: f64 = 3.0;
const MARKER_GAP: f64 = 4.0;
/// 塊の上下の余白。塊の間を空けずに積むので、続く引用の線がつながる。
const BLOCK_PADDING: f64 = 4.0;
const CODE_PADDING: f64 = 8.0;
const CELL_PADDING: f64 = 4.0;
/// 表の列の幅の比の下限と上限（字数）。
const COLUMN_CHARS: (usize, usize) = (4, 40);
/// `HyperlinkButton` の既定の左右それぞれの余白 11 と枠 1。上流に余白を変える口が無いので、外側の余白で打ち消す。
const LINK_INSET: f64 = 12.0;
const FILL: Color = Color::argb(0x20, 0x80, 0x80, 0x80);
const LINE: Color = Color::argb(0x80, 0x80, 0x80, 0x80);

/// 展開に失敗した画像の、タブの番号と指し先。
pub(super) type FailedImages = BTreeSet<(usize, String)>;

/// 塊を描くときに、窓の状態から借りるもの。
#[derive(Clone, Copy)]
pub(super) struct Drawing<'a> {
    pub(super) tab: usize,
    pub(super) zoom: usize,
    /// 表の見出しの行の中か。
    pub(super) bold: bool,
    pub(super) failed: &'a FailedImages,
    /// 押された・失敗したときに、この知らせを窓へ送る口を作る。
    pub(super) message: &'a dyn Fn(Message) -> Callback<()>,
}

/// 塊の列を縦に積む。`align` は塊それぞれを寄せる側。
pub(super) fn stack(blocks: &[Block], align: CellAlign, drawing: Drawing<'_>) -> StackPanel {
    let rows: Vec<View> = blocks
        .iter()
        .map(|block| block_view(block, align, drawing))
        .collect();
    StackPanel::new().children(rows)
}

/// 列の幅の比。列のいちばん長いマスの字数。
fn column_widths(columns: usize, rows: &[Vec<Vec<Block>>]) -> Vec<f64> {
    let (min, max) = COLUMN_CHARS;
    (0..columns)
        .map(|column| {
            let longest = rows
                .iter()
                .filter_map(|row| row.get(column))
                .map(|cell| cell_chars(cell))
                .max()
                .unwrap_or(0);
            longest.clamp(min, max) as f64
        })
        .collect()
}

fn cell_chars(cell: &[Block]) -> usize {
    cell.iter()
        .map(|block| match &block.body {
            BlockBody::Text(runs) => runs.iter().map(|run| run.text.chars().count()).sum(),
            BlockBody::Code(text) | BlockBody::Link { text, .. } => text.chars().count(),
            BlockBody::Image(_) | BlockBody::Rule | BlockBody::Table { .. } => 0,
        })
        .sum()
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
fn block_view(block: &Block, align: CellAlign, drawing: Drawing<'_>) -> View {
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
    let frame = match align {
        CellAlign::Left => frame,
        CellAlign::Center => frame.horizontal_alignment(HorizontalAlignment::Center),
        CellAlign::Right => frame.horizontal_alignment(HorizontalAlignment::Right),
    };
    if !marked {
        return frame.content(body_view(block, 0, drawing)).into();
    }
    let marker = TextBlock::new()
        .text(&block.marker)
        .font_size(zoomed(font_size(block.heading), drawing.zoom))
        .min_width(INDENT)
        .padding(Thickness::new(0.0, 0.0, MARKER_GAP, 0.0));
    frame
        .content(
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .children((marker, body_view(block, 1, drawing))),
        )
        .into()
}

/// 塊の中身。`column` は記号の隣に置くときの列。
fn body_view(block: &Block, column: i32, drawing: Drawing<'_>) -> View {
    let size = zoomed(font_size(block.heading), drawing.zoom);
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
        BlockBody::Table { aligns, rows } => {
            table_view(aligns, rows, drawing).grid_column(column).into()
        }
        BlockBody::Image(image) => {
            let failure = (drawing.tab, image.source.clone());
            if drawing.failed.contains(&failure) {
                let fallback = plain(&image.fallback).grid_column(column);
                return if block.heading > 0 || drawing.bold {
                    fallback.font_weight(FontWeight::BOLD).into()
                } else {
                    fallback.into()
                };
            }
            image_view(image, drawing).grid_column(column).into()
        }
        BlockBody::Link { text, url } => link_view(text, url, block.heading, drawing)
            .grid_column(column)
            .into(),
    }
}

/// 罫線つきの表。最初の行に地の色を付ける。
fn table_view(aligns: &[CellAlign], rows: &[Vec<Vec<Block>>], drawing: Drawing<'_>) -> Grid {
    let mut cells: Vec<View> = Vec::new();
    for (row, line) in rows.iter().enumerate() {
        let drawing = Drawing {
            bold: row == 0,
            ..drawing
        };
        for (column, (cell, align)) in line.iter().zip(aligns).enumerate() {
            let first = |index: usize| if index == 0 { 1.0 } else { 0.0 };
            let frame = Border::new()
                .grid_row(row as i32)
                .grid_column(column as i32)
                .border_brush(LINE)
                .border_thickness(Thickness::new(first(column), first(row), 1.0, 1.0))
                .padding(CELL_PADDING)
                .content(stack(cell, *align, drawing));
            cells.push(if row == 0 {
                frame.background(FILL).into()
            } else {
                frame.into()
            });
        }
    }
    Grid::new()
        .columns(
            column_widths(aligns.len(), rows)
                .into_iter()
                .map(GridLength::Star),
        )
        .rows(rows.iter().map(|_| GridLength::Auto))
        .children(cells)
}

/// 元の幅に拡大率を掛けた幅を上限に、置き場の幅まで縮む画像。
fn image_view(image: &BlockImage, drawing: Drawing<'_>) -> Image {
    Image::new()
        .source_data(EncodedImage::new(image.bytes.clone()))
        .stretch(Stretch::Uniform)
        .horizontal_alignment(HorizontalAlignment::Left)
        .max_width(zoomed(f64::from(image.width), drawing.zoom))
        .automation_name(&image.name)
        .on_failed((drawing.message)(Message::ImageFailed(
            drawing.tab,
            image.source.clone(),
        )))
}

/// 押すと行き先を知らせで返すリンク。行き先は上流に渡さない。
fn link_view(text: &str, url: &str, heading: u8, drawing: Drawing<'_>) -> HyperlinkButton {
    let label = TextBlock::new()
        .text(text)
        .font_size(zoomed(font_size(heading), drawing.zoom))
        .text_wrapping(TextWrapping::Wrap);
    let label = if heading > 0 || drawing.bold {
        label.font_weight(FontWeight::BOLD)
    } else {
        label
    };
    let link = HyperlinkButton::new()
        .automation_name(text)
        .margin(Thickness::new(-LINK_INSET, 0.0, -LINK_INSET, 0.0))
        .on_click((drawing.message)(Message::LinkPressed(url.to_string())));
    let link = if heading > 0 {
        link.automation_heading_level(heading_level(heading))
    } else {
        link
    };
    link.content(label)
}

#[cfg(test)]
#[path = "blocks_tests.rs"]
mod tests;
