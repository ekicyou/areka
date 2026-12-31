//! パラメータの表・更新・読み出し。

use std::path::Path;

use nicxlive::{
    Command, Error, ParamAxes, ParamKey, ParamState, ParamValue, PuppetMut, PuppetRef, Renderer,
    RendererConfig,
};
use nicxlive_sys::{NICX_CMD_DRAW_PART, NicxCommand};

use crate::common::raw::{Call, Recorder, Source, raw_outcome};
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

/// 上流のファイルからの読み込みを、生の束縛で通す。
fn outcome_of_the_file_load(path: &Path) -> Outcome {
    let raw = raw_outcome(Source::File(path), [64, 64], 0.1);
    let commands = raw
        .commands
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
    Outcome {
        params: raw.params,
        parts: raw.parts,
        commands,
        indices: raw.indices,
        buffers: raw.buffers,
        calls: raw.calls,
    }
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
