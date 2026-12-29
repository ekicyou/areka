//! 窓が居るモニターの読み手。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use areka_sylphya::{PropPath, PullShape, PullSource, SylphyaReader};
use bevy_ecs::prelude::*;

use super::ghost_session_scope_rect::{
    ScopeSelector, ScopeWindowTable, ScreenRect, WindowRectFn, rect_text, scope_selector,
};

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

/// テスト用のモニターの読みの差し替え口（本番は入れない＝本物の `os_monitor_of_rect`）。
#[cfg(any(test, feature = "test-support"))]
#[derive(Resource, Clone)]
pub struct ScopeMonitorReadSeam(pub MonitorOfRectFn);

/// 4 つの名前の読み手を登録する（`ghost_session_scope_rect::wire_reader` から・同期）。
#[cfg_attr(not(any(test, feature = "test-support")), allow(unused_variables))]
pub(crate) fn wire(
    world: &World,
    reader: &SylphyaReader,
    table: &Arc<RwLock<ScopeWindowTable>>,
    read_rect: &WindowRectFn,
) {
    let read_monitor: MonitorOfRectFn = Arc::new(os_monitor_of_rect);
    #[cfg(any(test, feature = "test-support"))]
    let read_monitor = world
        .get_resource::<ScopeMonitorReadSeam>()
        .map_or(read_monitor, |seam| seam.0.clone());
    for (part, pattern) in [
        (
            MonitorPart::Rect,
            "currentghost.scope(*).currentmonitor.rect",
        ),
        (
            MonitorPart::Work,
            "currentghost.scope(*).currentmonitor.work",
        ),
        (
            MonitorPart::Primary,
            "currentghost.scope(*).currentmonitor.primary",
        ),
        (MonitorPart::Bpp, "currentghost.scope(*).currentmonitor.bpp"),
    ] {
        let shape = PullShape::parse(pattern).expect("固定の形は読める");
        let source =
            ScopeMonitorSource::new(part, table.clone(), read_rect.clone(), read_monitor.clone());
        reader.register_pull(shape, Arc::new(source));
    }
}

/// 読み手が答えるモニターの部分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MonitorPart {
    Rect,
    Work,
    Primary,
    Bpp,
}

/// 窓が居るモニターの読み手（部分ごとに 1 つずつ登録する）。
pub(crate) struct ScopeMonitorSource {
    part: MonitorPart,
    table: Arc<RwLock<ScopeWindowTable>>,
    read_rect: WindowRectFn,
    read_monitor: MonitorOfRectFn,
    warned_unreadable: AtomicBool,
    warned_bpp: AtomicBool,
}

impl ScopeMonitorSource {
    pub(crate) fn new(
        part: MonitorPart,
        table: Arc<RwLock<ScopeWindowTable>>,
        read_rect: WindowRectFn,
        read_monitor: MonitorOfRectFn,
    ) -> Self {
        Self {
            part,
            table,
            read_rect,
            read_monitor,
            warned_unreadable: AtomicBool::new(false),
            warned_bpp: AtomicBool::new(false),
        }
    }
}

/// 読み手ごと・失敗の種類ごとに最初の 1 回だけ `true`（以後の同じ失敗は `debug!` に落とす）。
fn first_time(warned: &AtomicBool) -> bool {
    !warned.swap(true, Ordering::Relaxed)
}

impl PullSource for ScopeMonitorSource {
    fn read(&self, path: &PropPath) -> Option<String> {
        let ScopeSelector::Index(scope) = scope_selector(path)? else {
            return None;
        };
        // 表の鍵は窓の印を写す間だけ持つ（OS は鍵の外で呼ぶ）。poison でも中身で続ける。
        let key = {
            let table = self.table.read().unwrap_or_else(|e| e.into_inner());
            table.0.get(&scope).and_then(|keys| keys.character)
        };
        let Some(window) = (self.read_rect)(key?) else {
            tracing::debug!(
                event = "scope_monitor_window_gone",
                scope,
                "窓の矩形を OS から読めなかった"
            );
            return None;
        };
        let Some(monitor) = (self.read_monitor)(window) else {
            let window = rect_text(window);
            if first_time(&self.warned_unreadable) {
                tracing::warn!(
                    event = "scope_monitor_unreadable",
                    scope,
                    window,
                    "窓が居るモニターを OS から読めなかった"
                );
            } else {
                tracing::debug!(
                    event = "scope_monitor_unreadable",
                    scope,
                    window,
                    "窓が居るモニターを OS から読めなかった"
                );
            }
            return None;
        };
        match self.part {
            MonitorPart::Rect => Some(rect_text(monitor.rect)),
            MonitorPart::Work => Some(rect_text(monitor.work)),
            MonitorPart::Primary => Some(if monitor.primary { "1" } else { "0" }.to_string()),
            MonitorPart::Bpp => {
                let bpp = monitor.bpp;
                if bpp.is_none() {
                    if first_time(&self.warned_bpp) {
                        tracing::warn!(
                            event = "scope_monitor_bpp_unreadable",
                            scope,
                            "モニターの色の深さを OS から読めなかった"
                        );
                    } else {
                        tracing::debug!(
                            event = "scope_monitor_bpp_unreadable",
                            scope,
                            "モニターの色の深さを OS から読めなかった"
                        );
                    }
                }
                bpp.map(|b| b.to_string())
            }
        }
    }
}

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
