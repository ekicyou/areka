//! モニタと窓の DPI の答えを、画面の構成の要らない値へ差し替える口。置かない間は OS へ尋ねる。

use std::cell::RefCell;

use crate::bindings::{HMONITOR, HWND, MONITOR_DEFAULTTONULL};
use crate::ecs::types::RectI;
use crate::ecs::window::read_back_window_rect;

use super::os;

pub(crate) struct FakeMonitor {
    /// `HMONITOR` の値（0 でないこと）。
    pub handle: usize,
    pub bounds: RectI,
    /// `None` は読めないモニタ。
    pub dpi: Option<u32>,
}

/// 偽の画面の並びと、そこでの窓 1 枚の DPI。
pub(crate) struct FakeDesktop {
    pub monitors: Vec<FakeMonitor>,
    /// OS が窓の DPI を決めた画面。
    pub window_on: usize,
    /// `GetDpiForWindow` の答え。
    pub window_dpi: u32,
}

thread_local! {
    static DESKTOP: RefCell<Option<FakeDesktop>> = const { RefCell::new(None) };
}

/// このスレッドの答えを差し替える。`None` で OS へ戻す。
pub(crate) fn set(desktop: Option<FakeDesktop>) {
    DESKTOP.replace(desktop);
}

/// 置いた画面の並びを変える。
pub(crate) fn change(f: impl FnOnce(&mut FakeDesktop)) {
    DESKTOP.with_borrow_mut(|desktop| f(desktop.as_mut().expect("偽の画面を置いていない")));
}

/// 窓の DPI を決めた画面と、窓の DPI。
pub(crate) fn window_state() -> (usize, u32) {
    answer(|desktop| (desktop.window_on, desktop.window_dpi)).expect("偽の画面を置いていない")
}

/// 窓の載る画面が変わっていれば、窓の DPI を替えてその値を返す。
///
/// OS は、書き込みの内側で `WM_WINDOWPOSCHANGED` を送った後に窓の DPI を替え、`WM_DPICHANGED` を送る。
pub(crate) fn switch_window_dpi(hwnd: HWND) -> Option<u32> {
    let rect = read_back_window_rect(hwnd)?;
    DESKTOP.with_borrow_mut(|desktop| {
        let desktop = desktop.as_mut()?;
        let now = desktop.pick(rect, MONITOR_DEFAULTTONULL as u32);
        let monitor = desktop.monitors.iter().find(|m| m.handle == now)?;
        if now == desktop.window_on {
            return None;
        }
        let dpi = monitor.dpi.unwrap_or(desktop.window_dpi);
        let changed = desktop.window_dpi != dpi;
        desktop.window_on = now;
        desktop.window_dpi = dpi;
        changed.then_some(dpi)
    })
}

impl FakeDesktop {
    /// 重なる面積の最も大きい画面。どれにも重ならなければ、`default_to` のとおり 0 か初めの画面。
    fn pick(&self, rect: RectI, default_to: u32) -> usize {
        let overlap = |b: &RectI| {
            let width = rect.right.min(b.right) - rect.left.max(b.left);
            let height = rect.bottom.min(b.bottom) - rect.top.max(b.top);
            i64::from(width.max(0)) * i64::from(height.max(0))
        };
        let best = self.monitors.iter().max_by_key(|m| overlap(&m.bounds));
        match best {
            Some(m) if overlap(&m.bounds) > 0 => m.handle,
            _ if default_to == MONITOR_DEFAULTTONULL as u32 => 0,
            _ => self.monitors[0].handle,
        }
    }
}

fn answer<R>(f: impl FnOnce(&FakeDesktop) -> R) -> Option<R> {
    DESKTOP.with_borrow(|desktop| desktop.as_ref().map(f))
}

pub(super) fn monitor_from_window(hwnd: HWND, default_to: u32) -> HMONITOR {
    let rect = read_back_window_rect(hwnd).unwrap_or_default();
    monitor_from(rect, default_to).unwrap_or_else(|| os::monitor_from_window(hwnd, default_to))
}

pub(super) fn monitor_from_rect(rect: RectI, default_to: u32) -> HMONITOR {
    monitor_from(rect, default_to).unwrap_or_else(|| os::monitor_from_rect(rect, default_to))
}

fn monitor_from(rect: RectI, default_to: u32) -> Option<HMONITOR> {
    answer(|desktop| desktop.pick(rect, default_to) as HMONITOR)
}

pub(super) fn window_dpi(hwnd: HWND) -> u32 {
    answer(|desktop| desktop.window_dpi).unwrap_or_else(|| os::window_dpi(hwnd))
}

pub(super) fn monitor_dpi(monitor: HMONITOR) -> Option<u32> {
    answer(|desktop| {
        let found = desktop
            .monitors
            .iter()
            .find(|m| m.handle == monitor as usize);
        found.and_then(|m| m.dpi)
    })
    .unwrap_or_else(|| os::monitor_dpi(monitor))
}
