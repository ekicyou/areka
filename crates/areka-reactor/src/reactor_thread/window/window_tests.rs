use std::ptr::null_mut;

use windows_core::{PCWSTR, w};
use windows_reactor::TextBlock;

use super::*;
use crate::bindings::{
    CreateWindowExW, DestroyWindow, GetModuleHandleW, GetWindowRect, MONITOR_DEFAULTTONEAREST,
    MonitorFromWindow, RECT, WS_EX_TOOLWINDOW, WS_POPUP,
};
use crate::reactor_thread::receiver::work_area_of;

/// 画面に出さない窓。
pub(in crate::reactor_thread) struct Hidden(pub(in crate::reactor_thread) HWND);

impl Hidden {
    pub(in crate::reactor_thread) fn at(window: RECT) -> Self {
        // SAFETY: "STATIC" is a system class and every pointer is null or a static
        // NUL-terminated string; the window is never shown.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW as u32,
                w!("STATIC"),
                PCWSTR::null(),
                WS_POPUP,
                window.left,
                window.top,
                window.right - window.left,
                window.bottom - window.top,
                null_mut(),
                null_mut(),
                GetModuleHandleW(PCWSTR::null()),
                null_mut(),
            )
        };
        assert!(!hwnd.is_null());
        Self(hwnd)
    }

    pub(super) fn rect(&self) -> RECT {
        let mut rect = RECT::default();
        // SAFETY: the window is alive and `rect` is writable.
        assert!(unsafe { GetWindowRect(self.0, &mut rect) }.as_bool());
        rect
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        // SAFETY: the window was created by this thread.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

pub(super) fn primary_work_area() -> RECT {
    // SAFETY: a null window only selects a monitor.
    work_area_of(unsafe { MonitorFromWindow(null_mut(), MONITOR_DEFAULTTONEAREST as u32) })
        .expect("a monitor")
}

#[test]
fn the_outermost_part_takes_keys_and_unclaimed_releases() {
    let shown = format!(
        "{:?}",
        whole_window(
            TextBlock::new().text("本文").into(),
            RoutedCallback::new(|_: KeyEventInfo| false)
        )
    );
    assert!(shown.contains("PreviewKeyDown"), "{shown}");
    assert!(shown.contains("PointerReleased"), "{shown}");
}

#[test]
fn a_choice_list_is_wrapped_to_take_the_arrow_on_entry() {
    let shown = format!("{:?}", arrow_list(ComboBox::new()));
    assert!(shown.contains("ComboBox"), "{shown}");
    assert!(shown.contains("PointerEntered"), "{shown}");
}
