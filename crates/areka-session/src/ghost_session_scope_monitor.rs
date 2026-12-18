//! 窓が居るモニターの読み手。

use std::sync::Arc;

use super::ghost_session_scope_rect::ScreenRect;

/// 窓が居るモニターの 1 回の読み（矩形・作業領域・主の画面か・色の深さ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorReading {
    pub rect: ScreenRect,
    pub work: ScreenRect,
    pub primary: bool,
    /// 色の深さだけ読めなかったときは `None`。
    pub bpp: Option<u32>,
}

/// 窓の矩形からモニターの値を 1 回で読む関数。`None` はモニターを読めない。
pub(crate) type MonitorOfRectFn = Arc<dyn Fn(ScreenRect) -> Option<MonitorReading> + Send + Sync>;

/// 窓の矩形から、その窓が居るモニターの今の値を 1 回で読む（本物・読み手の既定の読み）。
///
/// 呼ぶ間だけスレッドの DPI の扱いをモニタごとの v2 にして物理の画素で読む。窓へメッセージは送らない。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.scope_28ID_29.currentmonitor.rect:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.scope_28ID_29.currentmonitor.work:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.scope_28ID_29.currentmonitor.primary:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.scope_28ID_29.currentmonitor.bpp:1
pub(crate) fn os_monitor_of_rect(rect: ScreenRect) -> Option<MonitorReading> {
    use crate::bindings::{
        DEVMODEW, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, ENUM_CURRENT_SETTINGS,
        EnumDisplaySettingsW, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW,
        MONITORINFOF_PRIMARY, MonitorFromRect, RECT, SetThreadDpiAwarenessContext,
    };

    let r = RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    let mut info = MONITORINFOEXW::default();
    info.base.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        dmDriverExtra: 0,
        ..Default::default()
    };
    // SAFETY: Win32 境界。`r`・`info`・`mode` はこの関数の局所変数で呼ぶ間生きており、`info.base` の `cbSize` は
    // `MONITORINFOEXW` の大きさ、`mode.dmSize` は `DEVMODEW` の大きさで、OS はその範囲にだけ書く。`szDevice` は
    // OS が NUL で終えた文字列。呼んだスレッドの DPI の扱いは読み終えたら前の値へ戻す。
    let (read, bpp_read) = unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let monitor = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST as u32);
        let read = !monitor.is_null() && GetMonitorInfoW(monitor, &mut info.base).as_bool();
        let bpp_read = read
            && EnumDisplaySettingsW(
                windows_core::PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut mode,
            )
            .as_bool();
        if previous.is_null() {
            tracing::debug!(
                event = "scope_monitor_dpi_context_unchanged",
                "DPI の扱いを変えられなかった（今の扱いのまま読んだ）"
            );
        } else {
            SetThreadDpiAwarenessContext(previous);
        }
        (read, bpp_read)
    };
    if !read {
        return None;
    }
    let screen = |r: RECT| ScreenRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    };
    Some(MonitorReading {
        rect: screen(info.base.rcMonitor),
        work: screen(info.base.rcWork),
        primary: info.base.dwFlags & MONITORINFOF_PRIMARY as u32 != 0,
        bpp: (bpp_read && mode.dmBitsPerPel > 0).then_some(mode.dmBitsPerPel),
    })
}

#[cfg(test)]
#[path = "ghost_session_scope_monitor_tests.rs"]
mod tests;
