//! 通知領域の知らせを受ける窓の処理を差し替え、知らせを仕分けて列へ積む。

use std::cell::Cell;
use std::io;
use std::mem::transmute;

use tracing::{debug, error};
use windows_core::{BOOL, PWSTR, w};

use crate::api::{HiddenWindow, ScreenPoint};
use crate::bindings::{
    CallWindowProcW, DefWindowProcW, EnumThreadWindows, GWLP_WNDPROC, GetCurrentThreadId,
    GetMonitorInfoW, GetWindowTextW, HMONITOR, HWND, LPARAM, LRESULT, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromPoint, NIN_KEYSELECT, NIN_SELECT, POINT, RECT, RegisterWindowMessageW,
    SetWindowLongPtrW, UINT, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_MOUSEMOVE, WM_SETTINGCHANGE, WM_TIMER, WNDPROC, WPARAM,
};
use crate::reactor_thread::tray::{self, Click, RETRY_TIMER, TrayInput};

/// 上流（windows-reactor 0.101.0）が通知領域の知らせを受ける窓に付ける題。
const TITLE: &str = "windows-notifyicon";

#[derive(Clone, Copy)]
struct Adopted {
    original: WNDPROC,
    taskbar_created: u32,
}

thread_local! {
    static ADOPTED: Cell<Option<Adopted>> = const { Cell::new(None) };
}

/// このスレッドの上流の受ける窓を 1 つ見つけ、処理を差し替える（元へは戻さない）。
pub(crate) fn adopt() -> Result<HWND, String> {
    let found = titled_windows();
    let result = match found[..] {
        [window] => subclass(window).map(|()| window),
        _ => Err(format!("expected exactly one window titled {TITLE}")),
    };
    if let Err(reason) = &result {
        error!(
            event = "tray_receiver_missing",
            found = found.len(),
            reason = reason.as_str(),
            "[receiver::adopt] no notification-area icons will be shown"
        );
    }
    result
}

fn subclass(window: HWND) -> Result<(), String> {
    // SAFETY: the argument is a static NUL-terminated string.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if taskbar_created == 0 {
        return Err(format!(
            "RegisterWindowMessageW: {}",
            io::Error::last_os_error()
        ));
    }
    // SAFETY: `window` is a live window of this thread, and `receiver_proc` is a window
    // procedure that lives as long as the process.
    let previous = unsafe {
        SetWindowLongPtrW(
            window,
            GWLP_WNDPROC,
            receiver_proc as *const () as usize as _,
        )
    } as usize;
    if previous == 0 {
        return Err(format!("SetWindowLongPtrW: {}", io::Error::last_os_error()));
    }
    // Adopting the same window again must not make the receiver its own original.
    if previous != receiver_proc as *const () as usize {
        ADOPTED.set(Some(Adopted {
            // SAFETY: a non-zero GWLP_WNDPROC value is what CallWindowProcW takes as the
            // previous procedure, and WNDPROC has the size and niche of that value.
            original: unsafe { transmute::<usize, WNDPROC>(previous) },
            taskbar_created,
        }));
    }
    Ok(())
}

fn titled_windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> BOOL {
        // A longer title fills the buffer and so never equals TITLE.
        let mut title = [0u16; 32];
        // SAFETY: the buffer is writable for the length passed.
        let len = unsafe { GetWindowTextW(window, PWSTR(title.as_mut_ptr()), title.len() as i32) };
        if String::from_utf16_lossy(&title[..len.max(0) as usize]) == TITLE {
            // SAFETY: `found` is the vector `titled_windows` lends for the enumeration.
            unsafe { &mut *(found as *mut Vec<HWND>) }.push(window);
        }
        true.into()
    }
    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only runs during this call, while `found` is alive and not otherwise used.
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(collect),
            &raw mut found as LPARAM,
        );
    }
    found
}

/// 版 4 の知らせを読む。受け持たないもの（ダブルクリックや生のマウスの知らせ）は `None`。
pub(crate) fn read_click(wparam: WPARAM, lparam: LPARAM) -> Option<Click> {
    match lparam as u16 as i32 {
        // Some shells send NIN_KEYSELECT twice for Enter; raising twice ends in the same state.
        NIN_SELECT | NIN_KEYSELECT => Some(Click::Activate),
        WM_CONTEXTMENU => Some(Click::Menu(ScreenPoint {
            x: wparam as u16 as i16 as i32,
            y: (wparam >> 16) as u16 as i16 as i32,
        })),
        _ => None,
    }
}

/// 点を作業域の一番近い点へ寄せる。
pub(crate) fn clamp_to_work_area(at: ScreenPoint, work: RECT) -> ScreenPoint {
    ScreenPoint {
        x: at.x.min(work.right - 1).max(work.left),
        y: at.y.min(work.bottom - 1).max(work.top),
    }
}

/// 点に一番近いモニターの作業域。
fn work_area_at(at: ScreenPoint) -> Option<RECT> {
    // SAFETY: MonitorFromPoint takes the point by value and always gives the nearest monitor.
    work_area_of(unsafe {
        MonitorFromPoint(POINT { x: at.x, y: at.y }, MONITOR_DEFAULTTONEAREST as u32)
    })
}

/// モニターの作業域。
pub(crate) fn work_area_of(monitor: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` has its cbSize set and is writable; a null monitor only makes the call fail.
    let known = unsafe { GetMonitorInfoW(monitor, &mut info) };
    known.as_bool().then_some(info.rcWork)
}

/// アイコンの上の点（作業域の外）を、メニューを開ける作業域の内の点にする。
fn settle(click: Click) -> Click {
    let Click::Menu(at) = click else {
        return click;
    };
    match work_area_at(at) {
        Some(work) => Click::Menu(clamp_to_work_area(at, work)),
        None => {
            debug!(
                event = "tray_work_area_unknown",
                x = at.x,
                y = at.y,
                error = %io::Error::last_os_error(),
            );
            click
        }
    }
}

fn rescale_reason(msg: UINT) -> Option<&'static str> {
    match msg as i32 {
        WM_DISPLAYCHANGE => Some("display_change"),
        WM_DPICHANGED => Some("dpi_changed"),
        WM_SETTINGCHANGE => Some("setting_change"),
        _ => None,
    }
}

unsafe extern "system" fn receiver_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(adopted) = ADOPTED.get() else {
        // SAFETY: the arguments are the ones the system passed to this window procedure.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    let input = if tray::is_callback(msg) {
        match read_click(wparam, lparam) {
            Some(click) => TrayInput::Callback {
                message: msg,
                click: settle(click),
            },
            None => {
                if lparam as u16 as i32 != WM_MOUSEMOVE {
                    debug!(
                        event = "tray_callback_dropped",
                        callback = msg,
                        code = lparam as u16,
                        uid = (lparam >> 16) as u16,
                    );
                }
                return 0;
            }
        }
    } else if msg == adopted.taskbar_created {
        // Upstream's own handling re-registers its icon and fails the thread when refused.
        TrayInput::ShellRestarted
    } else if msg == WM_TIMER as UINT && wparam == RETRY_TIMER {
        TrayInput::RetryDue
    } else if msg == WM_CLOSE as UINT {
        // Upstream would destroy the window, and with it every icon it owns.
        super::notify_close_requested(HiddenWindow::IconReceiver);
        return 0;
    } else {
        if msg == WM_DESTROY as UINT {
            // The shell only deletes icons while their owner window still exists.
            tray::push(TrayInput::Clear);
            tray::drain();
        } else if let Some(why) = rescale_reason(msg) {
            // TaskbarCreated did not arrive on a scale change on Windows 11; these may.
            tray::push(TrayInput::Rescale { why });
            tray::drain();
        }
        // SAFETY: `original` is the procedure this window had before `subclass`, called with
        // the arguments the system passed.
        return unsafe { CallWindowProcW(adopted.original, hwnd, msg, wparam, lparam) };
    };
    tray::push(input);
    tray::drain();
    0
}

#[cfg(test)]
#[path = "receiver_tests.rs"]
mod tests;
