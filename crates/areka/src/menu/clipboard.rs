//! クリップボードへの書き込み。
//!
//! 文字列を Unicode の文字として、Win32 の関数で主スレッドから書く。失敗の記録は呼び手が出す。

use std::time::Duration;

use bevy_ecs::prelude::*;
use windows_core::{Error, Result};

use crate::bindings::{
    CF_UNICODETEXT, CloseClipboard, E_FAIL, EmptyClipboard, GMEM_MOVEABLE, GlobalAlloc, GlobalFree,
    GlobalLock, GlobalUnlock, HGLOBAL, HWND, OpenClipboard, SetClipboardData,
};

use super::trigger::taskbar_button_hwnd;

const OPEN_TRIES: u32 = 5;
const OPEN_INTERVAL: Duration = Duration::from_millis(10);

/// クリップボードへ書く関数の型（テストは書いた文字列を控える関数を差し込む）。
pub(crate) type WriteClipboard = fn(&mut World, &str) -> Result<()>;

/// 文字列をクリップボードへ書く。持ち主はタスクバーのボタンの窓で、無ければ開かずに `Err` を返す。
pub(crate) fn write(world: &mut World, text: &str) -> Result<()> {
    // 持ち主を null にして開くと、中身を消した後の `SetClipboardData` が失敗する。
    let owner = taskbar_button_hwnd(world)
        .ok_or_else(|| Error::new(E_FAIL, "no taskbar button window to own the clipboard"))?;
    set_text(owner, text)
}

/// メモリの用意を先に済ませ、足りないときに前の中身を消さない。
fn set_text(owner: HWND, text: &str) -> Result<()> {
    let memory = OwnedMemory::with_text(text)?;
    let _opened = OpenedClipboard::open(owner)?;
    // SAFETY: 引数なし。クリップボードはこのスレッドが `owner` で開いている。
    unsafe { EmptyClipboard() }.ok()?;
    // SAFETY: `memory` は `GMEM_MOVEABLE` で確保し、ロックを外した有効な塊で、中身は終端 0 付きの UTF-16。
    if unsafe { SetClipboardData(CF_UNICODETEXT as u32, memory.0) }.is_null() {
        return Err(Error::from_thread());
    }
    // 渡せた塊は OS の持ち物になる。
    std::mem::forget(memory);
    Ok(())
}

/// OS へ渡すまでのメモリの持ち主。落ちるときに放す。
struct OwnedMemory(HGLOBAL);

impl OwnedMemory {
    /// 終端 0 付きの UTF-16 を書いた塊を作る。
    fn with_text(text: &str) -> Result<Self> {
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: 値だけを渡す。失敗は null で返る。
        let raw = unsafe { GlobalAlloc(GMEM_MOVEABLE as u32, size_of_val(units.as_slice())) };
        if raw.is_null() {
            return Err(Error::from_thread());
        }
        let memory = OwnedMemory(raw);
        // SAFETY: `raw` は上で確保した有効な塊で、大きさは `units` と同じ。ロックが返す先は
        // 外すまで動かず、`units` と重ならない。
        unsafe {
            let to = GlobalLock(raw).cast::<u16>();
            if to.is_null() {
                return Err(Error::from_thread());
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
            // 戻り値の 0 は「ロックが残っていない」の意味で、失敗ではない。
            let _ = GlobalUnlock(raw);
        }
        Ok(memory)
    }
}

impl Drop for OwnedMemory {
    fn drop(&mut self) {
        // SAFETY: `self.0` は `GlobalAlloc` が返した塊で、持ち主はこの値だけ
        // （OS へ渡せた塊は `std::mem::forget` で手放してあり、ここへ来ない）。
        unsafe { GlobalFree(self.0) };
    }
}

/// 開いたクリップボード。落ちるときに閉じる。
struct OpenedClipboard;

impl OpenedClipboard {
    fn open(owner: HWND) -> Result<Self> {
        // SAFETY: 窓ハンドルを値で渡すだけで、無効なハンドルには API が失敗を返す。
        open_with_retry(|| unsafe { OpenClipboard(owner) }.ok())?;
        Ok(OpenedClipboard)
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: 引数なし。この値は、このスレッドが開けたときにだけ作られる。
        let _ = unsafe { CloseClipboard() };
    }
}

/// ほかのアプリが開いている間は失敗するので、間を空けて試し直す。
fn open_with_retry(mut open: impl FnMut() -> Result<()>) -> Result<()> {
    let mut tries = 1;
    loop {
        match open() {
            Err(_) if tries < OPEN_TRIES => {
                tries += 1;
                std::thread::sleep(OPEN_INTERVAL);
            }
            result => return result,
        }
    }
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod clipboard_tests;
