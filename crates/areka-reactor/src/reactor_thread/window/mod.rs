//! reactor のスレッドで上流の部品として作る窓の区画。

mod blocks;
mod bounds;
mod held;
mod rows;
mod settings;
mod text;

use std::ptr::null_mut;

use tracing::warn;
use windows_core::PCWSTR;
use windows_reactor::{Border, ComboBox, KeyEventInfo, PointerEventInfo, RoutedCallback, View};

use crate::api::TextWindowId;
use crate::bindings::{HWND, IDC_ARROW, LoadCursorW, SetCursor};

pub(super) use settings::{
    PageCall, SettingsWindow, SettingsWindowInput, has_pages, next_page_call,
    open_hwnd as open_settings_hwnd,
};
pub(super) use text::{ShowLog, TextWindow, TextWindowInput, replaces, show_log, showable};

/// 開いている文章の窓と設定の窓の取っ手。
pub(super) fn open_hwnds() -> Vec<HWND> {
    let mut open = text::open_hwnds();
    open.extend(settings::open_hwnd());
    open
}

/// 文章の窓を出す頼みを受けた。開いている窓に届かなければ控え、残す記録の種類を答える。
pub(super) fn ask_text_window(id: TextWindowId) -> ShowLog {
    let reaches_open = text::reaches_open(id);
    held::waiting(|waiting| waiting.asked(id, reaches_open));
    show_log(reaches_open)
}

/// 閉じた文章の窓の記述を手放してよいか。
pub(super) fn releases_text_window(id: TextWindowId) -> bool {
    let open = text::reaches_open(id);
    held::waiting(|waiting| waiting.releases(id, open))
}

/// 選択欄の包み。マウスが入ったときにカーソルを矢印にする。
// WinUI bug microsoft-ui-xaml #8829: opening a list brings back a stale cursor shape left on the
// thread, such as the window-frame resize shape. The wrapper puts the arrow back on the way in.
fn arrow_list(list: ComboBox) -> Border {
    Border::new()
        // Routed: a plain closure is queued and runs after the event.
        .on_pointer_entered(RoutedCallback::new(|_: PointerEventInfo| {
            show_arrow();
            false
        }))
        .content(list)
}

/// このスレッドのカーソルを矢印にする。
fn show_arrow() {
    // SAFETY: a null instance with a system cursor id; the id is a resource number, never read as text.
    let arrow = unsafe { LoadCursorW(null_mut(), PCWSTR(IDC_ARROW.0.cast())) };
    // A null handle would hide the cursor.
    if arrow.is_null() {
        warn!(
            event = "reactor_list_cursor_failed",
            error = %std::io::Error::last_os_error(),
            "[window::show_arrow] the cursor was left as it was"
        );
        return;
    }
    // SAFETY: `arrow` is a non-null shared system cursor, which is never destroyed.
    unsafe { SetCursor(arrow) };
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
pub(super) mod tests;
