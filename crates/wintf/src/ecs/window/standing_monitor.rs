//! 余白のある窓の属するモニタと DPI を、OS の窓の矩形でなく立つ矩形で決める読み。

use crate::bindings::{HMONITOR, HWND, MONITOR_DEFAULTTONEAREST};

use super::dpi::DPI;
use super::window_handle::WindowHandle;
use super::window_insets::standing_rect;

#[cfg(test)]
#[path = "standing_monitor_test_support.rs"]
pub(crate) mod fake_desktop;
#[cfg(test)]
use fake_desktop as answers;
#[cfg(not(test))]
use os as answers;

/// 窓の属するモニタ。余白のある窓は立つ矩形で、ほかの窓は OS の窓の矩形で選ぶ。
/// `default_to` は `MONITOR_DEFAULTTO*`。
pub(crate) fn monitor_of(hwnd: HWND, default_to: u32) -> HMONITOR {
    match standing_rect(WindowHandle::new(hwnd)) {
        Some(standing) => answers::monitor_from_rect(standing, default_to),
        None => answers::monitor_from_window(hwnd, default_to),
    }
}

/// 立つ矩形のモニタが OS の選ぶモニタと違うときの、立つ矩形のモニタの DPI。
///
/// 同じとき・余白の無い窓・読めないときは `None`（知らせの値を使う）。設定で倍率を変えた直後は
/// モニタの DPI の読みが古い値を返しうるので、同じモニタでは引かない。
pub(crate) fn standing_dpi(hwnd: HWND) -> Option<DPI> {
    let monitor = standing_monitor(hwnd)?;
    if monitor == os_monitor(hwnd) {
        return None;
    }
    monitor_dpi(monitor)
}

/// 位置の知らせの時点で、余白のある窓が持つべき DPI。余白の無い窓・読めないときは `None`。
///
/// OS は位置の知らせの後で窓の DPI を替え、`WM_DPICHANGED` を送る。設定で倍率を変えた直後は、
/// モニタの DPI の読みの方が古いことがある。同じモニタなのに 2 つの値が違えばどちらかが古く、
/// 書くと倍率が行って戻るので、`None` を返して `WM_DPICHANGED` に任せる。
pub(crate) fn dpi_after_move(hwnd: HWND) -> Option<DPI> {
    let monitor = standing_monitor(hwnd)?;
    let dpi = monitor_dpi(monitor)?;
    let settled = monitor != os_monitor(hwnd) || answers::window_dpi(hwnd) == u32::from(dpi.dpi_x);
    settled.then_some(dpi)
}

fn standing_monitor(hwnd: HWND) -> Option<HMONITOR> {
    let standing = standing_rect(WindowHandle::new(hwnd))?;
    Some(answers::monitor_from_rect(
        standing,
        MONITOR_DEFAULTTONEAREST as u32,
    ))
}

fn os_monitor(hwnd: HWND) -> HMONITOR {
    answers::monitor_from_window(hwnd, MONITOR_DEFAULTTONEAREST as u32)
}

fn monitor_dpi(monitor: HMONITOR) -> Option<DPI> {
    answers::monitor_dpi(monitor).map(|dpi| DPI::from_dpi(dpi as u16, dpi as u16))
}

/// OS への問い合わせ。
mod os {
    use tracing::debug;

    use crate::bindings::{
        GetDpiForMonitor, GetDpiForWindow, HMONITOR, HWND, MDT_EFFECTIVE_DPI, MonitorFromRect,
        MonitorFromWindow,
    };
    use crate::ecs::types::{RectI, to_rect};

    pub(super) fn monitor_from_window(hwnd: HWND, default_to: u32) -> HMONITOR {
        // SAFETY: Win32 境界。窓の取っ手を読むだけで、無効な取っ手には `default_to` のとおりの画面か NULL を返す。
        unsafe { MonitorFromWindow(hwnd, default_to) }
    }

    pub(super) fn monitor_from_rect(rect: RectI, default_to: u32) -> HMONITOR {
        // SAFETY: Win32 境界。呼び出しの間生きているスタックの矩形を読ませるだけ。
        unsafe { MonitorFromRect(&to_rect(rect), default_to) }
    }

    pub(super) fn window_dpi(hwnd: HWND) -> u32 {
        // SAFETY: Win32 境界。窓の DPI を読むだけで、無効な取っ手には 0 が返る。
        unsafe { GetDpiForWindow(hwnd) }
    }

    pub(super) fn monitor_dpi(monitor: HMONITOR) -> Option<u32> {
        let (mut x, mut y) = (0, 0);
        // SAFETY: Win32 境界。スタックの 2 つの値へ書かせるだけで、無効なモニタには失敗が返る。
        match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.ok() {
            Ok(()) => Some(x),
            Err(error) => {
                debug!(?monitor, %error, "[standing_monitor] GetDpiForMonitor failed");
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "standing_monitor_tests.rs"]
mod tests;
