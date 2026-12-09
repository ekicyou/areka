//! 窓のある画面の Advanced Color の変化（SDR の白の明るさを含む）の通知を WinRT の表示の情報から受ける。

use std::sync::Once;

use tracing::{info, warn};
use windows_core::Interface;

use crate::bindings::{
    DQTAT_COM_NONE, DispatcherQueue, DisplayInformation, HWND, IDisplayInformation5,
    IDisplayInformationStaticsInterop, OSVERSIONINFOW, RtlGetVersion,
};
use crate::ecs::window::WindowHandle;

/// `GetForWindow` が入った Windows 11 の build。
const FIRST_BUILD_WITH_INTEROP: u32 = 22621;

/// 窓の Advanced Color の変化の通知の購読。落とすと購読を外す。
pub struct AdvancedColorWatch {
    info: IDisplayInformation5,
    token: i64,
}

// SAFETY: AdvancedColorWatch は `IDisplayInformation5` と購読の token を持つ。
// 作る: UI スレッド（窓の手続きの `note_window_monitor` が `watch_advanced_color` で作り、`App::keep_output_watch` で
// UI スレッドの World の `App` に入れる）。
// 使う: 欄を読む係は無い（`App` が持ち続けるだけ）。
// 捨てる: UI スレッド（窓の記録を外すときか、UI スレッドの `WinApp` が持つ World と一緒に落ち、Drop が購読を外す）。
// 健全な理由: 欄は作った UI スレッドの外で触られず、購読を外すのも同じスレッドの Drop だけ。
unsafe impl Send for AdvancedColorWatch {}
// SAFETY: 共有の参照 `&AdvancedColorWatch` から欄を読む道が無く、同時の読みが起きない。
unsafe impl Sync for AdvancedColorWatch {}

impl Drop for AdvancedColorWatch {
    fn drop(&mut self) {
        // SAFETY: info は生きた IDisplayInformation5 で、token はその購読で受け取った値。
        let removed = unsafe {
            (self.info.vtable().RemoveAdvancedColorInfoChanged)(self.info.as_raw(), self.token)
        };
        if let Err(e) = removed.ok() {
            warn!(error = ?e, "[display_info] Advanced Color の通知の購読を外せない");
        }
    }
}

/// 窓の画面の Advanced Color の変化を受けたら `notify` を呼ぶ購読を作る。
///
/// 22621 より古い Windows では作らず `None`（その旨を `info!` で 1 回残す）。購読に失敗したら
/// `warn!` を残して `None`（呼び手は窓のメッセージの通知だけで読み直す）。
pub fn watch_advanced_color(
    window: WindowHandle,
    notify: impl Fn() + Send + Sync + 'static,
) -> Option<AdvancedColorWatch> {
    let hwnd = window.hwnd();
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
    notify: impl Fn() + Send + Sync + 'static,
) -> windows_core::Result<AdvancedColorWatch> {
    ensure_dispatcher_queue()?;
    let interop: IDisplayInformationStaticsInterop =
        windows_core::factory::<DisplayInformation, IDisplayInformationStaticsInterop>()?;
    // SAFETY: hwnd は値で渡す窓の取っ手で、取った表示の情報は戻りの Result が持つ。
    let display: DisplayInformation = unsafe { interop.GetForWindow(hwnd) }?;
    let info: IDisplayInformation5 = display.cast()?;
    let token = info
        .AdvancedColorInfoChanged(move |_, _| notify())?
        .into_token();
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
    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: dwOSVersionInfoSize が v の大きさを示し、v は呼び出しの間生きている。
    (unsafe { RtlGetVersion(&mut v) }.0 == 0).then_some(v.dwBuildNumber)
}

#[cfg(test)]
#[path = "display_info_tests.rs"]
mod tests;
