//! 通知領域のアイコン。

use std::fs;
use std::io;
use std::iter::once;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::Duration;

use tracing::{error, warn};
use windows_core::{PCWSTR, w};

use crate::api::{NotifyIconSource, StartFailure};
use crate::bindings::{
    CreateWindowExW, DestroyIcon, DestroyWindow, FindWindowW, GetModuleHandleW, GetSystemMetrics,
    HWND, IMAGE_ICON, LR_LOADFROMFILE, LoadImageW, NIF_STATE, NIM_ADD, NIM_DELETE, NIS_HIDDEN,
    NOTIFYICONDATAW, SM_CXSMICON, SM_CYSMICON, Shell_NotifyIconW, WS_EX_TOOLWINDOW, WS_POPUP,
};

const RETRY_INTERVAL: Duration = Duration::from_millis(100);

/// 通知領域が登録を受け付けることを確かめ、絵を書き出して読めることを確かめる。
///
/// `give_up` は「起動の上限に届いた・止める旗が立った」を答える（登録の試し直しをやめる合図）。
pub(crate) fn prepare(
    source: &NotifyIconSource,
    give_up: &dyn Fn() -> bool,
) -> Result<(), StartFailure> {
    check_area(&mut OsTray { owner: null_mut() }, give_up)?;
    prepare_icon(source)
}

/// 書き出した絵のファイルを消す（消せなくても記録だけ）。
pub(crate) fn discard(source: &NotifyIconSource) {
    match fs::remove_file(&source.ico_path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => warn!(
            path = %source.ico_path.display(),
            error = %e,
            "[notify_icon::discard] could not remove the icon file"
        ),
    }
}

trait TrayPort {
    fn area_exists(&mut self) -> bool;
    /// `Err` は試し直しても変わらない失敗。
    fn try_register_hidden(&mut self) -> Result<bool, String>;
    fn pause(&mut self);
}

fn check_area(port: &mut dyn TrayPort, give_up: &dyn Fn() -> bool) -> Result<(), StartFailure> {
    if !port.area_exists() {
        error!("[notify_icon::check_area] Shell_TrayWnd not found");
        return Err(StartFailure::NotificationAreaMissing);
    }
    let mut attempts: u32 = 0;
    loop {
        attempts += 1;
        match port.try_register_hidden() {
            Ok(true) => return Ok(()),
            Ok(false) if give_up() => {
                error!(
                    attempts,
                    "[notify_icon::check_area] notification area kept refusing registration"
                );
                return Err(StartFailure::NotificationAreaMissing);
            }
            Ok(false) => port.pause(),
            Err(detail) => {
                error!(error = %detail, "[notify_icon::check_area] registration could not be tried");
                return Err(StartFailure::NotificationAreaMissing);
            }
        }
    }
}

fn prepare_icon(source: &NotifyIconSource) -> Result<(), StartFailure> {
    let path = &source.ico_path;
    write_icon(source.ico_bytes, path)
        .map_err(|e| e.to_string())
        .and_then(|()| load_check(path))
        .map_err(|detail| {
            error!(
                event = "reactor_notify_icon_unavailable",
                path = %path.display(),
                error = %detail,
                "[notify_icon::prepare_icon] icon could not be prepared"
            );
            StartFailure::NotifyIconUnavailable
        })
}

fn write_icon(bytes: &[u8], path: &Path) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = temp_name(path);
    fs::write(&temp, bytes)
        .and_then(|()| fs::rename(&temp, path))
        .inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })
}

fn temp_name(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(once(0)).collect()
}

/// 上流の `OwnedIcon::load` と同じ引数で読む。
fn load_check(path: &Path) -> Result<(), String> {
    let path = wide(path);
    // SAFETY: `path` is NUL-terminated and outlives the call; a null module with
    // LR_LOADFROMFILE reads the icon from that file and returns a fresh handle or null.
    let icon = unsafe {
        LoadImageW(
            null_mut(),
            PCWSTR(path.as_ptr()),
            IMAGE_ICON as u32,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_LOADFROMFILE as u32,
        )
    };
    if icon.is_null() {
        return Err(windows_core::Error::from_thread().to_string());
    }
    // SAFETY: `icon` was just loaded without LR_SHARED, so this function owns it and
    // destroys it exactly once.
    if !unsafe { DestroyIcon(icon.cast()) }.as_bool() {
        warn!(error = %windows_core::Error::from_thread(), "[notify_icon::load_check] DestroyIcon failed");
    }
    Ok(())
}

struct OsTray {
    owner: HWND,
}

impl OsTray {
    fn owner(&mut self) -> Result<HWND, String> {
        if self.owner.is_null() {
            // SAFETY: "STATIC" is a system class, all pointer arguments are null or static
            // NUL-terminated strings; the window is never shown and is destroyed in Drop.
            self.owner = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW as u32,
                    w!("STATIC"),
                    PCWSTR::null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    GetModuleHandleW(PCWSTR::null()),
                    null_mut(),
                )
            };
            if self.owner.is_null() {
                return Err(windows_core::Error::from_thread().to_string());
            }
        }
        Ok(self.owner)
    }
}

fn hidden_registration(owner: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: owner,
        uID: 1,
        uFlags: NIF_STATE as u32,
        dwState: NIS_HIDDEN as u32,
        dwStateMask: NIS_HIDDEN as u32,
        ..Default::default()
    }
}

impl TrayPort for OsTray {
    fn area_exists(&mut self) -> bool {
        // SAFETY: both arguments are a static NUL-terminated string or null.
        !unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.is_null()
    }

    fn try_register_hidden(&mut self) -> Result<bool, String> {
        let mut data = hidden_registration(self.owner()?);
        // SAFETY: `data` is a fully initialised NOTIFYICONDATAW with the right cbSize and
        // a live owner window; the shell only reads it during each call.
        let added = unsafe { Shell_NotifyIconW(NIM_ADD as u32, &mut data) }.as_bool();
        if added {
            // SAFETY: same `data` as the accepted NIM_ADD, so this removes that registration.
            if !unsafe { Shell_NotifyIconW(NIM_DELETE as u32, &mut data) }.as_bool() {
                warn!("[notify_icon::try_register_hidden] NIM_DELETE of the probe failed");
            }
        }
        Ok(added)
    }

    fn pause(&mut self) {
        std::thread::sleep(RETRY_INTERVAL);
    }
}

impl Drop for OsTray {
    fn drop(&mut self) {
        if !self.owner.is_null() {
            // SAFETY: `owner` was created by this thread in `owner()` and is destroyed once.
            if !unsafe { DestroyWindow(self.owner) }.as_bool() {
                warn!(error = %windows_core::Error::from_thread(), "[notify_icon::OsTray] DestroyWindow failed");
            }
        }
    }
}

#[cfg(test)]
#[path = "notify_icon_tests.rs"]
mod tests;
