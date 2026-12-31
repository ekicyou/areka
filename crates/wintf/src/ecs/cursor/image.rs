//! カーソルの作成と破棄（Win32）。

use super::{CursorError, cur_file};
use crate::bindings::{
    CreateIconFromResourceEx, DestroyCursor, GetCursor, GetSystemMetricsForDpi, HCURSOR, IDC_ARROW,
    IMAGE_CURSOR, LR_DEFAULTCOLOR, LR_DEFAULTSIZE, LR_LOADFROMFILE, LoadCursorW, LoadImageW,
    SM_CXCURSOR, SetCursor,
};
use crate::ecs::window::CursorHandle;
use std::path::Path;
use std::ptr::null_mut;
use tracing::warn;
use windows_core::{Error, HSTRING, PCWSTR};

/// 自分で作ったカーソルの持ち主。`Drop` で捨てる。共有のカーソル（標準の形）は持たない。
#[derive(Debug)]
pub struct OwnedCursor(HCURSOR);

// SAFETY: OwnedCursor は自分で作った `HCURSOR` を持つ。
// 作る: 例外として作るスレッドと使うスレッドが違うことがある。UI スレッドでは areka-input の `CharCursors::bundled` と
// areka-runtime の `ShellCursorAssets::cursor_for` が `from_cur_bytes` で作り、起動の `prepare_runtime` が `load_file` で作る。
// 着替えでは areka-runtime の作業スレッド `areka-switch-assets`（`spawn_switch_build` の `build_swap` → `build_shell` →
// `build_shell_assets` → `build_shell_cursors`）が `.ani` を `load_file` で作り、mpsc で UI スレッドへ移す。使う: UI スレッドだけ
// （`handle()` を NonSend の `CharCursors`・`GhostSeatMap<ShellCursorAssets>` の持ち主がカーソルの答えで読む）。捨てる: たいていは
// UI スレッド（NonSend の入れ物の入れ替えか World と一緒に落ちる）。着替えが取りやめられて送れなかったときや、作った後に
// `build_shell` が断ったときは作業スレッドで落ちる。
// 健全な理由: HCURSOR はプロセスのどのスレッドからでも使える USER のハンドルで、持ち主は 1 つだけなので捨てるのも 1 度だけ
// （`DestroyCursor` の失敗は `warn!` に残る）。共有のカーソルは持たない。
unsafe impl Send for OwnedCursor {}

impl OwnedCursor {
    /// `.cur`・`.ani` のファイルから作る（共有にしない）。
    pub fn load_file(path: &Path) -> Result<Self, CursorError> {
        let wide = HSTRING::from(path.as_os_str());
        // SAFETY: Win32 境界。LR_SHARED を付けないので、返るカーソルはこの持ち主だけのもの。
        let handle = unsafe {
            LoadImageW(
                null_mut(),
                PCWSTR(wide.as_ptr()),
                IMAGE_CURSOR as u32,
                0,
                0,
                (LR_LOADFROMFILE | LR_DEFAULTSIZE) as u32,
            )
        };
        if handle.is_null() {
            return Err(CursorError::Load {
                path: path.to_path_buf(),
                source: Error::from_thread(),
            });
        }
        Ok(Self(CursorHandle::from_raw(handle).get()))
    }

    /// `.cur` のバイト列から、`size` 以上で最も小さい項目（無ければ最も大きい項目）を作る。
    pub fn from_cur_bytes(bytes: &[u8], size: u32) -> Result<Self, CursorError> {
        let entries = cur_file::read_cur_directory(bytes).map_err(CursorError::CurFile)?;
        let entry = cur_file::pick_cur_entry(&entries, size)
            .ok_or(CursorError::CurFile(cur_file::CurFileError::Empty))?;
        // CreateIconFromResourceEx のカーソルは、絵の本体の前に当たりの点の 2 語を置く。
        let mut res = Vec::<u8>::with_capacity(4 + entry.data.len());
        res.extend_from_slice(&entry.hotspot.0.to_le_bytes());
        res.extend_from_slice(&entry.hotspot.1.to_le_bytes());
        res.extend_from_slice(&bytes[entry.data.clone()]);
        let side = size as i32;
        // SAFETY: Win32 境界。res は呼び出しの間生きている。返るカーソルはこの持ち主だけのもの。
        let icon = unsafe {
            CreateIconFromResourceEx(
                res.as_mut_ptr(),
                res.len() as u32,
                false.into(),
                0x0003_0000,
                side,
                side,
                LR_DEFAULTCOLOR as u32,
            )
        };
        if icon.is_null() {
            return Err(CursorError::Create(Error::from_thread()));
        }
        Ok(Self(icon as HCURSOR))
    }

    pub fn handle(&self) -> CursorHandle {
        CursorHandle::from_raw(self.0 as *mut core::ffi::c_void)
    }
}

impl Drop for OwnedCursor {
    fn drop(&mut self) {
        // SAFETY: Win32 境界。今出ているカーソルを捨てないよう、先に標準の矢印へ替える。
        unsafe {
            if GetCursor() == self.0 {
                SetCursor(LoadCursorW(null_mut(), PCWSTR(IDC_ARROW.0 as *const u16)));
            }
            if let Err(e) = DestroyCursor(self.0).ok() {
                warn!(error = %e, "カーソルを捨てられない");
            }
        }
    }
}

/// OS の標準の形（`IDC_*`）を読む。共有のカーソルなので捨てない。
pub fn stock_cursor(id: PCWSTR) -> Result<CursorHandle, CursorError> {
    // SAFETY: Win32 境界。共有のカーソルを読むだけで、所有権は移らない。
    let cursor = unsafe { LoadCursorW(null_mut(), id) };
    if cursor.is_null() {
        return Err(CursorError::Stock(Error::from_thread()));
    }
    Ok(CursorHandle::from_raw(cursor as *mut core::ffi::c_void))
}

/// 窓の DPI でのカーソルの寸法（px）。
pub fn cursor_size_for_dpi(dpi: u32) -> u32 {
    // SAFETY: Win32 境界。値を読むだけ。
    unsafe { GetSystemMetricsForDpi(SM_CXCURSOR, dpi) }.max(0) as u32
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod image_tests;
