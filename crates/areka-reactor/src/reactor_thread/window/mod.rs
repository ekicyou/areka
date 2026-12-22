//! reactor のスレッドで上流の部品として作る窓の区画。

mod blocks;
mod settings;
mod text;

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
