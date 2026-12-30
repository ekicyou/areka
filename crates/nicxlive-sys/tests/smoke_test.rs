//! 生の束縛で shim の関数を順に呼び、結果の値・誤りの文・ログとテクスチャの呼び返しを確かめる。

use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_char, c_int, c_void};
use std::path::Path;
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

#[test]
fn renderer_reports_empty_targets_and_stats_until_it_is_destroyed() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(320, 240);

    assert_eq!(render_targets(renderer), (NICX_OK, [0; 5]));
    assert_eq!(texture_stats(renderer), (NICX_OK, [0; 3]));
    // SAFETY: shim は NULL の出力を断り、何も書かない。
    unsafe {
        let result = nicx_renderer_render_targets(renderer, ptr::null_mut());
        assert_eq!(result, NICX_INVALID_ARGUMENT);
        let result = nicx_renderer_texture_stats(renderer, ptr::null_mut());
        assert_eq!(result, NICX_INVALID_ARGUMENT);
    }

    assert_eq!(destroy(renderer.cast()), NICX_OK);
    assert_eq!(host.take_calls(), []);
    for dead in [renderer, ptr::null_mut()] {
        assert_eq!(destroy(dead.cast()), NICX_INVALID_ARGUMENT);
        assert_eq!(
            render_targets(dead),
            (NICX_INVALID_ARGUMENT, [UNTOUCHED; 5])
        );
        assert_eq!(texture_stats(dead), (NICX_INVALID_ARGUMENT, [UNTOUCHED; 3]));
        assert!(last_error().contains("renderer"), "{}", last_error());
    }
}

#[test]
fn renderer_is_not_created_from_invalid_arguments() {
    let host = Host::new(100);
    let _runtime = runtime();
    let (create, update, release): Callbacks = (
        Some(create_texture),
        Some(update_texture),
        Some(release_texture),
    );

    for (width, height, (create, update, release)) in [
        (0, 64, (create, update, release)),
        (64, 0, (create, update, release)),
        (-1, 64, (create, update, release)),
        (64, i32::MIN, (create, update, release)),
        (64, 64, (None, update, release)),
        (64, 64, (create, None, release)),
        (64, 64, (create, update, None)),
    ] {
        let mut renderer = ptr::null_mut();
        // SAFETY: 呼び返しは `Host` を読む。shim は引数を断り、呼び返しを控えない。
        let result = unsafe {
            let user_data = host.user_data();
            nicx_renderer_create(
                width,
                height,
                user_data,
                create,
                update,
                release,
                &mut renderer,
            )
        };
        assert_eq!(result, NICX_INVALID_ARGUMENT, "{width}x{height}");
        assert!(renderer.is_null());
        assert!(
            last_error().contains("nicx_renderer_create"),
            "{}",
            last_error()
        );
    }
    // SAFETY: 上と同じ。NULL の出力には何も書かない。
    let result = unsafe {
        let user_data = host.user_data();
        nicx_renderer_create(64, 64, user_data, create, update, release, ptr::null_mut())
    };
    assert_eq!(result, NICX_INVALID_ARGUMENT);
    assert_eq!(host.take_calls(), []);
}

#[test]
fn texture_callbacks_reach_the_host_of_each_renderer() {
    let (first_host, second_host) = (Host::new(100), Host::new(200));
    let _runtime = runtime();
    let first = first_host.create_renderer(320, 240);
    let second = second_host.create_renderer(64, 32);

    let render_target =
        |handle, width, height| Call::Create(handle, [width, height, 4, 1, 4, 1, 0]);

    begin_frame(first, 320, 240);
    assert_eq!(
        first_host.take_calls(),
        [render_target(100, 320, 240), render_target(101, 320, 240)]
    );
    assert_eq!(second_host.take_calls(), []);

    begin_frame(second, 64, 32);
    assert_eq!(
        second_host.take_calls(),
        [render_target(200, 64, 32), render_target(201, 64, 32)]
    );

    load_textured_puppet(first);
    let pixels = vec![1, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(
        first_host.take_calls(),
        [
            Call::Create(102, [2, 1, 4, 1, 4, 0, 0]),
            Call::Update(102, pixels, [2, 1, 4]),
        ]
    );

    begin_frame(first, 16, 8);
    assert_eq!(
        first_host.take_calls(),
        [
            Call::Release(100),
            Call::Release(101),
            render_target(103, 16, 8),
            render_target(104, 16, 8),
        ]
    );

    assert_eq!(render_targets(first), (NICX_OK, [103, 104, 0, 16, 8]));
    assert_eq!(render_targets(second), (NICX_OK, [200, 201, 0, 64, 32]));
    assert_eq!(texture_stats(first), (NICX_OK, [5, 2, 3]));
    assert_eq!(texture_stats(second), (NICX_OK, [2, 0, 2]));

    assert_eq!(destroy(first.cast()), NICX_OK);
    assert_eq!(
        first_host.take_calls(),
        [103, 104, 102].map(Call::Release),
        "every texture that is left must be released once"
    );
    assert_eq!(second_host.take_calls(), []);
    assert_eq!(render_targets(second), (NICX_OK, [200, 201, 0, 64, 32]));

    assert_eq!(destroy(second.cast()), NICX_OK);
    assert_eq!(second_host.take_calls(), [200, 201].map(Call::Release));
    assert_eq!(first_host.take_calls(), []);
}

/// 出力に書かれなかったことを見るための、先に入れておく値。
const UNTOUCHED: u64 = 77;

fn render_targets(renderer: *mut NicxRenderer) -> (NicxResult, [u64; 5]) {
    let mut targets = NicxRenderTargets {
        render: UNTOUCHED,
        composite: UNTOUCHED,
        blend: UNTOUCHED,
        viewport_width: UNTOUCHED as i32,
        viewport_height: UNTOUCHED as i32,
    };
    // SAFETY: `targets` は書き込める。shim は表に無いハンドルの中身を読まない。
    let result = unsafe { nicx_renderer_render_targets(renderer, &mut targets) };
    let fields = [
        targets.render,
        targets.composite,
        targets.blend,
        targets.viewport_width.try_into().unwrap(),
        targets.viewport_height.try_into().unwrap(),
    ];
    (result, fields)
}

fn texture_stats(renderer: *mut NicxRenderer) -> (NicxResult, [u64; 3]) {
    let mut stats = NicxTextureStats {
        created: UNTOUCHED,
        released: UNTOUCHED,
        current: UNTOUCHED,
    };
    // SAFETY: `stats` は書き込める。shim は表に無いハンドルの中身を読まない。
    let result = unsafe { nicx_renderer_texture_stats(renderer, &mut stats) };
    (result, [stats.created, stats.released, stats.current])
}

type Callbacks = (
    NicxCreateTextureFn,
    NicxUpdateTextureFn,
    NicxReleaseTextureFn,
);

/// 呼び返しを順に控えるホスト。ハンドルは作った順の続き番号で返す。
struct Host {
    next_handle: Cell<usize>,
    calls: RefCell<Vec<Call>>,
}

#[derive(Debug, PartialEq)]
enum Call {
    /// ハンドルと、説明の欄（宣言の順）。
    Create(usize, [i64; 7]),
    /// ハンドル・データ・幅と高さとチャンネルの数。
    Update(usize, Vec<u8>, [i32; 3]),
    Release(usize),
}

impl Host {
    fn new(first_handle: usize) -> Self {
        Self {
            next_handle: Cell::new(first_handle),
            calls: RefCell::default(),
        }
    }

    fn user_data(&self) -> *mut c_void {
        ptr::from_ref(self).cast_mut().cast()
    }

    fn take_calls(&self) -> Vec<Call> {
        self.calls.take()
    }

    fn create_renderer(&self, width: i32, height: i32) -> *mut NicxRenderer {
        let mut renderer = ptr::null_mut();
        // SAFETY: 呼び返しは `user_data` を `Host` として読む。`self` は Renderer より後に消える。
        let result = unsafe {
            nicx_renderer_create(
                width,
                height,
                self.user_data(),
                Some(create_texture),
                Some(update_texture),
                Some(release_texture),
                &mut renderer,
            )
        };
        assert_eq!(result, NICX_OK, "{}", last_error());
        renderer
    }
}

extern "C" fn create_texture(user_data: *mut c_void, desc: *const NicxTextureDesc) -> usize {
    // SAFETY: `user_data` は `Host::user_data` の値で、`desc` は呼び出しの間は読める。
    let (host, desc) = unsafe { (&*user_data.cast::<Host>(), *desc) };
    let handle = host.next_handle.get();
    host.next_handle.set(handle + 1);
    let fields = [
        desc.width.into(),
        desc.height.into(),
        desc.channels.into(),
        desc.mip_levels.into(),
        desc.format.into(),
        desc.render_target.into(),
        desc.stencil.into(),
    ];
    host.calls.borrow_mut().push(Call::Create(handle, fields));
    handle
}

extern "C" fn update_texture(
    user_data: *mut c_void,
    handle: usize,
    data: *const u8,
    data_length: usize,
    width: i32,
    height: i32,
    channels: i32,
) {
    assert!(!data.is_null());
    // SAFETY: `user_data` は `Host::user_data` の値で、`data` は `data_length` バイトある。
    let (host, data) = unsafe {
        (
            &*user_data.cast::<Host>(),
            std::slice::from_raw_parts(data, data_length),
        )
    };
    let call = Call::Update(handle, data.to_vec(), [width, height, channels]);
    host.calls.borrow_mut().push(call);
}

extern "C" fn release_texture(user_data: *mut c_void, handle: usize) {
    // SAFETY: `user_data` は `Host::user_data` の値である。
    let host = unsafe { &*user_data.cast::<Host>() };
    host.calls.borrow_mut().push(Call::Release(handle));
}

/// shim の控えの先頭の欄に在る、上流のハンドル。
fn upstream_handle(renderer: *mut NicxRenderer) -> *mut c_void {
    // SAFETY: `renderer` は生きていて、`NicxRenderer` の先頭の欄は上流のハンドルである。
    unsafe { renderer.cast::<*mut c_void>().read() }
}

fn begin_frame(renderer: *mut NicxRenderer, width: c_int, height: c_int) {
    // SAFETY: ハンドルは生きていて、設定は `int` 2 つの構造体である。
    let result = unsafe { njgBeginFrame(upstream_handle(renderer), &[width, height]) };
    assert_eq!(result, 0);
}

/// 2x1 のテクスチャを 1 枚だけ持つパペットを読む。
fn load_textured_puppet(renderer: *mut NicxRenderer) {
    // 32 ビットの非圧縮の TGA。画素は BGRA の順に並ぶ。
    let tga = [
        0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 8, 3, 2, 1, 4, 7, 6, 5, 8,
    ];
    let empty =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendors/puppet_models/empty08.inx");
    let mut model = std::fs::read(empty).unwrap();
    let count = model.len() - 4;
    assert_eq!(model[count - 8..], *b"TEX_SECT\0\0\0\0");
    model.truncate(count);
    model.extend(1u32.to_be_bytes());
    model.extend(u32::try_from(tga.len()).unwrap().to_be_bytes());
    model.push(1);
    model.extend(tga);

    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("one-texture.inx");
    std::fs::write(&path, model).unwrap();
    let path = CString::new(path.to_str().unwrap()).unwrap();
    let mut puppet = ptr::null_mut();
    // SAFETY: ハンドルは生きていて、パスは NUL で終わる。
    let result = unsafe { njgLoadPuppet(upstream_handle(renderer), path.as_ptr(), &mut puppet) };
    assert_eq!(result, 0);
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
    fn njgBeginFrame(renderer: *mut c_void, config: *const [c_int; 2]) -> c_int;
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
