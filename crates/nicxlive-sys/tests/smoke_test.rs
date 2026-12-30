//! 生の束縛で shim の関数を順に呼び、結果の値・誤りの文・ログの呼び返しを確かめる。

use std::ffi::{c_char, c_int, c_void};
use std::ptr;
use std::sync::{Mutex, MutexGuard};
use std::thread;

use nicxlive_sys::*;

/// 上流の状態はプロセスに 1 つなので、実行時を使うテストは 1 本ずつ回す。
fn runtime() -> Runtime {
    static LOCK: Mutex<()> = Mutex::new(());
    let lock = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // SAFETY: 引数は無く、錠がほかのテストの呼び出しを止めている。
    assert_eq!(unsafe { nicx_runtime_init() }, NICX_OK);
    Runtime { _lock: lock }
}

struct Runtime {
    _lock: MutexGuard<'static, ()>,
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: 引数は無く、錠はこの後に外れる。
        unsafe {
            nicx_set_log_callback(None, ptr::null_mut());
            nicx_runtime_term();
        }
    }
}

fn last_error() -> String {
    let mut length = 0;
    // SAFETY: 容量が 0 なのでバッファは NULL でよく、`length` は書き込める。
    let result = unsafe { nicx_last_error_message(ptr::null_mut(), 0, &mut length) };
    assert_eq!(result, NICX_OK);
    let mut bytes = vec![0u8; length];
    // SAFETY: `bytes` は `length` バイトある。
    let result = unsafe { nicx_last_error_message(bytes.as_mut_ptr().cast(), length, &mut length) };
    assert_eq!(result, NICX_OK);
    String::from_utf8(bytes).unwrap()
}

fn destroy(renderer: *mut c_void) -> NicxResult {
    // SAFETY: shim は表に無いハンドルの中身を読まない。
    unsafe { nicx_renderer_destroy(renderer.cast()) }
}

#[test]
fn runtime_starts_and_stops_repeatedly() {
    let _runtime = runtime();
    // SAFETY: 引数は無く、`_runtime` がほかのテストの呼び出しを止めている。
    unsafe {
        assert_eq!(nicx_runtime_init(), NICX_OK);
        assert_eq!(nicx_runtime_term(), NICX_OK);
        assert_eq!(nicx_runtime_term(), NICX_OK);
        assert_eq!(nicx_runtime_init(), NICX_OK);
    }
}

#[test]
fn null_and_foreign_handles_are_invalid_arguments() {
    let _runtime = runtime();
    let mut not_a_renderer = 0u64;
    let upstream = UpstreamRenderer::new();

    for handle in [
        ptr::null_mut(),
        ptr::without_provenance_mut(1),
        (&raw mut not_a_renderer).cast(),
        upstream.0,
    ] {
        assert_eq!(destroy(handle), NICX_INVALID_ARGUMENT);
        assert!(last_error().contains("renderer"), "{}", last_error());
    }
}

#[test]
fn short_buffer_gets_the_needed_length_and_nothing_past_its_end() {
    let _runtime = runtime();
    assert_eq!(destroy(ptr::null_mut()), NICX_INVALID_ARGUMENT);
    let text = last_error();
    assert!(text.len() > 1);

    for capacity in [0, 1, text.len() - 1, text.len(), text.len() + 4] {
        let mut buffer = vec![0xAAu8; text.len() + 8];
        let mut length = 0;
        // SAFETY: `buffer` は `capacity` バイトより長い。
        let result =
            unsafe { nicx_last_error_message(buffer.as_mut_ptr().cast(), capacity, &mut length) };
        assert_eq!((result, length), (NICX_OK, text.len()));
        let written = capacity.min(text.len());
        assert_eq!(buffer[..written], text.as_bytes()[..written]);
        assert!(buffer[written..].iter().all(|&byte| byte == 0xAA));
    }

    let mut length = 0;
    let mut byte = 0;
    // SAFETY: shim は NULL の引数を断り、何も書かない。
    unsafe {
        let result = nicx_last_error_message(ptr::null_mut(), 1, &mut length);
        assert_eq!(result, NICX_INVALID_ARGUMENT);
        let result = nicx_last_error_message(&mut byte, 1, ptr::null_mut());
        assert_eq!(result, NICX_INVALID_ARGUMENT);
    }
    assert_eq!(last_error(), text);
}

/// 上流の時計はスレッドごとなので、始めたスレッドのほかで始めると上流が例外を投げる。
#[test]
fn exception_becomes_a_result_and_its_text_stays_on_its_thread() {
    let _runtime = runtime();
    assert_eq!(destroy(ptr::null_mut()), NICX_INVALID_ARGUMENT);
    let text = last_error();

    let (before, result, after) = thread::spawn(|| {
        // SAFETY: 引数は無い。呼び出しの間、もとのスレッドは終わりを待っている。
        (last_error(), unsafe { nicx_runtime_init() }, last_error())
    })
    .join()
    .unwrap();

    assert_eq!(before, "");
    assert_eq!(result, NICX_EXCEPTION);
    assert!(!after.is_empty());
    assert_ne!(after, text);

    // SAFETY: 引数は無く、`_runtime` がほかのテストの呼び出しを止めている。
    assert_eq!(unsafe { nicx_runtime_init() }, NICX_OK);
    assert_eq!(last_error(), text, "a success must keep the text");
}

#[test]
fn layout_failure_sets_the_error_text() {
    let mut count = 0;
    // SAFETY: 容量が 0 なので配列は NULL でよく、`count` は書き込める。
    let result = unsafe { nicx_layout(u32::MAX, ptr::null_mut(), 0, &mut count) };
    assert_eq!(result, NICX_INVALID_ARGUMENT);
    assert!(last_error().contains("nicx_layout"), "{}", last_error());
}

#[test]
fn log_callback_receives_messages_until_it_is_removed() {
    extern "C" fn record(user_data: *mut c_void, message: *const c_char, length: usize) {
        // SAFETY: `user_data` は下の `messages` で、`message` は `length` バイトある。
        let (messages, bytes) = unsafe {
            (
                &*user_data.cast::<Mutex<Vec<String>>>(),
                std::slice::from_raw_parts(message.cast(), length),
            )
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        messages.lock().unwrap().push(text);
    }

    let messages = Mutex::new(Vec::<String>::new());
    let _runtime = runtime();
    let upstream = UpstreamRenderer::new();

    let user_data = (&raw const messages).cast_mut().cast();
    // SAFETY: `messages` は、呼び返しを外す `_runtime` より後に消える。
    let result = unsafe { nicx_set_log_callback(Some(record), user_data) };
    assert_eq!(result, NICX_OK);
    upstream.fail_to_load();
    let received = messages.lock().unwrap().clone();
    assert_eq!(received.len(), 1, "{received:?}");
    assert!(received[0].contains("njgLoadPuppet"), "{received:?}");

    // SAFETY: NULL は呼び返しを外す。
    let result = unsafe { nicx_set_log_callback(None, ptr::null_mut()) };
    assert_eq!(result, NICX_OK);
    upstream.fail_to_load();
    assert_eq!(messages.lock().unwrap().len(), 1);
}

/// 上流の口から直に作った Renderer。shim の表に無いハンドルと、上流のログを出させる相手に使う。
struct UpstreamRenderer(*mut c_void);

unsafe extern "C" {
    fn njgCreateRenderer(
        config: *const [c_int; 2],
        callbacks: *const c_void,
        out_renderer: *mut *mut c_void,
    ) -> c_int;
    fn njgDestroyRenderer(renderer: *mut c_void);
    fn njgLoadPuppet(
        renderer: *mut c_void,
        path: *const c_char,
        out_puppet: *mut *mut c_void,
    ) -> c_int;
}

impl UpstreamRenderer {
    fn new() -> Self {
        let mut renderer = ptr::null_mut();
        // SAFETY: 設定は `int` 2 つの構造体で、呼び返しは NULL でよい。
        let result = unsafe { njgCreateRenderer(&[64, 64], ptr::null(), &mut renderer) };
        assert_eq!(result, 0);
        Self(renderer)
    }

    fn fail_to_load(&self) {
        let mut puppet = ptr::null_mut();
        // SAFETY: `self.0` は生きていて、パスは NUL で終わる。
        let result = unsafe { njgLoadPuppet(self.0, c"no-such-puppet.inx".as_ptr(), &mut puppet) };
        assert_eq!(result, 2);
    }
}

impl Drop for UpstreamRenderer {
    fn drop(&mut self) {
        // SAFETY: `self.0` は生きていて、この後は使わない。
        unsafe { njgDestroyRenderer(self.0) }
    }
}
