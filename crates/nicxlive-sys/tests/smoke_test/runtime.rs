//! 実行時の始まりと終わり・知らないハンドル・誤りの文・ログの呼び返し。

use std::ffi::{c_int, c_void};
use std::ptr;
use std::thread;

use nicxlive_sys::*;

use crate::support::*;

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
    let (host, log) = (Host::new(100), Log::default());
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let missing = temporary_file("no-such-puppet.inx");

    log.attach();
    assert_eq!(load_file(renderer, &missing).0, NICX_FAILURE);
    let text = last_error();
    assert!(text.contains("no-such-puppet.inx"), "{text}");
    assert_eq!(log.take(), [text]);

    // SAFETY: NULL は呼び返しを外す。
    let result = unsafe { nicx_set_log_callback(None, ptr::null_mut()) };
    assert_eq!(result, NICX_OK);
    assert_eq!(load_file(renderer, &missing).0, NICX_FAILURE);
    assert!(log.take().is_empty());
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

/// 上流の口から直に作った、shim の表に無い Renderer。
struct UpstreamRenderer(*mut c_void);

unsafe extern "C" {
    fn njgCreateRenderer(
        config: *const [c_int; 2],
        callbacks: *const c_void,
        out_renderer: *mut *mut c_void,
    ) -> c_int;
    fn njgDestroyRenderer(renderer: *mut c_void);
}

impl UpstreamRenderer {
    fn new() -> Self {
        let mut renderer = ptr::null_mut();
        // SAFETY: 設定は `int` 2 つの構造体で、呼び返しは NULL でよい。
        let result = unsafe { njgCreateRenderer(&[64, 64], ptr::null(), &mut renderer) };
        assert_eq!(result, 0);
        Self(renderer)
    }
}

impl Drop for UpstreamRenderer {
    fn drop(&mut self) {
        // SAFETY: `self.0` は生きていて、この後は使わない。
        unsafe { njgDestroyRenderer(self.0) }
    }
}
