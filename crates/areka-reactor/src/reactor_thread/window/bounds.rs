//! 開いた窓を作業域に収める処理と、窓の小さくできる限りを答える窓の処理。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::mem::{replace, transmute};
use std::ptr::null_mut;

use tracing::{debug, warn};
use windows_reactor::{WindowConstraints, WindowVisuals};

use crate::bindings::{
    CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetClientRect, GetDpiForWindow,
    GetSystemMetricsForDpi, GetWindowRect, HWND, LPARAM, LRESULT, MINMAXINFO,
    MONITOR_DEFAULTTONEAREST, MonitorFromWindow, RECT, SM_CXPADDEDBORDER, SM_CXSIZEFRAME,
    SWP_NOACTIVATE, SetWindowLongPtrW, SetWindowPos, UINT, WM_CLOSE, WM_GETMINMAXINFO,
    WM_NCDESTROY, WNDPROC, WPARAM,
};
use crate::reactor_thread::metrics::{fit_to_work_area, minimum_size, minimum_track};
use crate::reactor_thread::receiver::work_area_of;
use crate::reactor_thread::tray_picture::monitor_dpi;

#[derive(Clone, Copy)]
struct Kept {
    kind: &'static str,
    /// 拡大率 100% の画素での、中身の最小の大きさ。
    minimum: (f64, f64),
    original: WNDPROC,
    answer_failed: bool,
    closing: bool,
}

thread_local! {
    static KEPT: RefCell<BTreeMap<HWND, Kept>> = const { RefCell::new(BTreeMap::new()) };
}

// A panic in the window procedure ends the process, so a table that is gone or in use is `None`.
fn with_kept<R>(f: impl FnOnce(&mut BTreeMap<HWND, Kept>) -> R) -> Option<R> {
    KEPT.try_with(|kept| kept.try_borrow_mut().ok().map(|mut kept| f(&mut kept)))
        .ok()
        .flatten()
}

fn refused(call: &str) -> String {
    format!("{call}: {}", windows_core::Error::from_thread())
}

/// 開いた窓を、画面の作業域に収まらないときだけ 1 回直し、最小の大きさを答える。
pub(super) fn fit(hwnd: HWND, base: (f64, f64)) -> Result<(f64, f64), String> {
    // SAFETY: MonitorFromWindow only reads the window; a gone window gives some monitor.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST as u32) };
    let work = work_area_of(monitor).ok_or_else(|| refused("GetMonitorInfoW"))?;
    let dpi = monitor_dpi(monitor).ok_or("GetDpiForMonitor failed")?;
    let mut window = RECT::default();
    // SAFETY: `window` is writable; a gone window only makes the call fail.
    if !unsafe { GetWindowRect(hwnd, &mut window) }.as_bool() {
        return Err(refused("GetWindowRect"));
    }
    if let Some(fitted) = fit_to_work_area(window, work) {
        // SAFETY: every argument is a plain value; a gone window only makes the call fail.
        let moved = unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                fitted.left,
                fitted.top,
                fitted.right - fitted.left,
                fitted.bottom - fitted.top,
                SWP_NOACTIVATE as u32,
            )
        };
        if !moved.as_bool() {
            return Err(refused("SetWindowPos"));
        }
    }
    let mut client = RECT::default();
    // SAFETY: `client` is writable; a gone window only makes the call fail.
    if !unsafe { GetClientRect(hwnd, &mut client) }.as_bool() {
        return Err(refused("GetClientRect"));
    }
    if client.right <= 0 || client.bottom <= 0 {
        return Err("the client area is empty".to_string());
    }
    Ok(minimum_size(base, (client.right, client.bottom), dpi))
}

/// この窓の最小の大きさを areka が答えるようにする。できなければ記録を残し、上流に渡す最小を返す。
pub(super) fn keep_minimum(
    kind: &'static str,
    hwnd: HWND,
    minimum: (f64, f64),
) -> Option<(f64, f64)> {
    // SAFETY: `minimum_proc` is a window procedure that lives as long as the process; a gone
    // window only makes the call fail.
    let previous =
        unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, minimum_proc as *const () as usize as _) }
            as usize;
    if previous == 0 {
        let error = refused("SetWindowLongPtrW");
        warn!(
            event = "reactor_window_minimum_failed",
            kind,
            step = "install",
            error = error.as_str(),
            "[window::bounds::keep_minimum] the minimum size will not follow the scale"
        );
        return Some(minimum);
    }
    KEPT.with_borrow_mut(|kept| {
        // Keeping the same window again must not make `minimum_proc` its own original.
        if previous == minimum_proc as *const () as usize {
            if let Some(kept) = kept.get_mut(&hwnd) {
                kept.minimum = minimum;
            }
            return;
        }
        kept.insert(
            hwnd,
            Kept {
                kind,
                minimum,
                // SAFETY: a non-zero GWLP_WNDPROC value is what CallWindowProcW takes as the
                // previous procedure, and WNDPROC has the size and niche of that value.
                original: unsafe { transmute::<usize, WNDPROC>(previous) },
                answer_failed: false,
                closing: false,
            },
        );
    });
    None
}

/// 控えに在って、まだ閉じ始めていない窓かどうか。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no caller outside the tests yet")
)]
pub(super) fn is_open(hwnd: HWND) -> bool {
    with_kept(|kept| kept.get(&hwnd).is_some_and(|kept| !kept.closing)) == Some(true)
}

/// 窓に渡す大きさ。
pub(super) fn window_visuals(client: (f64, f64), minimum: Option<(f64, f64)>) -> WindowVisuals {
    let visuals = WindowVisuals::new().client_size(client.0, client.1);
    match minimum {
        Some((width, height)) => visuals.constraints(WindowConstraints {
            min_width: Some(width),
            min_height: Some(height),
            ..Default::default()
        }),
        None => visuals,
    }
}

fn current_track(hwnd: HWND, minimum: (f64, f64)) -> Result<(i32, i32), String> {
    // SAFETY: GetDpiForWindow only reads the window; a gone window gives 0.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        return Err(refused("GetDpiForWindow"));
    }
    // The window and client rectangles still belong to the old scale while the scale changes, so
    // their difference would count too much frame.
    // SAFETY: both calls only read a system value.
    let border = unsafe {
        GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    };
    // SAFETY: MonitorFromWindow only reads the window; a gone window gives some monitor.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST as u32) };
    let work = work_area_of(monitor).ok_or_else(|| refused("GetMonitorInfoW"))?;
    let work = (work.right - work.left, work.bottom - work.top);
    Ok(minimum_track(minimum, dpi, border, work))
}

unsafe extern "system" fn minimum_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let released = msg == WM_NCDESTROY as UINT;
    // Copied out, because the original procedure may re-enter this one.
    let kept = with_kept(|kept| {
        if released {
            kept.remove(&hwnd)
        } else {
            // Marked before the original procedure, which is what tells that the window closed.
            kept.get_mut(&hwnd).map(|kept| {
                kept.closing |= msg == WM_CLOSE as UINT;
                *kept
            })
        }
    });
    let Some(kept) = kept.flatten() else {
        // SAFETY: the arguments are the ones the system passed to this window procedure.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    if released {
        debug!(
            event = "reactor_window_minimum_released",
            kind = kept.kind,
            "[window::bounds::minimum_proc] the window is gone"
        );
    }
    // SAFETY: `original` is the procedure this window had before `keep_minimum`, called with the
    // arguments the system passed.
    let result = unsafe { CallWindowProcW(kept.original, hwnd, msg, wparam, lparam) };
    if msg == WM_GETMINMAXINFO as UINT {
        match current_track(hwnd, kept.minimum) {
            Ok((x, y)) => {
                // SAFETY: the `lparam` of WM_GETMINMAXINFO is null or a MINMAXINFO that is
                // writable, and not otherwise used, until this procedure returns.
                if let Some(info) = unsafe { (lparam as *mut MINMAXINFO).as_mut() } {
                    // The larger of the two would keep a size left over from another scale.
                    info.ptMinTrackSize.x = x;
                    info.ptMinTrackSize.y = y;
                }
            }
            Err(reason) => {
                let first = with_kept(|kept| {
                    kept.get_mut(&hwnd)
                        .is_some_and(|kept| !replace(&mut kept.answer_failed, true))
                });
                if first == Some(true) {
                    warn!(
                        event = "reactor_window_minimum_failed",
                        kind = kept.kind,
                        step = "answer",
                        error = reason.as_str(),
                        "[window::bounds::minimum_proc] the window may get smaller than its minimum"
                    );
                }
            }
        }
    }
    result
}

#[cfg(test)]
#[path = "bounds_tests.rs"]
mod tests;
