//! 画面の部品の寸法と、設定の窓・文章の窓の大きさの計算。

use crate::api::{SettingsPage, SettingsWindowDescription};
use crate::bindings::{RECT, Thickness};

/// アプリ全体に当てる小さい部品の寸法の辞書（XAML）。
pub(super) const COMPACT_SIZES: &str = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <x:Double x:Key="ComboBoxMinHeight">24</x:Double>
    <Thickness x:Key="ComboBoxPadding">8,1,0,3</Thickness>
    <x:Double x:Key="TextControlThemeMinHeight">24</x:Double>
    <Thickness x:Key="TextControlThemePadding">8,2,6,1</Thickness>
    <x:Double x:Key="NavigationViewItemOnLeftMinHeight">32</x:Double>
</ResourceDictionary>"#;

/// 行の高さの下限。
pub(super) const ROW_HEIGHT: f64 = 32.0;

/// 中身の左右の外側の余白。
pub(super) const OUTER_SIDE: f64 = 16.0;

/// 中身の上下の外側の余白。
pub(super) const OUTER_TOP: f64 = 12.0;

/// 題名の列の幅。
pub(super) const TITLE_WIDTH: f64 = 240.0;

/// 題名の列と部品の列の間。
pub(super) const COLUMN_GAP: f64 = 12.0;

/// 部品の列の幅。
pub(super) const PART_WIDTH: f64 = 224.0;

/// 部品どうしの間。
pub(super) const PART_GAP: f64 = 8.0;

/// 写すボタンの高さと、下の端の行の中身の高さの下限。
pub(super) const PART_HEIGHT: f64 = 24.0;

/// 下の端の行で、部品の上下に空く分。
pub(super) const PART_AROUND: f64 = (ROW_HEIGHT - PART_HEIGHT) / 2.0;

/// 下の端の行の上の線の太さ。
pub(super) const FOOTER_LINE: f64 = 1.0;

/// 写すボタンの中の余白。
pub(super) const BUTTON_PADDING: Thickness = Thickness {
    left: 11.0,
    top: 1.0,
    right: 11.0,
    bottom: 3.0,
};

/// 数の欄の幅。
pub(super) const NUMBER_WIDTH: f64 = 140.0;

/// スライダーの幅。
pub(super) const SLIDER_WIDTH: f64 = 128.0;

/// スライダーの隣の選択欄の幅。
pub(super) const CHOICE_WIDTH: f64 = 88.0;

/// 題名と単位の下の余白。字の下端を欄の中の字にそろえる。
pub(super) const TEXT_DROP: f64 = 1.0;

/// スイッチの外側の余白。40 を取るスイッチを `ROW_HEIGHT` に収める。
pub(super) const SWITCH_MARGIN: Thickness = Thickness {
    left: 0.0,
    top: -4.0,
    right: 0.0,
    bottom: -4.0,
};

/// 選択欄の幅の下限。
pub(super) const COMBO_MIN_WIDTH: f64 = 96.0;

/// 本文の字の大きさ。
pub(super) const BODY_FONT: f64 = 14.0;

/// 注の字の大きさ。
pub(super) const NOTE_FONT: f64 = 12.0;

/// 見出しの字の行の高さ。
pub(super) const HEADING_LINE: f64 = 20.0;

/// 注の字の行の高さ。
pub(super) const NOTE_LINE: f64 = 16.0;

/// 見出しと注の下の余白。
pub(super) const LINE_BELOW: f64 = 4.0;

/// 見出しのまとまりどうしの間。
pub(super) const SECTION_GAP: f64 = 12.0;

/// 左の欄の 1 行の高さ（上下の外側の余白を含む）。
pub(super) const PANE_ROW: f64 = 36.0;

// WinUI's template gives 12 (4 above, 8 below); the window frame takes one more pixel of the content.
/// 左の欄の一覧の上下に取られる分。
const PANE_AROUND: f64 = 13.0;

/// 題の帯の高さ。
pub(super) const TITLE_BAR: f64 = 32.0;

/// 窓の上に出す知らせの高さ。
pub(super) const BANNER: f64 = 51.0;

/// 中身の縁の線と、窓の枠に取られる分。
pub(super) const CONTENT_LINE: f64 = 2.0;

/// 開くときの高さにだけ足す余り。
// Layout rounds to whole pixels, and a window carried to another scale can lose a pixel or two
// of client height; with no slack the longest page gets a scroll bar at 150%.
const PIXEL_ROUNDING: f64 = 2.0;

/// 設定の窓の中身の最小の大きさ。
pub(super) const MIN_CLIENT: (f64, f64) = (480.0, 240.0);

/// 文章の窓を開くときの中身の大きさ。
pub(super) const TEXT_CLIENT: (f64, f64) = (720.0, 640.0);

/// 文章の窓の小さくできる限り。
pub(super) const MIN_TEXT_CLIENT: (f64, f64) = (480.0, 320.0);

/// 中身の幅の上限（外側の余白を含む）。
pub(super) const MAX_CONTENT: f64 = 560.0;

/// 開くときの高さの上限（知らせを除く）。
const MAX_HEIGHT: f64 = 480.0;

// WinUI overwrites the row padding with these same values after mouse or keyboard input, so any
// other value would make the row pitch depend on the last input device.
/// メニューの行の中の余白。
pub(super) const ROW_PADDING: Thickness = Thickness {
    left: 11.0,
    top: 4.0,
    right: 11.0,
    bottom: 5.0,
};

/// メニューの区切り線の中の余白。
pub(super) const SEPARATOR_PADDING: Thickness = Thickness {
    left: -4.0,
    top: 4.0,
    right: -4.0,
    bottom: 4.0,
};

/// 拡大率 100% での、メニューの絵の一辺。
pub(super) const ICON_SIDE: u32 = 16;

/// 大きさ 14 の字が伸びる倍率。`factor` は「テキストのサイズ」の 1.0〜2.25。
pub(super) fn text_width_scale(factor: f64) -> f64 {
    // WinUI enlarges small text more than large text; this is its curve at BODY_FONT.
    let growth = (18.0 - std::f64::consts::E * BODY_FONT.ln()).max(0.0);
    (BODY_FONT + growth * (factor - 1.0)) / BODY_FONT
}

/// 左の欄の幅（倍率を掛ける前）。
pub(super) fn pane_width(pages: &[SettingsPage]) -> f64 {
    let longest = pages
        .iter()
        .map(|page| page.label.chars().count())
        .max()
        .unwrap_or(0);
    let width = 44.0 + BODY_FONT * longest as f64;
    ((width / 4.0).ceil() * 4.0).clamp(120.0, 240.0)
}

/// 設定の窓を開くときの中身の大きさ。題の帯を含み、幅には `scale` を掛け終えている。
pub(super) fn settings_client_size(window: &SettingsWindowDescription, scale: f64) -> (f64, f64) {
    let content = OUTER_SIDE * 2.0 + TITLE_WIDTH + COLUMN_GAP + PART_WIDTH;
    let width = (pane_width(&window.pages) + content + CONTENT_LINE) * scale;
    let longest = window.pages.iter().map(page_height).fold(0.0, f64::max);
    let list = PANE_ROW * window.pages.len() as f64 + PANE_AROUND;
    let height = (TITLE_BAR + (CONTENT_LINE + longest).max(list) + PIXEL_ROUNDING)
        .clamp(MIN_CLIENT.1, MAX_HEIGHT);
    let banner = if window.banner.is_some() { BANNER } else { 0.0 };
    (width, height + banner)
}

fn page_height(page: &SettingsPage) -> f64 {
    let notes = |notes: &[String]| (NOTE_LINE + LINE_BELOW) * notes.len() as f64;
    let subject = if page.subject.is_some() {
        ROW_HEIGHT + SECTION_GAP
    } else {
        0.0
    };
    let sections: f64 = page
        .sections
        .iter()
        .map(|section| {
            let items: f64 = section
                .items
                .iter()
                .map(|item| ROW_HEIGHT + notes(&item.notes))
                .sum();
            HEADING_LINE + LINE_BELOW + notes(&section.notes) + items
        })
        .sum();
    let gaps = SECTION_GAP * page.sections.len().saturating_sub(1) as f64;
    OUTER_TOP * 2.0 + subject + sections + gaps
}

/// 作業域に収まるなら `None`。収まらなければ、収めた矩形。単位は画面の画素。
pub(super) fn fit_to_work_area(window: RECT, work: RECT) -> Option<RECT> {
    let (width, height) = (window.right - window.left, window.bottom - window.top);
    let (work_width, work_height) = (work.right - work.left, work.bottom - work.top);
    if width <= work_width && height <= work_height {
        return None;
    }
    let (width, height) = (width.min(work_width), height.min(work_height));
    let left = window.left.clamp(work.left, work.right - width);
    let top = window.top.clamp(work.top, work.bottom - height);
    Some(RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
}

/// 窓の最小の大きさ。`base` は窓ごとの下限、`client` は今の中身の大きさで、単位は画面の画素。
pub(super) fn minimum_size(base: (f64, f64), client: (i32, i32), dpi: u32) -> (f64, f64) {
    let logical = |pixels: i32| f64::from(pixels) * 96.0 / f64::from(dpi);
    (base.0.min(logical(client.0)), base.1.min(logical(client.1)))
}

/// 小さくできる限りを、枠を含む画面の画素に直す。`border` は枠 1 辺の太さ、`work` は作業域の幅と高さ。
pub(super) fn minimum_track(
    minimum: (f64, f64),
    dpi: u32,
    border: i32,
    work: (i32, i32),
) -> (i32, i32) {
    let pixels = |logical: f64| (logical * f64::from(dpi) / 96.0).round() as i32;
    // The content reaches up into the title bar, so there is no frame above it.
    (
        (pixels(minimum.0) + 2 * border).min(work.0),
        (pixels(minimum.1) + border).min(work.1),
    )
}

#[cfg(test)]
#[path = "metrics_tests.rs"]
mod tests;
