//! 見張りと受け口が使う Win32 の口。

use std::io;
use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use windows_core::{BOOL, HSTRING, NTSTATUS, PCWSTR, PWSTR};

use super::door::{ConnError, Connection, Listener};
use super::enter::{Exchange, RefusedWhy, SilentWhy, Take};
use super::wire::{AnswerWord, HEAD_LEN, Head, read_head};
use crate::bindings::*;

/// パイプの片道の控え（バイト）。これより長い頼みは、相手が読むのに合わせて届く。
const PIPE_BUFFER: u32 = 64 * 1024;

/// 失敗した Win32 の関数とエラーの番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OsFailure {
    pub call: &'static str,
    pub code: u32,
}

impl OsFailure {
    /// 直前に失敗した `call` の番号を読む。間に別の呼び出しを挟まない。
    fn last(call: &'static str) -> Self {
        Self {
            call,
            code: last_code(),
        }
    }
}

fn last_code() -> u32 {
    io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32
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
    // SAFETY: u64 の列は、どのビットの並びでも正しい。
    unsafe { token_information(token, TokenUser, &mut user) }?;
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
    // SAFETY: `TOKEN_ELEVATION` の中身は u32 1 つで、どのビットの並びでも正しい。
    unsafe { token_information(token, TokenElevation, &mut elevation) }?;
    Ok(elevation.TokenIsElevated != 0)
}

/// # Safety
/// `T` は、どのビットの並びでも正しい値になる型に限る。
unsafe fn token_information<T>(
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
        // SAFETY: `handle` はこの関数が持っていて、待つ間開いている。
        let answer = unsafe { WaitForSingleObject(handle.as_raw_handle(), wait_millis(wait)) };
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

fn wait_millis(wait: Duration) -> u32 {
    wait.as_millis().min(u128::from(INFINITE - 1)) as u32
}

/// 受け口を止める合図。写しのどれから上げても、待ちが全部終わる。下ろせない。
#[derive(Clone)]
pub(crate) struct StopSignal(Arc<OwnedHandle>);

impl StopSignal {
    pub(crate) fn new() -> Result<Self, OsFailure> {
        new_event().map(|event| Self(Arc::new(event)))
    }

    /// 合図を上げる。
    pub(crate) fn raise(&self) {
        // SAFETY: 取っ手は `self` が持っていて開いている。
        if !unsafe { SetEvent(self.0.as_raw_handle()) }.as_bool() {
            let failure = OsFailure::last("SetEvent");
            tracing::warn!(
                event = "boot_door_stop_failed",
                code = failure.code,
                "[boot_guard] 受け口を止める合図を上げられません"
            );
        }
    }

    /// 合図を `limit` まで待つ。上がっていれば true。
    pub(crate) fn wait(&self, limit: Duration) -> bool {
        // SAFETY: 取っ手は `self` が持っていて、待つ間開いている。
        let answer = unsafe { WaitForSingleObject(self.0.as_raw_handle(), wait_millis(limit)) };
        // 待てないときも止める。上がらない合図を待つと、受け口が残る。
        answer != WAIT_TIMEOUT as u32
    }
}

/// 手で下ろすまで上がったままのイベント。
fn new_event() -> Result<OwnedHandle, OsFailure> {
    // SAFETY: 名前も属性も渡さない。
    let event = unsafe { CreateEventW(ptr::null_mut(), true.into(), false.into(), PCWSTR::null()) };
    if event.is_null() {
        return Err(OsFailure::last("CreateEventW"));
    }
    // SAFETY: 今作った取っ手で、ほかに持ち主はいない。
    Ok(unsafe { OwnedHandle::from_raw_handle(event) })
}

/// パイプの片側。どの入出力も、期限か止める合図で終わる。
pub(crate) struct PipeEnd {
    pipe: OwnedHandle,
    /// 入出力の終わり。同時に出す入出力は 1 つなので、使い回す。
    done: OwnedHandle,
    stop: StopSignal,
}

impl PipeEnd {
    /// 受け口を作る。つなげるのは、この PC の `me` の利用者だけ。そう限れなければ作らない。
    pub(crate) fn open_door(
        name: &str,
        me: &Identity,
        stop: StopSignal,
    ) -> Result<Self, OsFailure> {
        let done = new_event()?;
        let descriptor = Descriptor::new(&door_descriptor(me))?;
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let name = HSTRING::from(name);
        // SAFETY: `name` は NUL で終わり、`attributes` と `descriptor` も呼び出しの間生きている。
        let pipe = unsafe {
            CreateNamedPipeW(
                PCWSTR(name.as_ptr()),
                (PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED) as u32,
                (PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS)
                    as u32,
                1,
                PIPE_BUFFER,
                PIPE_BUFFER,
                0,
                &mut attributes,
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            return Err(OsFailure::last("CreateNamedPipeW"));
        }
        // SAFETY: 今作った取っ手で、ほかに持ち主はいない。
        let pipe = unsafe { OwnedHandle::from_raw_handle(pipe) };
        Ok(Self { pipe, done, stop })
    }

    /// 1 つ目の areka の受け口につなぐ。受け口が空くのは待たない。
    pub(crate) fn connect(name: &str) -> Result<Self, SilentWhy> {
        let broken = |failure: OsFailure| SilentWhy::Broken(failure.code);
        let done = new_event().map_err(broken)?;
        let stop = StopSignal::new().map_err(broken)?;
        let name = HSTRING::from(name);
        // `SECURITY_IDENTIFICATION` は、受け口の持ち主にこちらの権限を使わせないため。
        // SAFETY: `name` は呼び出しの間生きている、NUL で終わる文字列。ほかの口は省いている。
        let pipe = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_READ | GENERIC_WRITE as u32,
                0,
                ptr::null_mut(),
                OPEN_EXISTING as u32,
                (SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION | FILE_FLAG_OVERLAPPED) as u32,
                ptr::null_mut(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            let code = last_code();
            return Err(match code as i32 {
                ERROR_FILE_NOT_FOUND => SilentWhy::NoDoor,
                ERROR_PIPE_BUSY => SilentWhy::Busy,
                ERROR_ACCESS_DENIED => SilentWhy::Denied,
                _ => SilentWhy::Broken(code),
            });
        }
        // SAFETY: 今開いた取っ手で、ほかに持ち主はいない。
        let pipe = unsafe { OwnedHandle::from_raw_handle(pipe) };
        Ok(Self { pipe, done, stop })
    }

    /// 受け口を作ったプロセスの番号。
    fn server_process(&self) -> Result<u32, OsFailure> {
        let mut process = 0;
        // SAFETY: 取っ手は `self` が持っていて開いていて、`process` は生きている変数。
        let read = unsafe { GetNamedPipeServerProcessId(self.pipe.as_raw_handle(), &mut process) };
        if read.as_bool() {
            Ok(process)
        } else {
            Err(OsFailure::last("GetNamedPipeServerProcessId"))
        }
    }

    /// 前面の権利を、受け口を作ったプロセスへ譲る。
    fn yield_foreground(&self) -> Result<(), OsFailure> {
        let process = self.server_process()?;
        // SAFETY: 渡すのは番号だけ。
        if unsafe { AllowSetForegroundWindow(process) }.as_bool() {
            Ok(())
        } else {
            Err(OsFailure::last("AllowSetForegroundWindow"))
        }
    }

    /// 相手がつながるのを待つ。`deadline` が無ければ、止める合図まで待つ。
    pub(crate) fn wait_client(&mut self, deadline: Option<Instant>) -> Result<(), ConnError> {
        // SAFETY: 渡すのは取っ手と `OVERLAPPED` だけで、バッファは無い。
        let waited = unsafe {
            self.transfer(deadline, |pipe, overlapped| {
                ConnectNamedPipe(pipe, overlapped)
            })
        };
        match waited {
            // 待ち始める前につながった相手（前者）と、もう閉じた相手（後者）。送った物は読める。
            Err(ConnError::Broken(code))
                if [ERROR_PIPE_CONNECTED, ERROR_NO_DATA].contains(&(code as i32)) =>
            {
                Ok(())
            }
            waited => waited.map(drop),
        }
    }

    /// 相手を切り、次の相手を待てるようにする。相手が読んでいない答えは捨てられる。
    pub(crate) fn disconnect(&mut self) -> Result<(), OsFailure> {
        // SAFETY: 取っ手は `self` が持っていて開いている。
        if unsafe { DisconnectNamedPipe(self.pipe.as_raw_handle()) }.as_bool() {
            Ok(())
        } else {
            Err(OsFailure::last("DisconnectNamedPipe"))
        }
    }

    /// 1 回読む。0 バイトの書きを受けたときは 0。
    fn read(&mut self, buf: &mut [u8], deadline: Instant) -> Result<usize, ConnError> {
        let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        // SAFETY: `buf` はこの関数が借りていて、`transfer` から戻るまで動かず、ほかから触らない。
        unsafe {
            self.transfer(Some(deadline), |pipe, overlapped| {
                ReadFile(
                    pipe,
                    buf.as_mut_ptr().cast(),
                    len,
                    ptr::null_mut(),
                    overlapped,
                )
            })
        }
    }

    /// `start` の入出力を 1 回出し、終わるか打ち切るかして、移したバイト数を返す。
    /// 打ち切りより先に終わっていれば、終わった方を採る。
    ///
    /// # Safety
    /// `start` は、渡された取っ手と `OVERLAPPED` で入出力を 1 つだけ出す。`start` が OS へ渡すバッファは、
    /// この関数から戻るまで生きていて、ほかから触らない。
    unsafe fn transfer(
        &mut self,
        deadline: Option<Instant>,
        start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> BOOL,
    ) -> Result<usize, ConnError> {
        // 0 バイトの書きを送り続ける相手の読みは、いつもすぐ終わる。出す前にも見ないと打ち切れない。
        if self.stop.wait(Duration::ZERO) {
            return Err(ConnError::Stopped);
        }
        if deadline.is_some_and(|deadline| deadline <= Instant::now()) {
            return Err(ConnError::TimedOut);
        }

        let pipe = self.pipe.as_raw_handle();
        let mut overlapped = OVERLAPPED {
            hEvent: self.done.as_raw_handle(),
            ..Default::default()
        };
        let overlapped = &raw mut overlapped;
        if !start(pipe, overlapped).as_bool() {
            let code = last_code();
            if code != ERROR_IO_PENDING as u32 {
                return Err(ConnError::Broken(code));
            }
        }
        let waited = {
            let _in_flight = InFlight { pipe, overlapped };
            self.wait_done(deadline)
        };

        let mut moved = 0;
        // SAFETY: `InFlight` が終わりを受けたので、`overlapped` にはもう誰も書かない。
        if unsafe { GetOverlappedResult(pipe, overlapped, &mut moved, false.into()) }.as_bool() {
            return Ok(moved as usize);
        }
        match (last_code(), waited) {
            (code, Err(cut)) if code == ERROR_OPERATION_ABORTED as u32 => Err(cut),
            (code, _) => Err(ConnError::Broken(code)),
        }
    }

    /// 出した入出力の終わりを、期限か止める合図まで待つ。
    fn wait_done(&self, deadline: Option<Instant>) -> Result<(), ConnError> {
        let both = [self.done.as_raw_handle(), self.stop.0.as_raw_handle()];
        let millis = deadline.map_or(INFINITE, |deadline| {
            wait_millis(deadline.saturating_duration_since(Instant::now()))
        });
        // SAFETY: 2 つの取っ手は `self` が持っていて、待つ間開いている。
        let answer = unsafe {
            WaitForMultipleObjects(both.len() as u32, both.as_ptr(), false.into(), millis)
        };
        match answer {
            0 => Ok(()),
            1 => Err(ConnError::Stopped),
            WAIT_FAILED => Err(ConnError::Broken(last_code())),
            _ => Err(ConnError::TimedOut),
        }
    }
}

impl Connection for PipeEnd {
    fn read_exact(&mut self, mut buf: &mut [u8], deadline: Instant) -> Result<(), ConnError> {
        while !buf.is_empty() {
            let read = self.read(buf, deadline)?;
            buf = &mut buf[read..];
        }
        Ok(())
    }

    fn write_all(&mut self, mut bytes: &[u8], deadline: Instant) -> Result<(), ConnError> {
        while !bytes.is_empty() {
            let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            // SAFETY: OS は `bytes` を読むだけで、`bytes` は `transfer` から戻るまで借りている。
            let written = unsafe {
                self.transfer(Some(deadline), |pipe, overlapped| {
                    WriteFile(
                        pipe,
                        bytes.as_ptr().cast(),
                        len,
                        ptr::null_mut(),
                        overlapped,
                    )
                })
            }?;
            bytes = &bytes[written..];
        }
        Ok(())
    }

    // OS は、読み残しがある間は、相手が閉じた後もつながっていると答える。頼みを読み切ってから見る。
    fn peer_connected(&mut self) -> bool {
        // SAFETY: 取っ手は `self` が持っていて開いている。受け取る先はどれも省ける。
        unsafe {
            PeekNamedPipe(
                self.pipe.as_raw_handle(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        }
        .as_bool()
    }

    fn wait_peer_close(&mut self, deadline: Instant) -> ConnError {
        // 読み残しがあると閉じたことが分からないので、読み捨てながら待つ。
        let mut rest = [0; 1024];
        loop {
            if let Err(ended) = self.read(&mut rest, deadline) {
                return ended;
            }
        }
    }
}

impl Listener for PipeEnd {
    fn next_client(&mut self) -> Result<(), ConnError> {
        self.wait_client(None)
    }

    fn cut(&mut self) -> Result<(), ConnError> {
        self.disconnect()
            .map_err(|failure| ConnError::Broken(failure.code))
    }
}

/// 1 つ目の areka の受け口 `pipe` へ頼みを 1 回送り、答えを 1 つ読む。
pub(crate) fn exchange(
    pipe: &str,
    frame: &[u8],
    yield_foreground: bool,
    deadline: Instant,
) -> Exchange {
    let mut door = match PipeEnd::connect(pipe) {
        Ok(door) => door,
        Err(why) => return Exchange::Silent { sent: false, why },
    };
    if yield_foreground && let Err(failure) = door.yield_foreground() {
        tracing::debug!(
            event = "boot_foreground_not_yielded",
            call = failure.call,
            code = failure.code,
            "[boot_guard] 前面の権利を 1 つ目の areka へ譲れません"
        );
    }
    // 受け口が頭だけで断っても、答えた後に残りを読み捨てるので、書きは終わり、答えを読める。
    if let Err(error) = door.write_all(frame, deadline) {
        return silent(false, error);
    }
    let mut head = [0; HEAD_LEN];
    match door.read_exact(&mut head, deadline) {
        Ok(()) => heard(read_head(head), frame.len() - HEAD_LEN),
        Err(error) => silent(true, error),
    }
}

fn silent(sent: bool, error: ConnError) -> Exchange {
    let why = match error {
        ConnError::Broken(code) => SilentWhy::Broken(code),
        // 頼む側の止める合図は、だれも上げない。
        ConnError::TimedOut | ConnError::Stopped => SilentWhy::TimedOut,
    };
    Exchange::Silent { sent, why }
}

/// 答えの頭を読み取る。`body_len` は送った頼みの本文の長さ。
fn heard(head: Option<Head>, body_len: usize) -> Exchange {
    match head.and_then(|head| head.answer()) {
        Some(AnswerWord::Accepted) => Exchange::Accepted,
        Some(AnswerWord::Closing) => Exchange::Closing,
        Some(AnswerWord::NotPicked) => Exchange::Silent {
            sent: true,
            why: SilentWhy::NotPicked,
        },
        Some(AnswerWord::TooLong) => Exchange::Refused(RefusedWhy::TooLong { bytes: body_len }),
        Some(AnswerWord::Malformed) => Exchange::Refused(RefusedWhy::Malformed),
        Some(AnswerWord::VersionMismatch) | None => Exchange::Refused(RefusedWhy::Version {
            theirs: head.map(|head| head.version),
        }),
    }
}

/// OS が `overlapped` とバッファに書きうる間。落とすと、終わっていなければ打ち切り、終わりを受ける。
struct InFlight {
    pipe: HANDLE,
    overlapped: *mut OVERLAPPED,
}

impl Drop for InFlight {
    fn drop(&mut self) {
        let mut moved = 0;
        // SAFETY: `PipeEnd::transfer` の中だけで作り、取っ手も `overlapped` も、落とした後まで生きている。
        // もう終わった入出力には、`CancelIoEx` は何もしない。
        unsafe {
            let _ = CancelIoEx(self.pipe, self.overlapped);
            let _ = GetOverlappedResult(self.pipe, self.overlapped, &mut moved, true.into());
        }
    }
}

/// 受け口を開ける相手を自分だけにする記述子の文字列。
fn door_descriptor(me: &Identity) -> String {
    // 管理者の受け口には、同じ利用者でも、ふつうの権限のプログラムに書かせない。
    let label = if me.elevated { "S:(ML;;NW;;;HI)" } else { "" };
    format!("D:P(A;;GA;;;{}){label}", me.sid)
}

/// OS が割り当てた権限の記述子。
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    fn new(text: &str) -> Result<Self, OsFailure> {
        let text = HSTRING::from(text);
        let mut descriptor = ptr::null_mut();
        // SAFETY: `text` は NUL で終わり、受け取る先は生きている変数。
        let made = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(text.as_ptr()),
                SDDL_REVISION_1 as u32,
                &mut descriptor,
                ptr::null_mut(),
            )
        };
        if made.as_bool() {
            Ok(Self(descriptor))
        } else {
            Err(OsFailure::last(
                "ConvertStringSecurityDescriptorToSecurityDescriptorW",
            ))
        }
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: 成功した変換が割り当てた物で、ここで 1 回だけ放す。
        unsafe { LocalFree(self.0) };
    }
}

#[cfg(test)]
#[path = "win32_tests.rs"]
mod tests;
