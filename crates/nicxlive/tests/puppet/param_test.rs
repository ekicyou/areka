//! パラメータの表・更新・読み出し。

use std::cell::RefCell;
use std::ffi::{c_char, c_void};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::num::NonZeroUsize;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::rc::Rc;

use nicxlive::{
    Command, Error, HostError, ParamAxes, ParamKey, ParamState, ParamValue, PuppetMut, PuppetRef,
    Renderer, RendererConfig, TextureDesc, TextureHandle, TextureHost,
};
use nicxlive_sys::*;

use crate::common::{loaded, model, runtime_lock};

/// 1 軸のパラメータと 2 軸のパラメータを持つモデル。
const ARCH_CHAN: &str = "Arch Chan Model.inp";
const SCALAR: &str = "Eye:: Left:: Open";
const VEC2: &str = "Mouth:: Open / Emotion";

fn states(puppet: PuppetRef<'_>) -> Vec<ParamState> {
    let params = puppet.params().iter();
    params.map(|p| puppet.value(p.key).unwrap()).collect()
}

/// nicxlive を呼ぶ前に、引数の誤りで断られたこと。shim の誤りは shim の関数の名前を持つ。
#[track_caller]
fn assert_refused<T: std::fmt::Debug>(result: nicxlive::Result<T>) {
    assert!(
        matches!(&result, Err(Error::InvalidArgument { what }) if !what.starts_with("nicx_")),
        "{result:?}"
    );
}

/// 鍵で動かす全部の口が断ること。
#[track_caller]
fn assert_key_refused(puppet: &mut PuppetMut<'_>, key: ParamKey) {
    assert_refused(puppet.as_ref().value(key));
    assert_refused(puppet.set(key, ParamValue::Scalar(0.5)));
    assert_refused(puppet.set(key, ParamValue::Vec2([0.5; 2])));
    assert_refused(puppet.set_x(key, 0.5));
    assert_refused(puppet.set_y(key, 0.5));
}

#[test]
fn every_parameter_is_moved_by_its_own_key() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let params = puppet.as_ref().params();
    let params = params.to_vec();
    let mut expected = states(puppet.as_ref());
    for (param, state) in params.iter().zip(&expected) {
        assert_eq!(state.value, param.default, "{}", param.name);
    }

    // The values are different for each parameter and outside every range. Only a tick changes `latest_internal`.
    for (number, (param, state)) in (100_u8..).zip(params.iter().zip(&mut expected)) {
        let x = f32::from(number) + 0.25;
        let value = match param.axes {
            ParamAxes::One => {
                state.value[0] = x;
                ParamValue::Scalar(x)
            }
            ParamAxes::Two => {
                state.value = [x, -x];
                ParamValue::Vec2(state.value)
            }
        };
        assert!(x > param.max[0]);
        puppet.set(param.key, value).unwrap();
    }
    assert_eq!(states(puppet.as_ref()), expected);
}

#[test]
fn name_moves_the_parameter_that_has_it() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let mut expected = states(puppet.as_ref());
    expected[5].value[0] = 0.25;
    expected[18].value = [-0.5, 0.75];
    puppet
        .set_by_name(SCALAR, ParamValue::Scalar(0.25))
        .unwrap();
    puppet
        .set_by_name(VEC2, ParamValue::Vec2([-0.5, 0.75]))
        .unwrap();
    assert_eq!(states(puppet.as_ref()), expected);

    let unknown = puppet.set_by_name("no such name", ParamValue::Scalar(0.5));
    assert!(matches!(
        unknown,
        Err(Error::UnknownParameter { name }) if name == "no such name"
    ));
    assert_eq!(states(puppet.as_ref()), expected);
}

#[test]
fn one_axis_leaves_the_other_as_it_is() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let vec2 = puppet.as_ref().param_key(VEC2).unwrap();
    let scalar = puppet.as_ref().param_key(SCALAR).unwrap();
    let value = |puppet: &PuppetMut<'_>, key: ParamKey| puppet.as_ref().value(key).unwrap().value;

    puppet.set(vec2, ParamValue::Vec2([-0.5, 0.75])).unwrap();
    puppet.set_x(vec2, 0.25).unwrap();
    assert_eq!(value(&puppet, vec2), [0.25, 0.75]);
    puppet.set_y(vec2, 0.5).unwrap();
    assert_eq!(value(&puppet, vec2), [0.25, 0.5]);

    let y = value(&puppet, scalar)[1];
    puppet.set_x(scalar, 0.75).unwrap();
    assert_eq!(value(&puppet, scalar), [0.75, y]);
}

#[test]
fn unfit_values_do_not_reach_nicxlive() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let mut puppet = renderer.puppet_mut().unwrap();
    let vec2 = puppet.as_ref().param_key(VEC2).unwrap();
    let scalar = puppet.as_ref().param_key(SCALAR).unwrap();
    let before = states(puppet.as_ref());

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_refused(puppet.set(scalar, ParamValue::Scalar(bad)));
        assert_refused(puppet.set(vec2, ParamValue::Vec2([bad, 0.5])));
        assert_refused(puppet.set(vec2, ParamValue::Vec2([0.5, bad])));
        assert_refused(puppet.set_x(scalar, bad));
        assert_refused(puppet.set_x(vec2, bad));
        assert_refused(puppet.set_y(vec2, bad));
        assert_refused(puppet.set_by_name(SCALAR, ParamValue::Scalar(bad)));
        assert_refused(puppet.set_scale(bad, 1.0));
        assert_refused(puppet.set_scale(1.0, bad));
        assert_refused(puppet.set_translation(bad, 0.0));
        assert_refused(puppet.set_translation(0.0, bad));
    }
    assert_refused(puppet.set(scalar, ParamValue::Vec2([0.5; 2])));
    assert_refused(puppet.set_y(scalar, 0.5));
    assert_refused(puppet.set(vec2, ParamValue::Scalar(0.5)));
    assert_refused(puppet.set_by_name(VEC2, ParamValue::Scalar(0.5)));
    assert_eq!(states(puppet.as_ref()), before);
}

#[test]
fn key_of_another_puppet_is_refused() {
    let _lock = runtime_lock();
    let mut arch_chan = loaded(ARCH_CHAN);
    let aka = loaded("Aka.inx");
    let mut puppet = arch_chan.puppet_mut().unwrap();
    let before = states(puppet.as_ref());
    let foreign = aka.puppet().unwrap().params();
    // The last keys have an index that is out of range too.
    assert!(foreign.len() > before.len());
    for param in foreign {
        assert_key_refused(&mut puppet, param.key);
    }
    assert_eq!(states(puppet.as_ref()), before);
}

#[test]
fn key_fits_every_load_of_the_same_file() {
    let _lock = runtime_lock();
    let first = loaded(ARCH_CHAN);
    let mut second = loaded(ARCH_CHAN);
    let before = states(first.puppet().unwrap());
    let key = first.puppet().unwrap().param_key(VEC2).unwrap();

    let mut puppet = second.puppet_mut().unwrap();
    puppet.set_x(key, 0.5).unwrap();
    assert_eq!(puppet.as_ref().value(key).unwrap().value[0], 0.5);
    assert_eq!(states(first.puppet().unwrap()), before);

    second.unload().unwrap();
    let reloaded = second.load_bytes(&model(ARCH_CHAN)).unwrap();
    assert_eq!(states(reloaded.as_ref()), before);
}

#[test]
fn last_update_of_a_frame_moves_the_deform() {
    let _lock = runtime_lock();
    let first_frame = |updates: &[f32]| {
        let mut renderer = loaded(ARCH_CHAN);
        renderer.begin_frame(320, 240).unwrap();
        let mut puppet = renderer.puppet_mut().unwrap();
        let key = puppet.as_ref().param_key(SCALAR).unwrap();
        for &value in updates {
            puppet.set(key, ParamValue::Scalar(value)).unwrap();
        }
        renderer.tick(0.0).unwrap();
        renderer
            .with_commands(|frame, _| frame.deform().as_slice().to_vec())
            .unwrap()
    };
    let default = first_frame(&[]);
    let last = first_frame(&[0.25]);
    assert_eq!(default.len(), last.len());
    assert!(last != default);
    assert!(first_frame(&[0.75]) != last);
    assert!(first_frame(&[0.75, 0.25]) == last);
}

#[test]
fn axis_that_physics_moved_stays_when_the_other_is_updated() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let key = renderer.puppet().unwrap();
    let key = key.param_key("Eye:: Right:: Physics").unwrap();
    let value = |renderer: &Renderer<_>| renderer.puppet().unwrap().value(key).unwrap().value;
    assert_eq!(value(&renderer), [0.0; 2]);
    // The jump swings the pendulum in both directions.
    let mut puppet = renderer.puppet_mut().unwrap();
    puppet.set_translation(300.0, 200.0).unwrap();
    for _ in 0..3 {
        renderer.begin_frame(320, 240).unwrap();
        renderer.tick(0.1).unwrap();
    }
    let [x, y] = value(&renderer);
    assert!(x != 0.0 && y != 0.0, "{x} {y}");

    renderer.puppet_mut().unwrap().set_y(key, 0.5).unwrap();
    assert_eq!(value(&renderer), [x, 0.5]);
    renderer.begin_frame(320, 240).unwrap();
    renderer.tick(0.1).unwrap();
    let [x, y] = value(&renderer);
    assert!(x != 0.0 && y != 0.5, "{x} {y}");
    renderer.puppet_mut().unwrap().set_x(key, 0.25).unwrap();
    assert_eq!(value(&renderer), [0.25, y]);
}

/// テクスチャの作成と更新を順に控えるホスト。上流は合成の描き先を決まった順では解放しないので、解放は控えない。
///
/// ハンドルは作った順の番号で、1 から始まる。
#[derive(Clone, Default)]
struct Recorder {
    created: usize,
    calls: Rc<RefCell<Vec<Call>>>,
}

#[derive(PartialEq, Debug)]
enum Call {
    Create(TextureDesc),
    /// ハンドル・画素の数と要約・大きさ。
    Update(usize, usize, u64, [u32; 3]),
}

impl TextureHost for Recorder {
    fn create(&mut self, desc: &TextureDesc) -> Result<TextureHandle, HostError> {
        self.created += 1;
        self.calls.borrow_mut().push(Call::Create(*desc));
        Ok(TextureHandle::new(NonZeroUsize::try_from(self.created)?))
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

/// DrawPart の番号・2 つの行列・テクスチャ・頂点の位置と間隔と数。ほかの命令は全部 0。
type Drawn = (u32, [f32; 32], [u64; 3], [u32; 3]);

/// 読み込みから 1 フレームまでの結果。
#[derive(Default, PartialEq)]
struct Outcome {
    params: Vec<(String, bool, [[f32; 2]; 3])>,
    parts: Vec<(u32, String)>,
    commands: Vec<Drawn>,
    indices: Vec<u16>,
    buffers: [Vec<f32>; 3],
    calls: Vec<Call>,
}

fn joined(first: &[f32; 16], second: &[f32; 16]) -> [f32; 32] {
    std::array::from_fn(|i| if i < 16 { first[i] } else { second[i - 16] })
}

fn outcome_of_the_memory_load(bytes: &[u8]) -> Outcome {
    let host = Recorder::default();
    let calls = host.calls.clone();
    let config = RendererConfig {
        viewport_width: 64,
        viewport_height: 64,
    };
    let mut renderer = Renderer::new(config, host).unwrap();
    let puppet = renderer.load_bytes(bytes).unwrap();
    let puppet = puppet.as_ref();
    let mut outcome = Outcome {
        params: puppet
            .params()
            .iter()
            .map(|param| {
                let two = param.axes == ParamAxes::Two;
                (
                    param.name.clone(),
                    two,
                    [param.min, param.max, param.default],
                )
            })
            .collect(),
        parts: puppet
            .parts()
            .iter()
            .map(|part| (part.id.0, part.name.clone()))
            .collect(),
        ..Outcome::default()
    };
    renderer.begin_frame(64, 64).unwrap();
    renderer.tick(0.1).unwrap();
    renderer
        .with_commands(|frame, _| {
            outcome.commands = frame
                .commands()
                .map(|command| match command {
                    Command::DrawPart(part) => (
                        part.part_id().0,
                        joined(part.model_matrix(), part.render_matrix()),
                        part.textures()
                            .map(|texture| texture.map_or(0, |handle| handle.get().get() as u64)),
                        [
                            part.vertex_range().offset,
                            part.vertex_range().stride,
                            part.vertex_count(),
                        ],
                    ),
                    _ => (0, [0.0; 32], [0; 3], [0; 3]),
                })
                .collect();
            outcome.indices = frame.indices().to_vec();
            outcome.buffers = [frame.vertices(), frame.uvs(), frame.deform()]
                .map(|data| data.as_slice().to_vec());
        })
        .unwrap();
    outcome.calls = calls.take();
    outcome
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
    // SAFETY: `host` is the `RefCell` of `outcome_of_the_file_load`, and `desc` is valid during the call.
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

/// 上流のファイルからの読み込みを、生の束縛で通す。
fn outcome_of_the_file_load(path: &Path) -> Outcome {
    let host = RefCell::new(Recorder::default());
    let path = path.to_str().unwrap();
    let mut outcome = Outcome::default();
    let (mut renderer, mut puppet, mut count) = (null_mut(), null_mut(), 0);
    // SAFETY: the caller holds the runtime lock and no renderer lives, so nothing else is in nicxlive. The host
    // outlives the renderer, every output is writable, and the results of the frame are copied before the next
    // change.
    unsafe {
        assert_ok(nicx_runtime_init());
        assert_ok(nicx_renderer_create(
            64,
            64,
            (&raw const host).cast_mut().cast(),
            Some(create),
            Some(update),
            Some(release),
            &mut renderer,
        ));
        assert_ok(nicx_puppet_load_file(
            renderer,
            path.as_ptr().cast(),
            path.len(),
            &mut puppet,
        ));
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
            outcome.params.push((name, info.is_vec2 != 0, ranges));
        }
        assert_ok(nicx_puppet_part_count(puppet, &mut count));
        for index in 0..count {
            let mut id = 0;
            let name = text(|buffer, capacity, length| {
                nicx_puppet_part_info(puppet, index, &mut id, buffer, capacity, length)
            });
            outcome.parts.push((id, name));
        }
        assert_ok(nicx_frame_begin(renderer, 64, 64));
        assert_ok(nicx_puppet_tick(puppet, 0.1));
        assert_ok(nicx_frame_emit(renderer, &mut count));
        outcome.commands = copied(1, |data, count| nicx_frame_commands(renderer, data, count))
            .iter()
            .map(|NicxCommand { kind, part, .. }| match *kind {
                NICX_CMD_DRAW_PART => (
                    part.part_id,
                    joined(&part.model_matrix, &part.render_matrix),
                    part.texture_handles,
                    [part.vertex_offset, part.vertex_stride, part.vertex_count],
                ),
                _ => (0, [0.0; 32], [0; 3], [0; 3]),
            })
            .collect();
        outcome.indices = copied(1, |data, count| nicx_frame_indices(renderer, data, count));
        outcome.buffers =
            [NICX_BUFFER_VERTICES, NICX_BUFFER_UVS, NICX_BUFFER_DEFORM].map(|which| {
                copied(2, |data, count| {
                    nicx_frame_shared_buffer(renderer, which, data, count)
                })
            });
        assert_ok(nicx_renderer_destroy(renderer));
        assert_ok(nicx_runtime_term());
    }
    outcome.calls = host.borrow().calls.take();
    outcome
}

#[test]
fn memory_load_matches_file_load() {
    let _lock = runtime_lock();
    let bytes = model(ARCH_CHAN);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("memory-load.inp");
    std::fs::write(&path, &bytes).unwrap();

    let file = outcome_of_the_file_load(&path);
    let memory = outcome_of_the_memory_load(&bytes);
    std::fs::remove_file(&path).unwrap();

    assert_eq!((file.params.len(), file.parts.len()), (19, 33));
    assert_eq!(file.commands.len(), 49);
    assert_eq!(memory.params, file.params);
    assert_eq!(memory.parts, file.parts);
    assert_eq!(memory.commands, file.commands);
    assert_eq!(memory.calls, file.calls);
    assert!(memory == file);
}
