//! 窓のある画面の Advanced Color の変化（SDR の白の明るさを含む）の通知を WinRT の表示の情報から受ける。

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::Once;

use tracing::{info, warn};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Display::DisplayInformation;
use windows::System::DispatcherQueue;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::Win32::System::WinRT::DQTAT_COM_NONE;
use windows_core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, interface};

/// `GetForWindow` が入った Windows 11 の build。
const FIRST_BUILD_WITH_INTEROP: u32 = 22621;

// windows 0.62 には型が無い（windows.graphics.display.interop.h）。`#[interface]` は IInspectable を
// 親に取れないので、IUnknown の後に IInspectable の 3 つの枠を並べる。
#[interface("7449121C-382B-4705-8DA7-A795BA482013")]
unsafe trait IDisplayInformationStaticsInterop: IUnknown {
    fn GetIids(&self, count: *mut u32, iids: *mut *mut GUID) -> HRESULT;
    fn GetRuntimeClassName(&self, name: *mut *mut c_void) -> HRESULT;
    fn GetTrustLevel(&self, level: *mut i32) -> HRESULT;
    fn GetForWindow(&self, window: HWND, riid: *const GUID, result: *mut *mut c_void) -> HRESULT;
    fn GetForMonitor(
        &self,
        monitor: HMONITOR,
        riid: *const GUID,
        result: *mut *mut c_void,
    ) -> HRESULT;
}

/// 窓の Advanced Color の変化の通知の購読。落とすと購読を外す。
pub struct AdvancedColorWatch {
    info: DisplayInformation,
    token: i64,
}

impl Drop for AdvancedColorWatch {
    fn drop(&mut self) {
        if let Err(e) = self.info.RemoveAdvancedColorInfoChanged(self.token) {
            warn!(error = ?e, "[display_info] Advanced Color の通知の購読を外せない");
        }
    }
}

/// 窓の画面の Advanced Color の変化を受けたら `notify` を呼ぶ購読を作る。
///
/// 22621 より古い Windows では作らず `None`（その旨を `info!` で 1 回残す）。購読に失敗したら
/// `warn!` を残して `None`（呼び手は窓のメッセージの通知だけで読み直す）。
pub fn watch_advanced_color(
    hwnd: HWND,
    notify: impl Fn() + Send + 'static,
) -> Option<AdvancedColorWatch> {
    if os_build().is_some_and(|b| b < FIRST_BUILD_WITH_INTEROP) {
        static OLD_OS: Once = Once::new();
        OLD_OS.call_once(|| {
            info!(
                "[display_info] Windows 11 22621 より古いので、出口の明るさは窓のメッセージの通知だけで読み直す"
            );
        });
        return None;
    }
    match subscribe(hwnd, notify) {
        Ok(watch) => Some(watch),
        Err(e) => {
            warn!(
                hwnd = ?hwnd,
                error = ?e,
                "[display_info] Advanced Color の通知を購読できない。窓のメッセージの通知だけで読み直す"
            );
            None
        }
    }
}

fn subscribe(
    hwnd: HWND,
    notify: impl Fn() + Send + 'static,
) -> windows_core::Result<AdvancedColorWatch> {
    ensure_dispatcher_queue()?;
    let interop: IDisplayInformationStaticsInterop =
        windows_core::factory::<DisplayInformation, IDisplayInformationStaticsInterop>()?;
    let mut raw = std::ptr::null_mut();
    // SAFETY: riid は DisplayInformation の IID を指し、成功なら raw はその参照を 1 つ持つ。
    unsafe { interop.GetForWindow(hwnd, &DisplayInformation::IID, &mut raw) }.ok()?;
    // SAFETY: 上の呼び出しが成功し、raw は DisplayInformation の所有する参照。
    let info = unsafe { DisplayInformation::from_raw(raw) };
    let token = info.AdvancedColorInfoChanged(&TypedEventHandler::new(move |_, _| {
        notify();
        Ok(())
    }))?;
    Ok(AdvancedColorWatch { info, token })
}

/// 通知を受けるスレッドに DispatcherQueue が無ければ作る（無いと購読が E_NOTIMPL で断られる）。
fn ensure_dispatcher_queue() -> windows_core::Result<()> {
    if DispatcherQueue::GetForCurrentThread().is_ok() {
        return Ok(());
    }
    let controller = crate::com::wuc::create_dispatcher_queue_controller(DQTAT_COM_NONE)?;
    // 先に窓ができると WUC の Compositor もこのキューを使う。窓ごとの購読が外れても、Compositor
    // より先にキューが止まらないよう、スレッドの寿命まで持ち続ける。
    std::mem::forget(controller);
    Ok(())
}

/// 互換の偽りを受けない OS の build 番号。読めなければ `None`。
fn os_build() -> Option<u32> {
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
    }
    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: dwOSVersionInfoSize が v の大きさを示し、v は呼び出しの間生きている。
    (unsafe { RtlGetVersion(&mut v) } == 0).then_some(v.dwBuildNumber)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_build_is_read() {
        assert!(os_build().is_some_and(|b| b > 0));
    }

    // 届いた通知で `notify` が呼ばれることは実機の画面の操作でしか起こせない。ここでは購読が
    // 付いて外れるまでを見る。
    #[test]
    fn real_window_is_watched_on_new_windows() {
        use windows::Win32::UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WS_POPUP};
        if os_build().is_some_and(|b| b < FIRST_BUILD_WITH_INTEROP) {
            return;
        }
        std::thread::spawn(|| {
            crate::api::with_test_window(WINDOW_EX_STYLE(0), WS_POPUP, None, |hwnd| {
                let watch = subscribe(hwnd, || {});
                assert!(watch.is_ok(), "{:?}", watch.err());
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn invalid_window_is_not_watched() {
        assert!(watch_advanced_color(HWND(std::ptr::null_mut()), || {}).is_none());
    }
}
