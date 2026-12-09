//! 置き場にするフォルダを選ぶ画面。
//! 読み取りだけの走りでは「最近使った所に足さない」を足して開く。
//!
//! OS 標準のフォルダ選択（`IFileOpenDialog`＋`FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM |
//! FOS_PATHMUSTEXIST`）を持ち主の窓なしで出し、選ばれたフォルダのパスを返す。呼んだスレッドを
//! 塞ぐので、呼び手は短命のスレッド `roots-pick`（`desk::start_pick` が起こす）に限る。
//! COM は `install/pick.rs` と同じく呼んだスレッドで単一スレッドの形に初期化し、戻ったら解放する。
//! COM の口は [`show_dialog`] に閉じ、解放の前に手放す。この module の `unsafe` はこのファイルに閉じる。

use std::path::PathBuf;

use windows_core::{HSTRING, Interface, PCWSTR, PWSTR, WIN32_ERROR};

use crate::bindings::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, ERROR_CANCELLED, FILEOPENDIALOGOPTIONS, FOS_DONTADDTORECENT,
    FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    SIGDN_FILESYSPATH,
};

use crate::install::pick::PickError;

/// 画面の題。
const TITLE: &str = "置き場にするフォルダを選んでください";

/// フォルダを選ぶ画面を出して、選ばれたフォルダを返す（取り消しは None）。呼んだスレッドを塞ぐ。
pub(crate) fn pick_folder() -> Result<Option<PathBuf>, PickError> {
    // SAFETY: 引数は null と定数。初期化に成功したときだけ、同じスレッドで対にして解放する。
    let hr = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED as u32) };
    if hr.is_err() {
        return Err(PickError::Com(hr));
    }
    // COM の口は show_dialog の中で作って手放す（解放の前に落ちる）。
    let result = show_dialog();
    // SAFETY: 上の初期化の成功と対になる解放（同じスレッド・COM の口はもう残っていない）。
    unsafe { CoUninitialize() };
    result
}

/// 画面を作って出し、選ばれたフォルダを読む。COM の口はこの関数の中だけで生きる。
fn show_dialog() -> Result<Option<PathBuf>, PickError> {
    let mut dialog: Option<IFileOpenDialog> = None;
    // SAFETY: このスレッドの COM は呼び手が初期化済み。クラスと口の組は OS の定義どおり。
    // 出の場所は `Option<IFileOpenDialog>` で、渡す IID はその型の IID。成功時に COM が書いた
    // 所有権つきのポインタを `Option` が受けて解放を引き受ける。
    unsafe {
        CoCreateInstance(
            &FileOpenDialog,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER as u32,
            &IFileOpenDialog::IID,
            (&mut dialog as *mut Option<IFileOpenDialog>).cast(),
        )
    }
    .ok()
    .map_err(|e| PickError::Com(e.code()))?;
    let dialog = dialog.ok_or(PickError::Com(crate::bindings::E_POINTER))?;
    let title = HSTRING::from(TITLE);
    // SAFETY: `dialog` は生きている口。`options` と `title` は呼び出しの間ずっと生存する。
    unsafe {
        let mut options: FILEOPENDIALOGOPTIONS = 0;
        dialog
            .GetOptions(&mut options)
            .ok()
            .map_err(|e| PickError::Com(e.code()))?;
        dialog
            .SetOptions(dialog_options(
                options
                    | (FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)
                        as FILEOPENDIALOGOPTIONS,
                areka_session::readonly::is_on(),
            ))
            .ok()
            .map_err(|e| PickError::Com(e.code()))?;
        dialog
            .SetTitle(PCWSTR(title.as_ptr()))
            .ok()
            .map_err(|e| PickError::Com(e.code()))?;
    }
    // SAFETY: 持ち主の窓は渡さない（None）。戻るまでこのスレッドを塞ぐ。
    let shown = unsafe { dialog.Show(None) };
    if shown.is_err() {
        if shown == WIN32_ERROR(ERROR_CANCELLED as u32).to_hresult() {
            return Ok(None);
        }
        return Err(PickError::Com(shown));
    }
    // SAFETY: `Show` が成功した後の結果の項目を読む。返された文字列は読み終えてから CoTaskMemFree で返す。
    unsafe {
        let item = dialog.GetResult().map_err(|e| PickError::Com(e.code()))?;
        let mut name = PWSTR::null();
        item.GetDisplayName(SIGDN_FILESYSPATH, &mut name)
            .ok()
            .map_err(|e| PickError::Com(e.code()))?;
        let path = name.to_hstring().to_os_string();
        CoTaskMemFree(name.0.cast());
        Ok(Some(PathBuf::from(path)))
    }
}

/// 今の指定に、読み取りだけなら `FOS_DONTADDTORECENT` を足す。
fn dialog_options(base: FILEOPENDIALOGOPTIONS, readonly: bool) -> FILEOPENDIALOGOPTIONS {
    if readonly {
        base | FOS_DONTADDTORECENT as FILEOPENDIALOGOPTIONS
    } else {
        base
    }
}

#[cfg(test)]
#[path = "pick_tests.rs"]
mod tests;
