//! XAML の土台の窓。

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::{info, warn};
use windows_core::{Interface, PCWSTR, w};

use crate::api::{PopupBounds, ScreenPoint};
use crate::bindings::{
    ContentSizePolicy, CreateWindowExW, DefWindowProcW, DesktopWindowXamlSource, DestroyWindow,
    ERROR_FILE_NOT_FOUND, ElementTheme, EnumWindows, GetCurrentThreadId, GetModuleHandleW,
    GetWindowThreadProcessId, Grid, HINSTANCE, HKEY_CURRENT_USER, HWND, HWND_TOPMOST,
    HorizontalAlignment, IDesktopWindowXamlSource2, IFrameworkElement, IPanel, IsWindowVisible,
    LPARAM, LRESULT, LSTATUS, LWA_ALPHA, PostMessageW, RRF_RT_REG_DWORD, RegGetValueW,
    RegisterClassExW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SetLayeredWindowAttributes,
    SetWindowPos, ShowWindow, UINT, UnregisterClassW, VerticalAlignment, WM_CLOSE, WNDCLASSEXW,
    WPARAM, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP, WindowId,
};

const CLASS_NAME: PCWSTR = w!("areka-reactor-host");
const HOST_SIZE: i32 = 2;

/// 部品を載せる見えない窓と、その上の XAML の源・基準の要素。
pub(super) struct XamlHost {
    // Field order is the drop order: the XAML source must go before the window it is sited in.
    _loaded: windows_core::EventRevoker,
    source: DesktopWindowXamlSource,
    anchor: Grid,
    window: HostWindow,
}

impl XamlHost {
    /// 窓と XAML の源を作る。基準の要素が読み込まれたら `on_ready` を 1 回だけ呼ぶ。
    ///
    /// イベントの受け手は `Send + Sync` を求めるので、`on_ready` は何も抱えない関数に限る。
    pub(super) fn create(on_ready: fn()) -> windows_core::Result<Self> {
        let window = HostWindow::create()?;

        let root = Grid::new()?;
        let anchor = Grid::new()?;
        let anchor_element = anchor.cast::<IFrameworkElement>()?;
        anchor_element.SetWidth(1.0)?;
        anchor_element.SetHeight(1.0)?;
        anchor_element.SetHorizontalAlignment(HorizontalAlignment::Left)?;
        anchor_element.SetVerticalAlignment(VerticalAlignment::Top)?;
        root.cast::<IPanel>()?.Children()?.Append(&anchor)?;

        let source = DesktopWindowXamlSource::new()?;
        source.Initialize(WindowId {
            value: window.hwnd as u64,
        })?;
        source
            .cast::<IDesktopWindowXamlSource2>()?
            .SetShouldConstrainPopupsToWorkArea(false)?;
        source.SetContent(&root)?;
        source
            .SiteBridge()?
            .SetResizePolicy(ContentSizePolicy::ResizeContentToParentWindow)?;

        let fired = AtomicBool::new(false);
        let loaded = anchor_element.Loaded(move |_, _| {
            if !fired.swap(true, Ordering::Relaxed) {
                on_ready();
            }
        })?;

        Ok(Self {
            _loaded: loaded,
            source,
            anchor,
            window,
        })
    }

    /// 部品を出す基準の要素。
    pub(super) fn anchor(&self) -> &Grid {
        &self.anchor
    }

    /// 土台の窓のハンドル。
    pub(super) fn hwnd(&self) -> HWND {
        self.window.hwnd
    }

    /// ポップアップを収める範囲を当てる（作業域なら収める・画面全体なら収めない）。
    pub(super) fn set_popup_bounds(&self, bounds: PopupBounds) -> windows_core::Result<()> {
        self.source
            .cast::<IDesktopWindowXamlSource2>()?
            .SetShouldConstrainPopupsToWorkArea(bounds == PopupBounds::WorkArea)
    }

    /// Windows の既定のアプリモードを読み、基準の要素の色を当てる。読めなければ既定の色で進める。
    pub(super) fn apply_app_theme(&self) {
        let theme = theme_from_registry();
        let applied = self
            .anchor
            .cast::<IFrameworkElement>()
            .and_then(|element| element.SetRequestedTheme(theme));
        if let Err(e) = applied {
            warn!(theme = ?theme, error = %e, "[host::XamlHost] SetRequestedTheme failed");
        }
    }

    /// 土台の窓を前面を取らずに画面の座標へ動かす。
    pub(super) fn move_to(&self, at: ScreenPoint) -> windows_core::Result<()> {
        // SAFETY: `hwnd` is the live window owned by `self.window` on this thread.
        unsafe {
            SetWindowPos(
                self.window.hwnd,
                HWND_TOPMOST,
                at.x,
                at.y,
                0,
                0,
                (SWP_NOACTIVATE | SWP_NOSIZE) as u32,
            )
        }
        .ok()
    }
}

/// 既定のアプリモード（`AppsUseLightTheme`）の読みの答えを色に直す。
pub(super) fn theme_from(status: LSTATUS, value: u32) -> ElementTheme {
    match (status, value) {
        (0, 0) => ElementTheme::Dark,
        (0, _) => ElementTheme::Light,
        _ => ElementTheme::Default,
    }
}

fn theme_from_registry() -> ElementTheme {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` and `size` are live locals; RRF_RT_REG_DWORD limits the write to 4 bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD as u32,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    if status != 0 && status != ERROR_FILE_NOT_FOUND {
        warn!(
            event = "reactor_theme_unreadable",
            error = %windows_core::Error::from(windows_core::WIN32_ERROR(status as u32)),
        );
    }
    theme_from(status, value)
}

struct HostWindow {
    hwnd: HWND,
    instance: HINSTANCE,
}

impl HostWindow {
    fn create() -> windows_core::Result<Self> {
        // SAFETY: a null name asks for the module of the running executable.
        let instance = unsafe { GetModuleHandleW(PCWSTR::null()) };
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_window_proc),
            hInstance: instance,
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        // SAFETY: `class` is fully initialised with the right cbSize and a static class name.
        if unsafe { RegisterClassExW(&class) } == 0 {
            return Err(windows_core::Error::from_thread());
        }
        // SAFETY: the class was just registered for `instance`; every other pointer is null,
        // so the window has no owner, no parent and no menu.
        let hwnd = unsafe {
            CreateWindowExW(
                (WS_EX_LAYERED
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST) as u32,
                CLASS_NAME,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                HOST_SIZE,
                HOST_SIZE,
                null_mut(),
                null_mut(),
                instance,
                null_mut(),
            )
        };
        let window = Self { hwnd, instance };
        if hwnd.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        // SAFETY: `hwnd` is the layered window just created on this thread.
        unsafe { SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA as u32) }.ok()?;
        // SAFETY: same live window; the return value is the previous visibility, not an error.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Ok(window)
    }
}

// An outside WM_CLOSE (taskkill without /F, Restart Manager) must not destroy the XAML island
// under a running reactor: only the reactor's stop decides this window's lifetime. taskkill posts
// to one window of the process, and opening a menu raises this one above the app's windows, so
// the request is passed on to the app's own window instead of being dropped.
unsafe extern "system" fn host_window_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CLOSE as UINT {
        forward_close(hwnd);
        return 0;
    }
    // SAFETY: the arguments are the ones the system passed to this window procedure.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// 外からの閉じる知らせを、このプロセスの reactor の外の見えている最上位の窓へ回す。
fn forward_close(host: HWND) {
    struct Collect {
        pid: u32,
        windows: Vec<TopWindow>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> windows_core::BOOL {
        // SAFETY: `lparam` is the `Collect` borrowed by `forward_close` for the whole enumeration.
        let collect = unsafe { &mut *(lparam as *mut Collect) };
        let mut pid = 0u32;
        // SAFETY: `hwnd` is a live window handed over by EnumWindows; `pid` is a local out-parameter.
        let tid = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == collect.pid {
            collect.windows.push(TopWindow {
                hwnd,
                tid,
                // SAFETY: same live window; the call only reads its style.
                visible: unsafe { IsWindowVisible(hwnd) }.as_bool(),
            });
        }
        true.into()
    }
    let mut collect = Collect {
        pid: 0,
        windows: Vec::new(),
    };
    // SAFETY: `host` is this thread's live host window; `collect.pid` is a local out-parameter.
    unsafe { GetWindowThreadProcessId(host, &mut collect.pid) };
    // SAFETY: `visit` only touches `collect` through `lparam`, which outlives this synchronous call.
    let _ = unsafe { EnumWindows(Some(visit), &mut collect as *mut Collect as LPARAM) };
    // SAFETY: GetCurrentThreadId takes no arguments.
    let reactor_tid = unsafe { GetCurrentThreadId() };
    let Some(target) = close_target(reactor_tid, &collect.windows) else {
        warn!(
            event = "reactor_close_not_forwarded",
            "[host::forward_close] no window of the app to pass the close request to"
        );
        return;
    };
    // SAFETY: `target` was a live window of this process just now; a window gone since only
    // makes the post fail.
    if unsafe { PostMessageW(target, WM_CLOSE as UINT, 0, 0) }.as_bool() {
        info!(
            event = "reactor_close_forwarded",
            target = target as usize,
            "[host::forward_close] passed the close request to the app's window"
        );
    } else {
        warn!(
            event = "reactor_close_not_forwarded",
            error = %windows_core::Error::from_thread(),
            "[host::forward_close] PostMessageW failed"
        );
    }
}

/// 列挙した最上位の窓 1 つ（Z の順の上から）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TopWindow {
    hwnd: HWND,
    tid: u32,
    visible: bool,
}

/// 閉じる知らせを回す先＝reactor のスレッドの外で、見えている一番上の窓。
fn close_target(reactor_tid: u32, windows: &[TopWindow]) -> Option<HWND> {
    windows
        .iter()
        .find(|w| w.tid != reactor_tid && w.visible)
        .map(|w| w.hwnd)
}

impl Drop for HostWindow {
    fn drop(&mut self) {
        if !self.hwnd.is_null() {
            // SAFETY: `hwnd` was created by this thread in `create` and is destroyed once.
            if !unsafe { DestroyWindow(self.hwnd) }.as_bool() {
                warn!(error = %windows_core::Error::from_thread(), "[host::HostWindow] DestroyWindow failed");
            }
        }
        // SAFETY: the class was registered for `instance` in `create` and its only window is gone.
        if !unsafe { UnregisterClassW(CLASS_NAME, self.instance) }.as_bool() {
            warn!(error = %windows_core::Error::from_thread(), "[host::HostWindow] UnregisterClassW failed");
        }
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
