//! パラメータとパーツの一覧と更新。

use std::collections::HashSet;
use std::ffi::c_char;
use std::ptr;

use nicxlive_sys::*;

use crate::support::*;

#[test]
fn parameters_are_listed_with_their_ranges_and_names() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);

    let params = params(puppet);
    assert_eq!(params.len(), 19);
    let row = |index: usize| {
        let (info, name) = &params[index];
        let range = [info.min, info.max, info.defaults];
        (info.uuid, info.is_vec2, range, name.as_slice())
    };
    let scalar = [[0.0, 0.0], [1.2, 1.0], [1.0, 0.0]];
    let vec2 = [[-1.0, 0.0], [1.0, 1.0], [0.0, 0.0]];
    assert_eq!(row(5), (1129020308, 0, scalar, &b"Eye:: Left:: Open"[..]));
    assert_eq!(
        row(18),
        (1428249223, 1, vec2, &b"Mouth:: Open / Emotion"[..])
    );

    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn parameter_update_writes_only_the_named_axes() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);
    const SCALAR: usize = 5;
    const VEC2: usize = 18;
    let set = |index, axes, x, y| {
        // SAFETY: `puppet` は生きている。
        unsafe { nicx_puppet_param_set(puppet, index, axes, x, y) }
    };
    let values = || -> Vec<_> {
        (0..19)
            .map(|index| {
                let (result, value) = param_value(puppet, index);
                assert_eq!(result, NICX_OK);
                (value.value, value.latest_internal)
            })
            .collect()
    };

    let mut expected = values();
    let mut set_and_compare = |index: usize, axes, x, y, value| {
        assert_eq!(set(index, axes, x, y), NICX_OK, "{}", last_error());
        expected[index].0 = value;
        assert_eq!(values(), expected);
    };
    set_and_compare(VEC2, NICX_AXIS_X | NICX_AXIS_Y, 0.25, 0.5, [0.25, 0.5]);
    set_and_compare(VEC2, NICX_AXIS_X, -0.75, 9.0, [-0.75, 0.5]);
    set_and_compare(VEC2, NICX_AXIS_Y, 9.0, 0.125, [-0.75, 0.125]);
    let y = param_value(puppet, SCALAR).1.value[1];
    set_and_compare(SCALAR, NICX_AXIS_X, 6.0, 9.0, [6.0, y]);

    for (index, axes) in [
        (SCALAR, NICX_AXIS_Y),
        (SCALAR, NICX_AXIS_X | NICX_AXIS_Y),
        (VEC2, 0),
        (VEC2, NICX_AXIS_X | 4),
        (19, NICX_AXIS_X),
        (usize::MAX, NICX_AXIS_X),
    ] {
        let result = set(index, axes, 0.0625, 0.0625);
        assert_eq!(result, NICX_INVALID_ARGUMENT, "{index} {axes}");
        assert!(last_error().contains("parameter"), "{}", last_error());
    }
    assert_eq!(values(), expected);

    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn parts_are_listed_in_tree_order_with_distinct_numbers() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);

    let listed = parts(puppet);
    assert_eq!(listed.len(), 33);
    let numbers: HashSet<_> = listed.iter().map(|(number, _)| *number).collect();
    assert_eq!(numbers.len(), listed.len());
    assert!(!numbers.contains(&0));

    // モデルのファイルでの順。上流は、ノードの名前を最初の NUL で切る。
    let picked: Vec<_> = listed
        .iter()
        .filter(|(_, name)| name == b"Eyebrow" || name.starts_with(b"Head"))
        .map(|(number, name)| (*number, name.as_slice()))
        .collect();
    assert_eq!(
        picked,
        [
            (10575772, &b"Head"[..]),
            (136481401, b"Eyebrow"),
            (3013389344, b"Eyebrow"),
        ]
    );

    assert_eq!(unload(puppet), NICX_OK);
    assert_eq!(parts(load_arch_chan(renderer)), listed);
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn short_name_buffer_gets_the_needed_length_and_nothing_past_its_end() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);
    let name = b"Eye:: Left:: Open";

    for capacity in [0, 1, name.len() - 1, name.len(), name.len() + 4] {
        let mut info = NO_INFO;
        let mut buffer = [0xAAu8; 32];
        let mut length = 0;
        // SAFETY: `buffer` は `capacity` バイトより長く、ほかの出力も書き込める。
        let result = unsafe {
            let buffer = buffer.as_mut_ptr().cast();
            nicx_puppet_param_info(puppet, 5, &mut info, buffer, capacity, &mut length)
        };
        assert_eq!((result, length), (NICX_OK, name.len()));
        assert_eq!(info.uuid, 1129020308);
        let written = capacity.min(name.len());
        assert_eq!(buffer[..written], name[..written]);
        assert!(buffer[written..].iter().all(|&byte| byte == 0xAA));
    }

    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn table_functions_refuse_invalid_arguments_and_write_nothing() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);

    for index in [33, usize::MAX] {
        assert_eq!(part_info(puppet, index), Err(NICX_INVALID_ARGUMENT));
        assert!(last_error().contains("part index"), "{}", last_error());
    }
    for index in [19, usize::MAX] {
        assert!(matches!(
            param_info(puppet, index),
            Err(NICX_INVALID_ARGUMENT)
        ));
        let (result, value) = param_value(puppet, index);
        assert_eq!(result, NICX_INVALID_ARGUMENT);
        assert_eq!((value.value, value.latest_internal), ([7.0; 2], [7.0; 2]));
        assert!(last_error().contains("parameter index"), "{}", last_error());
    }

    let (mut info, mut id, mut byte, mut length) = (NO_INFO, 7, 7, 7);
    // SAFETY: shim は NULL の引数を断り、何も書かない。
    let results = unsafe {
        let null = ptr::null_mut();
        [
            nicx_puppet_param_count(puppet, ptr::null_mut()),
            nicx_puppet_param_get(puppet, 0, ptr::null_mut()),
            nicx_puppet_param_info(puppet, 0, ptr::null_mut(), &mut byte, 1, &mut length),
            nicx_puppet_param_info(puppet, 0, &mut info, null, 1, &mut length),
            nicx_puppet_param_info(puppet, 0, &mut info, &mut byte, 1, ptr::null_mut()),
            nicx_puppet_part_count(puppet, ptr::null_mut()),
            nicx_puppet_part_info(puppet, 0, ptr::null_mut(), &mut byte, 1, &mut length),
            nicx_puppet_part_info(puppet, 0, &mut id, null, 1, &mut length),
            nicx_puppet_part_info(puppet, 0, &mut id, &mut byte, 1, ptr::null_mut()),
        ]
    };
    assert_eq!(results, [NICX_INVALID_ARGUMENT; 9]);
    assert_eq!((info.uuid, id, byte, length), (7, 7, 7, 7));

    assert_eq!(unload(puppet), NICX_OK);
    for dead in [puppet, ptr::null_mut()] {
        let (mut value, mut count) = (NO_VALUE, 7);
        // SAFETY: 出力は書き込める。shim は表に無いハンドルの中身を読まない。
        let results = unsafe {
            [
                nicx_puppet_param_count(dead, &mut count),
                nicx_puppet_param_info(dead, 0, &mut info, &mut byte, 1, &mut length),
                nicx_puppet_param_get(dead, 0, &mut value),
                nicx_puppet_param_set(dead, 0, NICX_AXIS_X, 0.0, 0.0),
                nicx_puppet_part_count(dead, &mut count),
                nicx_puppet_part_info(dead, 0, &mut id, &mut byte, 1, &mut length),
                nicx_puppet_set_scale(dead, 1.0, 1.0),
                nicx_puppet_set_translation(dead, 0.0, 0.0),
            ]
        };
        assert_eq!(results, [NICX_INVALID_ARGUMENT; 8]);
        assert!(last_error().contains("puppet"), "{}", last_error());
        assert_eq!((info.uuid, id, byte, length, count), (7, 7, 7, 7, 7));
        assert_eq!(value.value, [7.0; 2]);
    }
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

const NO_INFO: NicxParamInfo = NicxParamInfo {
    uuid: 7,
    is_vec2: 7,
    min: [7.0; 2],
    max: [7.0; 2],
    defaults: [7.0; 2],
};
const NO_VALUE: NicxParamValue = NicxParamValue {
    value: [7.0; 2],
    latest_internal: [7.0; 2],
};

fn params(puppet: *mut NicxPuppet) -> Vec<(NicxParamInfo, Vec<u8>)> {
    let mut count = 0;
    // SAFETY: `puppet` は生きていて、`count` は書き込める。
    let result = unsafe { nicx_puppet_param_count(puppet, &mut count) };
    assert_eq!(result, NICX_OK);
    (0..count)
        .map(|index| param_info(puppet, index).unwrap())
        .collect()
}

pub fn set_all_to_max(puppet: *mut NicxPuppet) {
    for (index, (info, _)) in params(puppet).into_iter().enumerate() {
        let axes = NICX_AXIS_X | if info.is_vec2 != 0 { NICX_AXIS_Y } else { 0 };
        let [x, y] = info.max;
        // SAFETY: `puppet` は生きている。
        let result = unsafe { nicx_puppet_param_set(puppet, index, axes, x, y) };
        assert_eq!(result, NICX_OK, "{}", last_error());
    }
}

fn param_info(
    puppet: *mut NicxPuppet,
    index: usize,
) -> Result<(NicxParamInfo, Vec<u8>), NicxResult> {
    let mut info = NO_INFO;
    let name = name(|buffer, capacity, length| {
        // SAFETY: `puppet` は生きていて、`buffer` は `capacity` バイトある。
        unsafe { nicx_puppet_param_info(puppet, index, &mut info, buffer, capacity, length) }
    });
    if name.is_err() {
        assert_eq!(info.uuid, NO_INFO.uuid);
    }
    Ok((info, name?))
}

fn param_value(puppet: *mut NicxPuppet, index: usize) -> (NicxResult, NicxParamValue) {
    let mut value = NO_VALUE;
    // SAFETY: `puppet` は生きていて、`value` は書き込める。
    let result = unsafe { nicx_puppet_param_get(puppet, index, &mut value) };
    (result, value)
}

pub fn parts(puppet: *mut NicxPuppet) -> Vec<(u32, Vec<u8>)> {
    let mut count = 0;
    // SAFETY: `puppet` は生きていて、`count` は書き込める。
    let result = unsafe { nicx_puppet_part_count(puppet, &mut count) };
    assert_eq!(result, NICX_OK);
    (0..count)
        .map(|index| part_info(puppet, index).unwrap())
        .collect()
}

fn part_info(puppet: *mut NicxPuppet, index: usize) -> Result<(u32, Vec<u8>), NicxResult> {
    let mut id = 7;
    let name = name(|buffer, capacity, length| {
        // SAFETY: `puppet` は生きていて、`buffer` は `capacity` バイトある。
        unsafe { nicx_puppet_part_info(puppet, index, &mut id, buffer, capacity, length) }
    });
    if name.is_err() {
        assert_eq!(id, 7);
    }
    Ok((id, name?))
}

/// 長さを聞いてから、その大きさのバッファで名前を取る。
fn name(
    mut info: impl FnMut(*mut c_char, usize, &mut usize) -> NicxResult,
) -> Result<Vec<u8>, NicxResult> {
    let mut length = usize::MAX;
    let result = info(ptr::null_mut(), 0, &mut length);
    if result != NICX_OK {
        assert_eq!(length, usize::MAX);
        return Err(result);
    }
    let mut bytes = vec![0u8; length];
    assert_eq!(
        info(bytes.as_mut_ptr().cast(), length, &mut length),
        NICX_OK
    );
    Ok(bytes)
}
