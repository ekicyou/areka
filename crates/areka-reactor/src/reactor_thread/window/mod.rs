//! reactor のスレッドで上流の部品として作る窓の区画。

mod blocks;
mod bounds;
mod rows;
mod settings;
mod text;

use windows_reactor::{Border, KeyEventInfo, PointerEventInfo, RoutedCallback, View};

use crate::bindings::HWND;

pub(super) use settings::{
    PageCall, SettingsWindow, SettingsWindowInput, has_pages, next_page_call,
    open_hwnd as open_settings_hwnd,
};
pub(super) use text::{
    ShowLog, TextWindow, TextWindowInput, open_hwnd, replaces, show_log, showable,
};

/// 開いている文章の窓と設定の窓の取っ手。
pub(super) fn open_hwnds() -> Vec<HWND> {
    let mut open = text::open_hwnds();
    open.extend(settings::open_hwnd());
    open
}

/// 題の帯を含む窓の中身の全体の包み。どこを押した後でも、キーはここを通る。
// A release nobody takes makes WinUI focus its own scroll viewer outside this tree, also when the
// title bar was pressed, and then no key reaches the window's parts.
fn whole_window(frame: View, on_key: RoutedCallback<KeyEventInfo>) -> Border {
    Border::new()
        .on_preview_key_down(on_key)
        .on_pointer_released(RoutedCallback::new(|_: PointerEventInfo| true))
        .content(frame)
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
