//! 安全な API の約束の土台になる、nicxlive の動き。

use nicxlive::{
    Command, Error, Frame, ParamState, ParamValue, Renderer, RendererConfig, SharedBuffer,
};

use crate::common::raw::{Call, Recorder};
use crate::common::{CountingHost, runtime_lock};
use crate::test_model::{part, small_model};

const CONFIG: RendererConfig = RendererConfig {
    viewport_width: 4,
    viewport_height: 4,
};

/// 三角形 2 つと、0 から 1 までの 1 軸のパラメータ `Move` のモデル。`Move` は 1 で、初めの三角形を `[1, 2]` だけずらす。
fn moving_model() -> Vec<u8> {
    const PARAM: &str = r#""param":[{"uuid":9,"name":"Move","is_vec2":false,"min":[0,0],"max":[1,1],"defaults":[0,0],"axis_points":[[0,1],[0]],"bindings":[{"node":1,"param_name":"deform","values":[[[[0,0],[0,0],[0,0]]],[[[1,2],[1,2],[1,2]]]],"isSet":[[true],[true]],"interpolate_mode":"Linear"}]}]"#;
    let triangle = |uuid, verts| {
        let mesh = format!(
            r#""mesh":{{"verts":{verts},"uvs":[0,0,1,0,0,1],"indices":[0,1,2],"origin":[0,0]}},"#
        );
        part(uuid, 0, &mesh)
    };
    let nodes = [
        triangle(1, "[10,20,11,21,12,22]"),
        triangle(2, "[13,23,14,24,15,25]"),
    ];
    let model = small_model(1, &nodes);
    let length = u32::from_be_bytes(model[8..12].try_into().unwrap()) as usize;
    let (json, textures) = model[12..].split_at(length);
    let json = std::str::from_utf8(json).unwrap();
    assert_eq!(json.matches(r#""param":null"#).count(), 1);
    let json = json.replace(r#""param":null"#, PARAM);
    let length = u32::try_from(json.len()).unwrap().to_be_bytes();
    [&model[..8], &length, json.as_bytes(), textures].concat()
}

fn moving() -> Renderer<CountingHost> {
    let mut renderer = Renderer::new(CONFIG, CountingHost::default()).unwrap();
    renderer.load_bytes(&moving_model()).unwrap();
    renderer
}

fn set_move(renderer: &mut Renderer<CountingHost>, value: f32) {
    let mut puppet = renderer.puppet_mut().unwrap();
    puppet
        .set_by_name("Move", ParamValue::Scalar(value))
        .unwrap();
}

fn state(renderer: &Renderer<CountingHost>) -> ParamState {
    let puppet = renderer.puppet().unwrap();
    puppet.value(puppet.param_key("Move").unwrap()).unwrap()
}

fn advance(renderer: &mut Renderer<CountingHost>) {
    renderer.begin_frame(4, 4).unwrap();
    renderer.tick(0.0).unwrap();
}

fn next_frame<R>(renderer: &mut Renderer<CountingHost>, read: impl FnOnce(&Frame<'_>) -> R) -> R {
    advance(renderer);
    renderer.with_commands(|frame, _| read(frame)).unwrap()
}

fn buffers<'a>(frame: &Frame<'a>) -> [SharedBuffer<'a>; 3] {
    [frame.vertices(), frame.uvs(), frame.deform()]
}

fn contents(frame: &Frame<'_>) -> [Vec<f32>; 3] {
    buffers(frame).map(|buffer| buffer.as_slice().to_vec())
}

#[test]
fn buffers_stay_valid_inside_the_window() {
    let _lock = runtime_lock();
    let (mut renderer, mut other) = (moving(), moving());
    set_move(&mut other, 1.0);
    other.begin_frame(4, 4).unwrap();
    let ticked = next_frame(&mut renderer, |frame| {
        let before = contents(frame);
        let ticked = other.tick(0.0);
        assert_eq!(contents(frame), before);
        ticked
    });
    assert!(matches!(ticked, Err(Error::Reentrant { .. })));
    // The refused tick would have written into the same buffer.
    let before = next_frame(&mut renderer, contents);
    advance(&mut other);
    assert_ne!(other.with_commands(|f, _| contents(f)).unwrap(), before);
}

/// 窓の外では、同じ番地のまま中身が変わり、読み込みと後始末で大きさも変わる。
#[test]
fn shared_buffers_are_rewritten_by_a_tick_and_rebuilt_by_a_load() {
    let _lock = runtime_lock();
    let mut renderer = moving();
    let places = |frame: &Frame<'_>| buffers(frame).map(|buffer| buffer.as_slice().as_ptr());
    let vertices = |frame: &Frame<'_>| buffers(frame).map(|buffer| buffer.vertex_count());

    let (place, still) = next_frame(&mut renderer, |frame| (places(frame), contents(frame)));
    set_move(&mut renderer, 1.0);
    let (next_place, moved) = next_frame(&mut renderer, |frame| (places(frame), contents(frame)));
    assert_eq!(next_place, place);
    assert_eq!(moved[..2], still[..2]);
    assert_eq!(still[2], [0.0; 12]);
    let shifted = [1., 1., 1., 0., 0., 0., 2., 2., 2., 0., 0., 0.];
    assert_eq!(moved[2], shifted);

    let other = moving();
    assert_eq!(next_frame(&mut renderer, vertices), [12; 3]);
    drop(other);
    assert_eq!(next_frame(&mut renderer, vertices), [6; 3]);
}

#[test]
fn shared_buffer_is_two_lanes() {
    let _lock = runtime_lock();
    next_frame(&mut moving(), |frame| {
        let vertices = frame.vertices().as_slice();
        let expected = [10., 11., 12., 13., 14., 15., 20., 21., 22., 23., 24., 25.];
        assert_eq!(vertices, expected);
        let ranges = frame.commands().map(|command| match command {
            Command::DrawPart(part) => {
                let range = part.vertex_range();
                (part.part_id().0, range.offset, range.stride)
            }
            _ => panic!("only parts are drawn"),
        });
        let mut ranges: Vec<_> = ranges.collect();
        ranges.sort_unstable();
        assert_eq!(ranges, [(1, 0, 6), (2, 3, 6)]);
    });
}

/// モデルの絵のチャネルの数は、1 から 4 までのどれでも、変換なしでホストへ届く。
#[test]
fn format_equals_channels() {
    let _lock = runtime_lock();
    let mut model = small_model(0, &[]);
    model.truncate(model.len() - 4);
    model.extend(4_u32.to_be_bytes());
    // Uncompressed TGA of 1x1: gray, gray with alpha, RGB and RGBA.
    for (kind, channels, alpha_bits) in [(3, 1, 0), (3, 2, 8), (2, 3, 0), (2, 4, 8)] {
        let mut image = vec![0, 0, kind, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0];
        image.extend([channels * 8, alpha_bits]);
        image.extend(vec![0; channels.into()]);
        model.extend(u32::try_from(image.len()).unwrap().to_be_bytes());
        model.push(1);
        model.extend(image);
    }

    let host = Recorder::default();
    let calls = host.calls.clone();
    let mut renderer = Renderer::new(CONFIG, host).unwrap();
    renderer.load_bytes(&model).unwrap();
    let calls = calls.take();
    let created = calls.iter().filter_map(|call| match call {
        Call::Create(_, desc) => Some((desc.channels, desc.format)),
        Call::Update(..) => None,
    });
    assert_eq!(
        created.collect::<Vec<_>>(),
        [(1, 1), (2, 2), (3, 3), (4, 4)]
    );
    let updated = calls.iter().filter_map(|call| match call {
        Call::Update(_, length, _, size) => Some((*length, *size)),
        Call::Create(..) => None,
    });
    assert_eq!(
        updated.collect::<Vec<_>>(),
        [1, 2, 3, 4].map(|channels| (channels as usize, [1, 1, channels]))
    );
}

/// 値は丸められずに残る。変形だけが、範囲の端の値と同じになる。
#[test]
fn out_of_range_value_is_kept() {
    let _lock = runtime_lock();
    let mut renderer = moving();
    let mut deform_at = |value| {
        set_move(&mut renderer, value);
        let [_, _, deform] = next_frame(&mut renderer, contents);
        let state = state(&renderer);
        assert_eq!(state.value, [value, 0.0]);
        assert_eq!(state.latest_internal, [value, 0.0]);
        deform
    };
    let [low, high] = [0.0, 1.0].map(&mut deform_at);
    assert_ne!(low, high);
    assert_eq!(deform_at(6.0), high);
    assert_eq!(deform_at(-6.0), low);
}

#[test]
fn latest_internal_changes_at_tick() {
    let _lock = runtime_lock();
    let mut renderer = moving();
    let assert_state = |renderer: &Renderer<_>, value: f32, latest: f32| {
        let state = state(renderer);
        assert_eq!((state.value[0], state.latest_internal[0]), (value, latest));
    };
    set_move(&mut renderer, 0.75);
    assert_state(&renderer, 0.75, 0.0);
    renderer.begin_frame(4, 4).unwrap();
    assert_state(&renderer, 0.75, 0.0);
    renderer.tick(0.0).unwrap();
    assert_state(&renderer, 0.75, 0.75);
    set_move(&mut renderer, 0.25);
    renderer.with_commands(|_, _| ()).unwrap();
    assert_state(&renderer, 0.25, 0.75);
}
