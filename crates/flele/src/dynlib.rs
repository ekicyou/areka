//! System32 だけを探す DLL の読み込み（使うときに読み、手放すときに解放する）。

use std::ffi::CStr;

use windows_core::{Error, HSTRING, PCSTR, PCWSTR, Result};

use crate::bindings::{
    FARPROC, FreeLibrary, GetProcAddress, HMODULE, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};

pub(crate) struct Library(HMODULE);

impl Library {
    pub(crate) fn open(name: &str) -> Result<Self> {
        let name = HSTRING::from(name);
        // SAFETY: `name` は呼び出しの間生きている NUL 終端の UTF-16。
        let module = unsafe {
            LoadLibraryExW(
                PCWSTR(name.as_ptr()),
                core::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32 as u32,
            )
        };
        if module.is_null() {
            return Err(Error::from_thread());
        }
        Ok(Self(module))
    }

    /// 関数を名前で引く。
    ///
    /// # Safety
    ///
    /// `F` は `symbol` の本当の型の関数ポインターであること。戻り値は `self` が生きている間だけ呼ぶこと。
    pub(crate) unsafe fn get<F: Copy>(&self, symbol: &CStr) -> Result<F> {
        const { assert!(size_of::<F>() == size_of::<FARPROC>()) };
        // SAFETY: `self.0` は `open` が読んだまま解放していないモジュールで、`symbol` は NUL 終端。
        let address = unsafe { GetProcAddress(self.0, PCSTR(symbol.as_ptr().cast())) };
        if address.is_none() {
            return Err(Error::from_thread());
        }
        // SAFETY: 大きさは上で確かめた。`address` は null でなく、`F` が本当の型であることは呼び手が守る。
        Ok(unsafe { core::mem::transmute_copy(&address) })
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: `self.0` は `open` が読んだモジュールで、解放はここの 1 回だけ。
        if let Err(error) = unsafe { FreeLibrary(self.0) }.ok() {
            tracing::warn!(hresult = ?error.code(), error = %error, "[output] failed to unload a DLL");
        }
    }
}

#[cfg(test)]
#[path = "dynlib_tests.rs"]
mod tests;
