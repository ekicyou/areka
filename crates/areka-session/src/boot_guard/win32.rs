//! 見張りと受け口が使う Win32 の口。

use std::io;
use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use std::thread;
use std::time::Duration;

use windows_core::{HSTRING, NTSTATUS, PCWSTR, PWSTR};

use super::enter::Take;
use crate::bindings::*;

/// 失敗した Win32 の関数とエラーの番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OsFailure {
    pub call: &'static str,
    pub code: u32,
}

impl OsFailure {
    /// 直前に失敗した `call` の番号を読む。間に別の呼び出しを挟まない。
    fn last(call: &'static str) -> Self {
        let code = io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        Self { call, code }
    }
}

impl From<OsFailure> for Take {
    fn from(OsFailure { call, code }: OsFailure) -> Self {
        Take::Unusable { call, code }
    }
}

/// このプロセスを動かしている利用者と、ログオンの画面と、権限。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub sid: String,
    pub session_id: u32,
    /// 管理者として動いているか。
    pub elevated: bool,
}

/// 自分の SID・画面の番号・管理者かどうかを読む。
pub(crate) fn identity() -> Result<Identity, OsFailure> {
    let token = process_token()?;
    let sid = token_sid(&token)?;
    let session_id = session_id()?;
    // 読めないときに「ふつう」と数えると、管理者の受け口がふつうの権限へ開く。
    let elevated = token_elevated(&token).unwrap_or_else(|failure| {
        tracing::warn!(
            event = "boot_guard_elevation_unknown",
            call = failure.call,
            code = failure.code,
            "[boot_guard] 管理者として動いているかを読めません（管理者として扱います）"
        );
        true
    });
    Ok(Identity {
        sid,
        session_id,
        elevated,
    })
}

fn process_token() -> Result<OwnedHandle, OsFailure> {
    let mut token = ptr::null_mut();
    // SAFETY: 擬似の取っ手は閉じなくてよく、`token` は生きている変数。
    let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY as u32, &mut token) };
    if !opened.as_bool() {
        return Err(OsFailure::last("OpenProcessToken"));
    }
    // SAFETY: 今開いた取っ手で、ほかに持ち主はいない。
    Ok(unsafe { OwnedHandle::from_raw_handle(token) })
}

fn token_sid(token: &OwnedHandle) -> Result<String, OsFailure> {
    // `TOKEN_USER` の後ろに SID の本体（最大 68 バイト）が続く。u64 の列で境界をそろえる。
    let mut user = [0u64; 16];
    token_information(token, TokenUser, &mut user)?;
    let mut text = PWSTR::null();
    // SAFETY: 読めた `user` の頭は `TOKEN_USER` で、中の SID は `user` の中を指す。`user` はこの関数の間動かない。
    let converted = unsafe {
        let user = user.as_ptr().cast::<TOKEN_USER>().read();
        ConvertSidToStringSidW(user.User.Sid, &mut text)
    };
    if !converted.as_bool() {
        return Err(OsFailure::last("ConvertSidToStringSidW"));
    }
    // SAFETY: 成功した `text` は NUL で終わる文字列で、写した後に 1 回だけ `LocalFree` で放す。
    unsafe {
        let sid = String::from_utf16_lossy(text.as_wide());
        LocalFree(text.0.cast());
        Ok(sid)
    }
}

fn token_elevated(token: &OwnedHandle) -> Result<bool, OsFailure> {
    let mut elevation = TOKEN_ELEVATION::default();
    token_information(token, TokenElevation, &mut elevation)?;
    Ok(elevation.TokenIsElevated != 0)
}

/// `T` は、どのビットの並びでも正しい値になる型に限る。
fn token_information<T>(
    token: &OwnedHandle,
    class: TOKEN_INFORMATION_CLASS,
    out: &mut T,
) -> Result<(), OsFailure> {
    let len = size_of::<T>() as u32;
    let mut written = 0;
    // SAFETY: 取っ手は借りている間開いている。OS は `out` の `len` バイトまでしか書かない。
    let read = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            class,
            ptr::from_mut(out).cast(),
            len,
            &mut written,
        )
    };
    if read.as_bool() {
        Ok(())
    } else {
        Err(OsFailure::last("GetTokenInformation"))
    }
}

fn session_id() -> Result<u32, OsFailure> {
    let mut session_id = 0;
    // SAFETY: `session_id` は生きている変数。
    let read = unsafe { ProcessIdToSessionId(std::process::id(), &mut session_id) };
    if read.as_bool() {
        Ok(session_id)
    } else {
        Err(OsFailure::last("ProcessIdToSessionId"))
    }
}

/// 見張りのミューテックス。落とすと放す。
pub(crate) struct GuardMutex {
    name: HSTRING,
    /// 開けた後は、取れるまで持ち続けて待つ。
    handle: Option<OwnedHandle>,
    taken: bool,
    /// 持ち主は取ったスレッドで、ほかのスレッドからは放せない。`Send` にしない。
    _owner_thread: PhantomData<*const ()>,
}

impl GuardMutex {
    /// まだ開かない。
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: HSTRING::from(name),
            handle: None,
            taken: false,
            _owner_thread: PhantomData,
        }
    }

    /// 空くのを `wait` まで待って取る。開けないとき（Denied）も `wait` だけ待ってから返す。
    pub(crate) fn try_take(&mut self, wait: Duration) -> Take {
        // 同じスレッドは重ねて取れてしまい、放す回数が合わなくなる。
        if self.taken {
            return Take::Taken;
        }
        let handle = match self.handle.take() {
            Some(handle) => handle,
            None => match open_mutex(&self.name) {
                Ok(handle) => handle,
                Err(failure) if failure.code == ERROR_ACCESS_DENIED as u32 => {
                    thread::sleep(wait);
                    return Take::Denied;
                }
                Err(failure) => return failure.into(),
            },
        };
        let millis = wait.as_millis().min(u128::from(INFINITE - 1)) as u32;
        // SAFETY: `handle` はこの関数が持っていて、待つ間開いている。
        let answer = unsafe { WaitForSingleObject(handle.as_raw_handle(), millis) };
        if answer == WAIT_FAILED {
            return OsFailure::last("WaitForSingleObject").into();
        }
        self.handle = Some(handle);
        // 前の持ち主が放さずに落ちたときは `WAIT_ABANDONED` で、持ち主はこちらに移っている。
        self.taken = [WAIT_OBJECT_0, WAIT_ABANDONED].contains(&NTSTATUS(answer as i32));
        if self.taken { Take::Taken } else { Take::Held }
    }
}

impl Drop for GuardMutex {
    fn drop(&mut self) {
        let Some(handle) = self.handle.as_ref().filter(|_| self.taken) else {
            return;
        };
        // SAFETY: 取っ手は開いていて、`Send` でないので、ここは取ったスレッド。
        if !unsafe { ReleaseMutex(handle.as_raw_handle()) }.as_bool() {
            let failure = OsFailure::last("ReleaseMutex");
            tracing::warn!(
                event = "boot_guard_release_failed",
                code = failure.code,
                "[boot_guard] 見張りを放せません（プロセスの終わりに OS が空けます）"
            );
        }
    }
}

fn open_mutex(name: &HSTRING) -> Result<OwnedHandle, OsFailure> {
    // SAFETY: `name` は呼び出しの間生きている、NUL で終わる文字列。
    let handle = unsafe { CreateMutexW(ptr::null_mut(), false.into(), PCWSTR(name.as_ptr())) };
    if handle.is_null() {
        return Err(OsFailure::last("CreateMutexW"));
    }
    // SAFETY: 今開いた取っ手で、ほかに持ち主はいない。
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

#[cfg(test)]
#[path = "win32_tests.rs"]
mod tests;
