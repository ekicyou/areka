//! 生の束縛で 1 フレームを通し、安全な API の読み口と比べる値を取る。

use std::cell::RefCell;
use std::ffi::{c_char, c_void};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::num::NonZeroUsize;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::rc::Rc;

use nicxlive::{HostError, TextureDesc, TextureHandle, TextureHost};
use nicxlive_sys::*;

/// テクスチャの作成と更新を順に控えるホスト。上流は合成の描き先を決まった順では解放しないので、解放は控えない。
///
/// ハンドルは飛び飛びの番号で、上流が付ける番号と重ならない。
#[derive(Clone, Default)]
pub struct Recorder {
    created: usize,
    pub calls: Rc<RefCell<Vec<Call>>>,
}

#[derive(PartialEq, Debug)]
pub enum Call {
    /// 返したハンドルと、頼まれたテクスチャ。
    Create(usize, TextureDesc),
    /// ハンドル・画素の数と要約・大きさ。
    Update(usize, usize, u64, [u32; 3]),
}

impl TextureHost for Recorder {
    fn create(&mut self, desc: &TextureDesc) -> Result<TextureHandle, HostError> {
        self.created += 1;
        let handle = 1_000_000 + 7 * self.created;
        self.calls.borrow_mut().push(Call::Create(handle, *desc));
        Ok(TextureHandle::new(NonZeroUsize::try_from(handle)?))
    }

    fn update(
        &mut self,
        handle: TextureHandle,
        pixels: &[u8],
        width: u32,
        height: u32,
        channels: u32,
    ) -> Result<(), HostError> {
        let mut hasher = DefaultHasher::new();
        pixels.hash(&mut hasher);
        self.calls.borrow_mut().push(Call::Update(
            handle.get().get(),
            pixels.len(),
            hasher.finish(),
            [width, height, channels],
        ));
        Ok(())
    }

    fn release(&mut self, _: TextureHandle) {}
}

#[track_caller]
fn assert_ok(result: NicxResult) {
    assert_eq!(result, NICX_OK);
}

/// shim の文の写し。
fn text(mut copy: impl FnMut(*mut c_char, usize, &mut usize) -> NicxResult) -> String {
    let mut length = 0;
    assert_ok(copy(null_mut(), 0, &mut length));
    let mut bytes = vec![0_u8; length];
    assert_ok(copy(bytes.as_mut_ptr().cast(), length, &mut length));
    String::from_utf8(bytes).unwrap()
}

/// `width` は、数えた 1 つぶんの要素の数。
///
/// # Safety
///
/// `get` gives a pointer to `count * width` readable elements, or NULL with 0.
unsafe fn copied<T: Copy>(
    width: usize,
    get: impl FnOnce(&mut *const T, &mut usize) -> NicxResult,
) -> Vec<T> {
    let (mut data, mut count) = (null(), 0);
    assert_ok(get(&mut data, &mut count));
    if count == 0 {
        return Vec::new();
    }
    // SAFETY: the caller promises it.
    unsafe { std::slice::from_raw_parts(data, count * width) }.to_vec()
}

unsafe extern "C" fn create(host: *mut c_void, desc: *const NicxTextureDesc) -> usize {
    // SAFETY: `host` is the `RefCell` of `raw_outcome`, and `desc` is valid during the call.
    let (host, desc) = unsafe { (&*host.cast::<RefCell<Recorder>>(), &*desc) };
    let size = |value: i32| u32::try_from(value).unwrap();
    let desc = TextureDesc {
        width: size(desc.width),
        height: size(desc.height),
        channels: size(desc.channels),
        mip_levels: size(desc.mip_levels),
        format: desc.format,
        render_target: desc.render_target != 0,
        stencil: desc.stencil != 0,
    };
    host.borrow_mut().create(&desc).unwrap().get().get()
}

unsafe extern "C" fn update(
    host: *mut c_void,
    handle: usize,
    data: *const u8,
    length: usize,
    width: i32,
    height: i32,
    channels: i32,
) {
    assert!(!data.is_null());
    // SAFETY: as in `create`; `data` has `length` bytes during the call.
    let (host, pixels) = unsafe {
        (
            &*host.cast::<RefCell<Recorder>>(),
            std::slice::from_raw_parts(data, length),
        )
    };
    let handle = TextureHandle::new(NonZeroUsize::new(handle).unwrap());
    let [width, height, channels] = [width, height, channels].map(|v| u32::try_from(v).unwrap());
    let updated = host
        .borrow_mut()
        .update(handle, pixels, width, height, channels);
    updated.unwrap();
}

unsafe extern "C" fn release(_: *mut c_void, _: usize) {}

/// パペットの読み込み元。
pub enum Source<'a> {
    File(&'a Path),
    Memory(&'a [u8]),
}

/// 読み込みから 1 フレームまでの結果。
pub struct RawOutcome {
    /// 名前・2 軸の印・最小と最大と既定の値。
    pub params: Vec<(String, bool, [[f32; 2]; 3])>,
    pub parts: Vec<(u32, String)>,
    pub commands: Vec<NicxCommand>,
    pub indices: Vec<u16>,
    /// 頂点・UV・deform。
    pub buffers: [Vec<f32>; 3],
    pub targets: NicxRenderTargets,
    pub calls: Vec<Call>,
}

/// 幅と高さが `viewport` の Renderer で読み込み、経過秒 `seconds` で 1 フレーム進める。
///
/// Hold the runtime lock, with no renderer alive.
pub fn raw_outcome(source: Source<'_>, viewport: [i32; 2], seconds: f64) -> RawOutcome {
    let [width, height] = viewport;
    let host = RefCell::new(Recorder::default());
    let (mut renderer, mut puppet, mut count) = (null_mut(), null_mut(), 0);
    let mut targets = NicxRenderTargets {
        render: 0,
        composite: 0,
        blend: 0,
        viewport_width: 0,
        viewport_height: 0,
    };
    let (mut params, mut parts) = (Vec::new(), Vec::new());
    // SAFETY: the caller holds the runtime lock and no renderer lives, so nothing else is in nicxlive. The host
    // outlives the renderer, every output is writable, and the results of the frame are copied before the next
    // change.
    unsafe {
        assert_ok(nicx_runtime_init());
        assert_ok(nicx_renderer_create(
            width,
            height,
            (&raw const host).cast_mut().cast(),
            Some(create),
            Some(update),
            Some(release),
            &mut renderer,
        ));
        assert_ok(match source {
            Source::File(path) => {
                let path = path.to_str().unwrap();
                nicx_puppet_load_file(renderer, path.as_ptr().cast(), path.len(), &mut puppet)
            }
            Source::Memory(bytes) => {
                nicx_puppet_load_memory(renderer, bytes.as_ptr(), bytes.len(), &mut puppet)
            }
        });
        assert_ok(nicx_puppet_param_count(puppet, &mut count));
        for index in 0..count {
            let mut info = NicxParamInfo {
                uuid: 0,
                is_vec2: 0,
                min: [0.0; 2],
                max: [0.0; 2],
                defaults: [0.0; 2],
            };
            let name = text(|buffer, capacity, length| {
                nicx_puppet_param_info(puppet, index, &mut info, buffer, capacity, length)
            });
            let ranges = [info.min, info.max, info.defaults];
            params.push((name, info.is_vec2 != 0, ranges));
        }
        assert_ok(nicx_puppet_part_count(puppet, &mut count));
        for index in 0..count {
            let mut id = 0;
            let name = text(|buffer, capacity, length| {
                nicx_puppet_part_info(puppet, index, &mut id, buffer, capacity, length)
            });
            parts.push((id, name));
        }
        assert_ok(nicx_frame_begin(renderer, width, height));
        assert_ok(nicx_renderer_render_targets(renderer, &mut targets));
        assert_ok(nicx_puppet_tick(puppet, seconds));
        assert_ok(nicx_frame_emit(renderer, &mut count));
        let outcome = RawOutcome {
            params,
            parts,
            commands: copied(1, |data, count| nicx_frame_commands(renderer, data, count)),
            indices: copied(1, |data, count| nicx_frame_indices(renderer, data, count)),
            buffers: [NICX_BUFFER_VERTICES, NICX_BUFFER_UVS, NICX_BUFFER_DEFORM].map(|which| {
                copied(2, |data, count| {
                    nicx_frame_shared_buffer(renderer, which, data, count)
                })
            }),
            targets,
            calls: host.borrow().calls.take(),
        };
        assert_ok(nicx_renderer_destroy(renderer));
        assert_ok(nicx_runtime_term());
        outcome
    }
}
