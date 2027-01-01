//! 実行時の見張り・呼び返しを控えるホスト・モデルなど、テストが共に使う物。

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{Mutex, MutexGuard};

use nicxlive_sys::*;

/// 上流の状態はプロセスに 1 つなので、実行時を使うテストは 1 本ずつ回す。
pub fn runtime() -> Runtime {
    static LOCK: Mutex<()> = Mutex::new(());
    let lock = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // SAFETY: 引数は無く、錠がほかのテストの呼び出しを止めている。
    assert_eq!(unsafe { nicx_runtime_init() }, NICX_OK);
    Runtime { _lock: lock }
}

pub struct Runtime {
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

pub fn last_error() -> String {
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

pub fn destroy(renderer: *mut c_void) -> NicxResult {
    // SAFETY: shim は表に無いハンドルの中身を読まない。
    unsafe { nicx_renderer_destroy(renderer.cast()) }
}

/// 出力に書かれなかったことを見るための、先に入れておく値。
pub const UNTOUCHED: u64 = 77;

pub fn render_targets(renderer: *mut NicxRenderer) -> (NicxResult, [u64; 5]) {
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

pub fn texture_stats(renderer: *mut NicxRenderer) -> (NicxResult, [u64; 3]) {
    let mut stats = NicxTextureStats {
        created: UNTOUCHED,
        released: UNTOUCHED,
        current: UNTOUCHED,
    };
    // SAFETY: `stats` は書き込める。shim は表に無いハンドルの中身を読まない。
    let result = unsafe { nicx_renderer_texture_stats(renderer, &mut stats) };
    (result, [stats.created, stats.released, stats.current])
}

pub type Callbacks = (
    NicxCreateTextureFn,
    NicxUpdateTextureFn,
    NicxReleaseTextureFn,
);

/// 呼び返しを順に控えるホスト。ハンドルは作った順の続き番号で返す。
pub struct Host {
    pub next_handle: Cell<usize>,
    calls: RefCell<Vec<Call>>,
}

#[derive(Debug, PartialEq)]
pub enum Call {
    /// ハンドルと、説明の欄（宣言の順）。
    Create(usize, [i64; 7]),
    /// ハンドル・データ・幅と高さとチャンネルの数。
    Update(usize, Vec<u8>, [i32; 3]),
    Release(usize),
}

impl Host {
    pub fn new(first_handle: usize) -> Self {
        Self {
            next_handle: Cell::new(first_handle),
            calls: RefCell::default(),
        }
    }

    pub fn user_data(&self) -> *mut c_void {
        ptr::from_ref(self).cast_mut().cast()
    }

    pub fn take_calls(&self) -> Vec<Call> {
        self.calls.take()
    }

    pub fn create_renderer(&self, width: i32, height: i32) -> *mut NicxRenderer {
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

pub extern "C" fn create_texture(user_data: *mut c_void, desc: *const NicxTextureDesc) -> usize {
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

pub extern "C" fn update_texture(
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

pub extern "C" fn release_texture(user_data: *mut c_void, handle: usize) {
    // SAFETY: `user_data` は `Host::user_data` の値である。
    let host = unsafe { &*user_data.cast::<Host>() };
    host.calls.borrow_mut().push(Call::Release(handle));
}

/// 同時に走るほかのプロセスと重ならない置き場。手放すとファイルを消す。
pub fn temporary_file(name: &str) -> TemporaryFile {
    let name = format!("{}-{name}", std::process::id());
    TemporaryFile(Path::new(env!("CARGO_TARGET_TMPDIR")).join(name))
}

pub struct TemporaryFile(PathBuf);

impl Deref for TemporaryFile {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        _ = std::fs::remove_file(&self.0);
    }
}

pub fn empty_model() -> Vec<u8> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendors/puppet_models/empty08.inx");
    std::fs::read(path).unwrap()
}

/// 2x1 のテクスチャを 1 枚だけ持つモデル。
pub fn textured_model() -> Vec<u8> {
    let mut model = empty_model();
    let count = model.len() - 4;
    assert_eq!(model[count - 8..], *b"TEX_SECT\0\0\0\0");
    model.truncate(count);
    model.extend(1u32.to_be_bytes());
    push_tga(&mut model);
    model
}

/// 32 ビットの非圧縮の TGA。2x1 で、画素は BGRA の順に並ぶ。
const TGA: [u8; 26] = [
    0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 8, 3, 2, 1, 4, 7, 6, 5, 8,
];

/// テクスチャの節の 1 枚ぶん（長さ・種類・中身）を足す。
fn push_tga(model: &mut Vec<u8>) {
    model.extend(u32::try_from(TGA.len()).unwrap().to_be_bytes());
    model.push(1);
    model.extend(TGA);
}

/// `textured_model` を読んだときの呼び返し。
pub fn puppet_texture(handle: usize) -> [Call; 2] {
    [
        Call::Create(handle, [2, 1, 4, 1, 4, 0, 0]),
        Call::Update(handle, vec![1, 2, 3, 4, 5, 6, 7, 8], [2, 1, 4]),
    ]
}

pub fn load_textured_puppet(renderer: *mut NicxRenderer) -> *mut NicxPuppet {
    load_model(renderer, &textured_model())
}

/// 取り寄せた `Arch Chan Model.inp`。
pub fn real_arch_chan_model() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/puppet-models/Arch Chan Model.inp");
    std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error}\nfetch the models: pwsh -NoProfile -File tools/puppet-model-fetch.ps1",
            path.display()
        )
    })
}

/// `Arch Chan Model.inp` のテクスチャ 3 枚を 2x1 の絵に替えたモデル。
///
/// 絵の展開が読み込みの時間のほとんどを占める。ノードとメッシュは元のままなので、命令と頂点は変わらない。
pub fn arch_chan_model() -> Vec<u8> {
    let real = real_arch_chan_model();
    let json = u32::from_be_bytes(real[8..12].try_into().unwrap()) as usize;
    let mut at = 12 + json + 12;
    assert_eq!(real[12 + json..at], *b"TEX_SECT\0\0\0\x03");
    let mut model = real[..at].to_vec();
    for _ in 0..3 {
        let length = u32::from_be_bytes(real[at..at + 4].try_into().unwrap()) as usize;
        at += 4 + 1 + length;
        push_tga(&mut model);
    }
    model.extend(&real[at..]);
    model
}

pub fn load_arch_chan(renderer: *mut NicxRenderer) -> *mut NicxPuppet {
    load_model(renderer, &arch_chan_model())
}

pub fn load_model(renderer: *mut NicxRenderer, model: &[u8]) -> *mut NicxPuppet {
    let (result, puppet) = load_memory(renderer, model);
    assert_eq!(result, NICX_OK, "{}", last_error());
    puppet
}

pub fn begin_frame(renderer: *mut NicxRenderer, width: i32, height: i32) {
    // SAFETY: shim は表に無いハンドルの中身を読まない。
    let result = unsafe { nicx_frame_begin(renderer, width, height) };
    assert_eq!(result, NICX_OK, "{}", last_error());
}

pub fn load_file(renderer: *mut NicxRenderer, path: &Path) -> (NicxResult, *mut NicxPuppet) {
    load_file_bytes(renderer, path.to_str().unwrap().as_bytes())
}

pub fn load_file_bytes(renderer: *mut NicxRenderer, path: &[u8]) -> (NicxResult, *mut NicxPuppet) {
    let mut puppet = ptr::null_mut();
    // SAFETY: `path` はその長さだけ読める。shim は表に無いハンドルの中身を読まない。
    let result =
        unsafe { nicx_puppet_load_file(renderer, path.as_ptr().cast(), path.len(), &mut puppet) };
    (result, puppet)
}

pub fn load_memory(renderer: *mut NicxRenderer, data: &[u8]) -> (NicxResult, *mut NicxPuppet) {
    let mut puppet = ptr::null_mut();
    // SAFETY: `data` はその長さだけ読める。shim は表に無いハンドルの中身を読まない。
    let result =
        unsafe { nicx_puppet_load_memory(renderer, data.as_ptr(), data.len(), &mut puppet) };
    (result, puppet)
}

pub fn unload(puppet: *mut NicxPuppet) -> NicxResult {
    // SAFETY: shim は表に無いハンドルの中身を読まない。
    unsafe { nicx_puppet_unload(puppet) }
}

/// 受けたログの文を順に控える。
#[derive(Default)]
pub struct Log(Mutex<Vec<String>>);

impl Log {
    /// `self` は、呼び返しを外す `Runtime` より後に消えること。
    pub fn attach(&self) {
        extern "C" fn record(user_data: *mut c_void, message: *const c_char, length: usize) {
            // SAFETY: `user_data` は `attach` の `self` で、`message` は `length` バイトある。
            let (log, bytes) = unsafe {
                (
                    &*user_data.cast::<Log>(),
                    std::slice::from_raw_parts(message.cast(), length),
                )
            };
            let text = String::from_utf8_lossy(bytes).into_owned();
            log.0.lock().unwrap().push(text);
        }
        // SAFETY: `record` は `user_data` を `Log` として読む。
        let result =
            unsafe { nicx_set_log_callback(Some(record), ptr::from_ref(self).cast_mut().cast()) };
        assert_eq!(result, NICX_OK);
    }

    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}
