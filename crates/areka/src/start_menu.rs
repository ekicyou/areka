//! 利用者のスタートメニューに置くショートカットを読み書きし、置き場のフォルダを調べる。
//!
//! Shell の COM は STA を勧めているが UI スレッドは MTA なので、呼ぶたびに短命のスレッドを
//! 1 本起こして待つ（[`on_sta`]）。この module の `unsafe` はこのファイルに閉じる。

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows_core::{HSTRING, Interface, PWSTR};

use crate::bindings::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, E_POINTER, FOLDERID_Programs, IPersistFile, IShellLinkW,
    KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath, STGM_READ, ShellLink,
};

/// 起動オプションを読む長さ（字）。
const ARGUMENTS_LEN: usize = 1024;
/// 指す先を読む長さ（字）。`IShellLinkW::GetPath` が返すのは `MAX_PATH` まで。
const TARGET_LEN: usize = 260;
/// `.lnk` の見出しの `LinkFlags`（MS-SHLLINK）の最初のバイトの位置と、その中の起動オプション在りの印。
const LINK_FLAGS_AT: usize = 20;
const HAS_ARGUMENTS: u8 = 0x20;

/// 短命の STA スレッドで `work` を走らせて待つ。スレッドと COM の失敗も、中の panic も `Err` で返す。
fn on_sta<T: Send>(work: impl FnOnce() -> io::Result<T> + Send) -> io::Result<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("start-menu-link".to_owned())
            .spawn_scoped(scope, || {
                let _apartment = Apartment::enter()?;
                work()
            })?
            .join()
            .unwrap_or_else(|_| {
                Err(io::Error::other(
                    "ショートカットを扱うスレッドが panic で終わった",
                ))
            })
    })
}

/// このスレッドの COM の初期化。落ちるときに解放するので、`work` が panic しても対になる。
struct Apartment;

impl Apartment {
    fn enter() -> io::Result<Self> {
        // SAFETY: 引数は null と定数。成功したときだけ `Apartment` を作り、同じスレッドの `drop` で対にして解放する。
        unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED as u32) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: `enter` の初期化の成功と対になる解放。値は `on_sta` のスレッドから出ず、
        // `work` が作った COM の口は `work` が終わった時点で手放されている。
        unsafe { CoUninitialize() };
    }
}

/// 空のショートカットを作る。[`on_sta`] の中で呼ぶ。
fn shell_link() -> io::Result<IShellLinkW> {
    let mut link: Option<IShellLinkW> = None;
    // SAFETY: 出の場所は `Option<IShellLinkW>` で、渡す IID はその型の IID。成功時に COM が書いた
    // 所有権つきのポインタを `Option` が受けて解放を引き受ける。COM が未初期化なら失敗が返るだけ。
    unsafe {
        CoCreateInstance(
            &ShellLink,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER as u32,
            &IShellLinkW::IID,
            (&mut link as *mut Option<IShellLinkW>).cast(),
        )
    }
    .ok()?;
    Ok(link.ok_or_else(|| windows_core::Error::from(E_POINTER))?)
}

/// `path` のショートカットの指す先と起動オプションを読む。指す先のファイルは探しに行かない。[`on_sta`] の中で呼ぶ。
fn read_link(path: &Path) -> io::Result<(PathBuf, OsString)> {
    let link = shell_link()?;
    let file: IPersistFile = link.cast()?;
    let name = HSTRING::from(path);
    let mut target = [0u16; TARGET_LEN];
    let mut arguments = [0u16; ARGUMENTS_LEN];
    // SAFETY: `link` と `file` は生きている口。`name` は NUL で終わり、呼び出しの間ずっと生存する。
    // 渡す長さはそれぞれの配列の長さと同じで、`WIN32_FIND_DATAW` は省ける引数。
    unsafe {
        file.Load(name.as_ptr(), STGM_READ as u32).ok()?;
        link.GetPath(PWSTR(target.as_mut_ptr()), TARGET_LEN as i32, None, 0)
            .ok()?;
        link.GetArguments(PWSTR(arguments.as_mut_ptr()), ARGUMENTS_LEN as i32)
            .ok()?;
    }
    let target = until_nul(&target);
    // パスの無い物を指すときの `GetPath` は `S_FALSE` と空の文字列を返し、`ok()` を通る。
    if target.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ショートカットの指す先が空",
        ));
    }
    let arguments = until_nul(&arguments);
    // 途中で切れた `.lnk` も `Load` は通り、起動オプションが黙って空になる。
    if arguments.is_empty()
        && std::fs::read(path)?
            .get(LINK_FLAGS_AT)
            .is_some_and(|flags| flags & HAS_ARGUMENTS != 0)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ショートカットの起動オプションが欠けている",
        ));
    }
    Ok((target.into(), arguments))
}

fn until_nul(buffer: &[u16]) -> OsString {
    let len = buffer.iter().position(|&c| c == 0);
    OsString::from_wide(&buffer[..len.unwrap_or(buffer.len())])
}

/// `exe` を指すショートカットを `path` に保存する。作業フォルダは exe のフォルダ。[`on_sta`] の中で呼ぶ。
fn write_link(path: &Path, exe: &Path) -> io::Result<()> {
    let folder = exe.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let link = shell_link()?;
    let file: IPersistFile = link.cast()?;
    let path = HSTRING::from(path);
    // SAFETY: `link` と `file` は生きている口。渡す文字列は NUL で終わり、呼び出しの間ずっと生存する。
    unsafe {
        link.SetPath(&HSTRING::from(exe)).ok()?;
        link.SetWorkingDirectory(&HSTRING::from(folder)).ok()?;
        file.Save(Some(path.as_ptr()), false).ok()?;
    }
    Ok(())
}

/// 利用者のスタートメニューの「プログラム」のフォルダ。無くてもパスを返し、フォルダは作らない。
fn programs_dir() -> io::Result<PathBuf> {
    on_sta(|| {
        let mut name = PWSTR::null();
        // SAFETY: フォルダの番号は定数、利用者のトークンは null（今の利用者）、`name` は出の場所。
        // 成功したときだけ NUL で終わる文字列として写し、資料のとおり成否によらず 1 度だけ返す。
        unsafe {
            let found = SHGetKnownFolderPath(
                &FOLDERID_Programs,
                KF_FLAG_DONT_VERIFY as u32,
                std::ptr::null_mut(),
                &mut name,
            )
            .ok()
            .map(|()| name.to_hstring().to_os_string());
            CoTaskMemFree(name.0.cast());
            Ok(found?.into())
        }
    })
}

#[cfg(test)]
#[path = "start_menu_tests.rs"]
mod tests;
