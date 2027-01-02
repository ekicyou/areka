//! 送出の期限切れと送出失敗の分類（`send_copydata_with` の戻り 0 の写し）。
//!
//! 別スレッドの message-only 窓が `WM_COPYDATA` の手続きの中で期限より長く眠る → 短い期限で
//! 送ると [`IpcError::Timeout`]。既に壊した窓へ送ると [`IpcError::SendFailed`]。
//! 戻り 0 を一律 `SendFailed` に写す形へ戻すと前者が赤になる。

use super::*;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Mutex;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use crate::bindings::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, WM_CLOSE, WM_DESTROY, WNDCLASSW,
};
use core::ptr::null_mut;
use windows_core::{PCWSTR, w};

/// 受け手の手続きが `WM_COPYDATA` の中で眠る時間。送り手の期限（[`SEND_TIMEOUT`]）より十分長い。
const HANDLER_SLEEP: Duration = Duration::from_millis(300);
/// 送り手の期限。
const SEND_TIMEOUT: Duration = Duration::from_millis(20);
/// 窓のスレッドの終わりを待つ上限。
const JOIN_BOUND: Duration = Duration::from_secs(5);
/// 本テスト専用の窓クラス名。
const CLASS: PCWSTR = w!("areka-shiori-host-ipc-send-timeout-tests");

unsafe extern "system" fn sleepy_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match msg as i32 {
        // lparam の中身には触れない（送り手は期限切れで先に戻り、payload はもう無い）。
        WM_COPYDATA => {
            std::thread::sleep(HANDLER_SLEEP);
            1
        }
        WM_DESTROY => {
            // SAFETY: Win32 境界。自スレッドのループへ終了を積む。
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: Win32 境界。既定の手続きへ委譲する（WM_CLOSE は窓を壊す）。
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// 眠る窓を別スレッドに建て、その HWND と終わりの知らせを返す。
fn spawn_sleepy_window() -> (HWND, mpsc::Receiver<()>, JoinHandle<()>) {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(sleepy_wnd_proc),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: Win32 境界。プロセス固有名のクラスを 1 度だけ登録する。
        assert_ne!(unsafe { RegisterClassW(&wc) }, 0, "RegisterClassW");
    });

    let (hwnd_tx, hwnd_rx) = mpsc::channel::<usize>();
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let handle = std::thread::spawn(move || {
        // SAFETY: Win32 境界。message-only 窓を作り、WM_QUIT までこのスレッドで回す。
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                CLASS,
                w!("send-timeout"),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!hwnd.is_null(), "message-only 窓の生成に失敗した");
            hwnd_tx.send(hwnd as usize).expect("hwnd の受け手が居ない");
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        let _ = done_tx.send(());
    });
    let raw = hwnd_rx.recv_timeout(JOIN_BOUND).expect("窓が建たなかった");
    (hwnd(raw as *mut c_void), done_rx, handle)
}

/// 窓を閉じ、スレッドの終わりを上限つきで待つ。
fn close_and_join(hwnd: HWND, done_rx: mpsc::Receiver<()>, handle: JoinHandle<()>) {
    // SAFETY: Win32 境界。WM_CLOSE → DefWindowProcW が窓を壊し WM_DESTROY で抜ける。
    unsafe { PostMessageW(hwnd, WM_CLOSE as u32, 0, 0) }
        .ok()
        .expect("PostMessageW");
    done_rx
        .recv_timeout(JOIN_BOUND)
        .expect("窓のスレッドが上限内に終わらない");
    handle.join().expect("窓のスレッドが panic した");
}

#[test]
fn send_to_a_window_that_does_not_return_in_time_is_timeout() {
    let (hwnd, done_rx, handle) = spawn_sleepy_window();
    let result = send_copydata(
        hwnd as *mut c_void,
        hwnd as *mut c_void,
        MsgTag::Request,
        b"late",
        SEND_TIMEOUT,
    );
    close_and_join(hwnd, done_rx, handle);
    assert!(
        matches!(result, Err(IpcError::Timeout)),
        "期限内に返らなかった送出は Timeout: got {result:?}"
    );
}

#[test]
fn send_to_a_destroyed_window_is_send_failed() {
    let (hwnd, done_rx, handle) = spawn_sleepy_window();
    close_and_join(hwnd, done_rx, handle);
    let result = send_copydata(
        hwnd as *mut c_void,
        hwnd as *mut c_void,
        MsgTag::Request,
        b"gone",
        SEND_TIMEOUT,
    );
    assert!(
        matches!(result, Err(IpcError::SendFailed)),
        "存在しない窓への送出は SendFailed: got {result:?}"
    );
}

#[test]
fn timeout_millis_never_passes_what_the_send_takes() {
    for (timeout, expected) in [
        (Duration::ZERO, 0),
        (Duration::from_millis(1_500), 1_500),
        (Duration::from_millis(0x7FFF_FFFF), 0x7FFF_FFFF),
        (Duration::from_millis(0x8000_0000), 0x7FFF_FFFF),
        (Duration::MAX, 0x7FFF_FFFF),
    ] {
        assert_eq!(timeout_millis(timeout), expected, "{timeout:?}");
    }
}

#[test]
fn a_send_without_a_limit_reaches_a_pumping_window() {
    let (hwnd, go_tx, done_rx, handle) = spawn_recording_window();
    go_tx.send(()).expect("go");
    let result = send_copydata(
        hwnd as *mut c_void,
        hwnd as *mut c_void,
        MsgTag::Request,
        b"no-limit",
        Duration::MAX,
    );
    let received = close_and_collect(hwnd, done_rx, handle);
    assert!(result.is_ok(), "上限なしの送りは Ok: got {result:?}");
    assert_eq!(
        received,
        vec![(MsgTag::Request.as_u32() as usize, b"no-limit".to_vec())]
    );
}

/// 見張る 1 つの割り当て（中身の先頭）が解放されたかを記録する割り当て器。
struct WatchingAlloc;

static WATCHED: AtomicUsize = AtomicUsize::new(0);
static WATCHED_FREED: AtomicBool = AtomicBool::new(false);

// SAFETY: 割り当てと解放は System へそのまま渡し、解放の番地を原子的な値と比べるだけ。
unsafe impl GlobalAlloc for WatchingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: 呼び手の約束をそのまま System へ渡す。
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ptr as usize == WATCHED.load(Ordering::SeqCst) {
            WATCHED_FREED.store(true, Ordering::SeqCst);
        }
        // SAFETY: 呼び手の約束をそのまま System へ渡す。
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: WatchingAlloc = WatchingAlloc;

/// 見張りは 1 度に 1 つなので、見張る試験どうしは並べない。
static WATCH_LOCK: Mutex<()> = Mutex::new(());

fn watch(payload: &[u8]) {
    WATCHED_FREED.store(false, Ordering::SeqCst);
    WATCHED.store(payload.as_ptr() as usize, Ordering::SeqCst);
}

fn watched_freed() -> bool {
    let freed = WATCHED_FREED.load(Ordering::SeqCst);
    WATCHED.store(0, Ordering::SeqCst);
    freed
}

/// 届いた札（`dwData` と中身）。
type Received = Vec<(usize, Vec<u8>)>;

const RECORDING_CLASS: PCWSTR = w!("areka-shiori-host-ipc-detached-send-tests");
/// 上限で戻る送りの上限。受け手のスレッドが取り出しに入るまでの遅れより十分長くする
/// （配り始める前に上限が来ると OS が送りを取り消し、受け手は何も読まない）。
const DETACHED_SEND_TIMEOUT: Duration = Duration::from_secs(1);

std::thread_local! {
    static RECEIVED: RefCell<Received> = const { RefCell::new(Vec::new()) };
    static GATE: RefCell<Option<mpsc::Receiver<()>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn recording_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match msg as i32 {
        WM_COPYDATA => {
            GATE.with(|g| {
                if let Some(gate) = g.borrow().as_ref() {
                    gate.recv().expect("go の送り手が居ない");
                }
            });
            // SAFETY: WM_COPYDATA の配送中に OS が渡した lparam をその中で読む。
            if let Some((dw_data, _, payload)) = unsafe { read_copydata(lparam) } {
                RECEIVED.with(|r| r.borrow_mut().push((dw_data, payload)));
            }
            1
        }
        WM_DESTROY => {
            // SAFETY: Win32 境界。自スレッドのループへ終了を積む。
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: Win32 境界。既定の手続きへ委譲する（WM_CLOSE は窓を壊す）。
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// 届いた札を記録する窓を別スレッドに建てる。手続きは `WM_COPYDATA` に入ってから `go` を
/// 待って中身を読む（上限で戻った送りの後で読む受け手）。
///
/// 取り出しを止めた窓では試せない: 受け手が配り始める前に上限で戻った送りは OS が取り消し、
/// 後から配られない。
fn spawn_recording_window() -> (
    HWND,
    mpsc::Sender<()>,
    mpsc::Receiver<Received>,
    JoinHandle<()>,
) {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(recording_wnd_proc),
            lpszClassName: RECORDING_CLASS,
            ..Default::default()
        };
        // SAFETY: Win32 境界。プロセス固有名のクラスを 1 度だけ登録する。
        assert_ne!(unsafe { RegisterClassW(&wc) }, 0, "RegisterClassW");
    });

    let (hwnd_tx, hwnd_rx) = mpsc::channel::<usize>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (done_tx, done_rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        // SAFETY: Win32 境界。message-only 窓を作り、WM_QUIT までこのスレッドで回す。
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                RECORDING_CLASS,
                w!("detached-send"),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!hwnd.is_null(), "message-only 窓の生成に失敗した");
            hwnd_tx.send(hwnd as usize).expect("hwnd の受け手が居ない");
            GATE.with(|g| *g.borrow_mut() = Some(go_rx));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        let _ = done_tx.send(RECEIVED.with(|r| r.take()));
    });
    let raw = hwnd_rx.recv_timeout(JOIN_BOUND).expect("窓が建たなかった");
    (hwnd(raw as *mut c_void), go_tx, done_rx, handle)
}

fn close_and_collect(
    hwnd: HWND,
    done_rx: mpsc::Receiver<Received>,
    handle: JoinHandle<()>,
) -> Received {
    // SAFETY: Win32 境界。WM_CLOSE → DefWindowProcW が窓を壊し WM_DESTROY で抜ける。
    unsafe { PostMessageW(hwnd, WM_CLOSE as u32, 0, 0) }
        .ok()
        .expect("PostMessageW");
    let received = done_rx
        .recv_timeout(JOIN_BOUND)
        .expect("窓のスレッドが上限内に終わらない");
    handle.join().expect("窓のスレッドが panic した");
    received
}

#[test]
fn detached_send_read_after_timeout_is_what_was_sent_and_not_freed() {
    let _watch = WATCH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (hwnd, go_tx, done_rx, handle) = spawn_recording_window();
    let payload = b"delivered-late".to_vec();
    let sent = payload.clone();
    watch(&sent);
    let result = frames::send_copydata_detached(
        hwnd as *mut c_void,
        hwnd as *mut c_void,
        MsgTag::HostPost,
        sent,
        DETACHED_SEND_TIMEOUT,
    );
    assert!(
        matches!(result, Err(IpcError::Timeout)),
        "受け手の手続きが戻らない間の送りは上限で Timeout: got {result:?}"
    );
    go_tx.send(()).expect("go");
    let received = close_and_collect(hwnd, done_rx, handle);
    assert!(!watched_freed(), "上限で戻った送りの中身は解放しない");
    assert_eq!(
        received,
        vec![(MsgTag::HostPost.as_u32() as usize, payload)],
        "上限で戻った後に受け手が読んだ中身は送ったものと同じ"
    );
}

#[test]
fn detached_send_to_a_pumping_window_is_ok_and_freed() {
    let _watch = WATCH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (hwnd, go_tx, done_rx, handle) = spawn_recording_window();
    go_tx.send(()).expect("go");
    let payload = b"on-time".to_vec();
    let sent = payload.clone();
    watch(&sent);
    let result = frames::send_copydata_detached(
        hwnd as *mut c_void,
        hwnd as *mut c_void,
        MsgTag::HostLog,
        sent,
        JOIN_BOUND,
    );
    let freed = watched_freed();
    let received = close_and_collect(hwnd, done_rx, handle);
    assert!(
        result.is_ok(),
        "取り出している窓への送りは Ok: got {result:?}"
    );
    assert!(freed, "成功した送りの中身は解放する");
    assert_eq!(received, vec![(MsgTag::HostLog.as_u32() as usize, payload)]);
}

#[test]
fn detached_send_to_a_destroyed_window_is_send_failed_and_freed() {
    let _watch = WATCH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (hwnd, go_tx, done_rx, handle) = spawn_recording_window();
    go_tx.send(()).expect("go");
    close_and_collect(hwnd, done_rx, handle);
    let sent = b"gone".to_vec();
    watch(&sent);
    let result = frames::send_copydata_detached(
        hwnd as *mut c_void,
        hwnd as *mut c_void,
        MsgTag::HostLog,
        sent,
        SEND_TIMEOUT,
    );
    assert!(
        matches!(result, Err(IpcError::SendFailed)),
        "存在しない窓への送りは SendFailed: got {result:?}"
    );
    assert!(watched_freed(), "上限のほかの失敗では中身を解放する");
}
