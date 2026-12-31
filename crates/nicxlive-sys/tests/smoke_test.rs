//! 生の束縛で shim の関数を順に呼び、結果の値・誤りの文・ログとテクスチャの呼び返しを確かめる。

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ffi::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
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
    assert_eq!(first_host.take_calls(), puppet_texture(102));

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
        [102, 103, 104].map(Call::Release),
        "every texture that is left must be released once"
    );
    assert_eq!(second_host.take_calls(), []);
    assert_eq!(render_targets(second), (NICX_OK, [200, 201, 0, 64, 32]));

    assert_eq!(destroy(second.cast()), NICX_OK);
    assert_eq!(second_host.take_calls(), [200, 201].map(Call::Release));
    assert_eq!(first_host.take_calls(), []);
}

#[test]
fn file_and_memory_loads_make_the_same_calls_and_the_renderer_can_load_again() {
    let (host, log) = (Host::new(100), Log::default());
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    log.attach();

    for (model, has_texture) in [(empty_model(), false), (textured_model(), true)] {
        let path = temporary_file("same-calls.inx");
        std::fs::write(&path, &model).unwrap();

        let mut logs = Vec::new();
        for from_file in [true, false, true] {
            let handle = host.next_handle.get();
            let (result, puppet) = if from_file {
                load_file(renderer, &path)
            } else {
                load_memory(renderer, &model)
            };
            assert_eq!(result, NICX_OK, "{}", last_error());
            assert!(!puppet.is_null());
            logs.push(log.take());

            let created = has_texture.then(|| puppet_texture(handle));
            assert_eq!(
                host.take_calls(),
                created.into_iter().flatten().collect::<Vec<_>>()
            );

            for (result, second) in [load_file(renderer, &path), load_memory(renderer, &model)] {
                assert_eq!((result, second), (NICX_INVALID_ARGUMENT, ptr::null_mut()));
                assert!(last_error().contains("already"), "{}", last_error());
            }
            assert_eq!(host.take_calls(), []);

            assert_eq!(unload(puppet), NICX_OK);
            let released = has_texture.then_some(Call::Release(handle));
            assert_eq!(host.take_calls(), released.into_iter().collect::<Vec<_>>());
            assert_eq!(unload(puppet), NICX_INVALID_ARGUMENT);
            assert!(last_error().contains("puppet"), "{}", last_error());
        }
        assert!(!logs[0].is_empty());
        assert_eq!(logs[0], logs[1]);
    }

    assert_eq!(texture_stats(renderer), (NICX_OK, [3, 3, 0]));
    assert_eq!(destroy(renderer.cast()), NICX_OK);
    assert_eq!(host.take_calls(), []);
}

#[test]
fn unreadable_puppet_is_a_failure_with_a_text_and_leaves_the_renderer_usable() {
    let (host, log) = (Host::new(100), Log::default());
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    log.attach();

    let model = textured_model();
    let mut broken_json = empty_model();
    broken_json[12] = b'!';
    for (data, expected) in [
        (&b"not a puppet"[..], "Invalid data format"),
        (&[], "Invalid data format"),
        (&model[..7], "Invalid data format"),
        // 上流は、ここから先の切れたデータで std::exception でない型を投げる。
        (&model[..8], ""),
        (&model[..model.len() / 2], ""),
        (&model[..model.len() - 1], ""),
        (&broken_json, ""),
    ] {
        let path = temporary_file("unreadable.inx");
        std::fs::write(&path, data).unwrap();
        for from_file in [true, false] {
            let (result, puppet) = if from_file {
                load_file(renderer, &path)
            } else {
                load_memory(renderer, data)
            };
            assert_eq!((result, puppet), (NICX_FAILURE, ptr::null_mut()));
            let text = last_error();
            assert!(!text.is_empty() && text.contains(expected), "{text}");
            // ファイルの道では、上流がその型の文を捨てる。
            assert!(from_file || !text.contains("unknown"), "{text}");
            let messages = log.take();
            assert!(
                matches!(&messages[..], [message] if message.contains(&text)),
                "{messages:?}"
            );
            assert_eq!(host.take_calls(), []);
        }
    }

    let wrong_extension = temporary_file("puppet.bin");
    std::fs::write(&wrong_extension, &model).unwrap();
    for path in [&wrong_extension, Path::new("")] {
        assert_eq!(load_file(renderer, path), (NICX_FAILURE, ptr::null_mut()));
        assert!(!last_error().is_empty());
    }

    load_textured_puppet(renderer);
    assert_eq!(host.take_calls(), puppet_texture(100));
    assert_eq!(destroy(renderer.cast()), NICX_OK);
    assert_eq!(host.take_calls(), [Call::Release(100)]);
}

#[test]
fn puppet_functions_refuse_invalid_arguments() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let model = empty_model();
    let path = temporary_file("invalid-arguments.inx");
    std::fs::write(&path, &model).unwrap();

    let mut path_with_nul = path.to_str().unwrap().as_bytes().to_vec();
    path_with_nul.extend(b"\0.inx");
    assert_eq!(
        load_file_bytes(renderer, &path_with_nul),
        (NICX_INVALID_ARGUMENT, ptr::null_mut())
    );
    assert!(last_error().contains("NUL"), "{}", last_error());

    let mut puppet = ptr::null_mut();
    // SAFETY: shim は NULL の引数を断り、何も読み書きしない。
    let results = unsafe {
        [
            nicx_puppet_load_file(renderer, ptr::null(), 1, &mut puppet),
            nicx_puppet_load_file(renderer, model.as_ptr().cast(), 1, ptr::null_mut()),
            nicx_puppet_load_memory(renderer, ptr::null(), 1, &mut puppet),
            nicx_puppet_load_memory(renderer, model.as_ptr(), model.len(), ptr::null_mut()),
        ]
    };
    assert_eq!(results, [NICX_INVALID_ARGUMENT; 4]);
    assert!(puppet.is_null());

    assert_eq!(destroy(renderer.cast()), NICX_OK);
    let mut not_a_handle = 0u64;
    for foreign in [
        ptr::null_mut(),
        renderer.cast(),
        (&raw mut not_a_handle).cast::<c_void>(),
    ] {
        for (result, puppet) in [
            load_file(foreign.cast(), &path),
            load_memory(foreign.cast(), &model),
        ] {
            assert_eq!((result, puppet), (NICX_INVALID_ARGUMENT, ptr::null_mut()));
            assert!(last_error().contains("renderer"), "{}", last_error());
        }
        assert_eq!(unload(foreign.cast()), NICX_INVALID_ARGUMENT);
        assert!(last_error().contains("puppet"), "{}", last_error());
    }
}

/// 上流は、パスのバイト列を OS の狭い文字のまま開く。
#[test]
fn non_ascii_path_opens_only_where_narrow_paths_are_utf8() {
    #[cfg(windows)]
    fn narrow_paths_are_utf8() -> bool {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            safe fn GetACP() -> u32;
        }
        GetACP() == 65001
    }
    #[cfg(not(windows))]
    fn narrow_paths_are_utf8() -> bool {
        true
    }

    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let path = temporary_file("人形.inx");
    std::fs::write(&path, empty_model()).unwrap();

    let expected = if narrow_paths_are_utf8() {
        NICX_OK
    } else {
        NICX_FAILURE
    };
    assert_eq!(load_file(renderer, &path).0, expected);
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn destroying_a_renderer_unloads_its_puppet() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_textured_puppet(renderer);
    assert_eq!(host.take_calls(), puppet_texture(100));

    assert_eq!(destroy(renderer.cast()), NICX_OK);
    assert_eq!(host.take_calls(), [Call::Release(100)]);
    assert_eq!(unload(puppet), NICX_INVALID_ARGUMENT);
}

#[test]
fn failed_unloading_is_reported_once_and_never_blocks_the_renderer() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);

    let puppet = load_textured_puppet(renderer);
    unload_behind_the_shim(renderer, puppet);
    assert_eq!(unload(puppet), NICX_FAILURE);
    assert!(last_error().contains("unload"), "{}", last_error());
    assert_eq!(unload(puppet), NICX_INVALID_ARGUMENT);

    let puppet = load_textured_puppet(renderer);
    unload_behind_the_shim(renderer, puppet);
    host.take_calls();
    begin_frame(renderer, 64, 64);
    assert_eq!(destroy(renderer.cast()), NICX_FAILURE);
    assert!(last_error().contains("unload"), "{}", last_error());

    let render_target = |handle| Call::Create(handle, [64, 64, 4, 1, 4, 1, 0]);
    assert_eq!(
        host.take_calls(),
        [
            render_target(102),
            render_target(103),
            Call::Release(102),
            Call::Release(103),
        ]
    );
    assert_eq!(destroy(renderer.cast()), NICX_INVALID_ARGUMENT);
    assert_eq!(unload(puppet), NICX_INVALID_ARGUMENT);
}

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

#[test]
fn scale_and_translation_reach_the_next_draw_commands() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);

    let plain = first_render_matrix(renderer, puppet);
    // SAFETY: `puppet` は生きている。
    unsafe {
        assert_eq!(nicx_puppet_set_scale(puppet, 2.0, 4.0), NICX_OK);
        assert_eq!(nicx_puppet_set_translation(puppet, 32.0, -16.0), NICX_OK);
    }
    let moved = first_render_matrix(renderer, puppet);
    // 行ごとに 4 つ並ぶ。各行の 4 つ目が平行移動で、画面の幅と高さは 64 である。
    let mut expected = plain;
    expected[0] = plain[0] * 2.0;
    expected[5] = plain[5] * 4.0;
    expected[3] = plain[3] * 2.0 + 32.0 / 32.0;
    expected[7] = plain[7] * 4.0 + 16.0 / 32.0;
    assert_ne!((plain[0], plain[5]), (0.0, 0.0));
    assert_eq!(moved, expected);

    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

/// 出力に書かれなかったことを見るための、先に入れておく値。
const UNTOUCHED: u64 = 77;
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

fn temporary_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn empty_model() -> Vec<u8> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendors/puppet_models/empty08.inx");
    std::fs::read(path).unwrap()
}

/// 2x1 のテクスチャを 1 枚だけ持つモデル。
fn textured_model() -> Vec<u8> {
    // 32 ビットの非圧縮の TGA。画素は BGRA の順に並ぶ。
    let tga = [
        0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 8, 3, 2, 1, 4, 7, 6, 5, 8,
    ];
    let mut model = empty_model();
    let count = model.len() - 4;
    assert_eq!(model[count - 8..], *b"TEX_SECT\0\0\0\0");
    model.truncate(count);
    model.extend(1u32.to_be_bytes());
    model.extend(u32::try_from(tga.len()).unwrap().to_be_bytes());
    model.push(1);
    model.extend(tga);
    model
}

/// `textured_model` を読んだときの呼び返し。
fn puppet_texture(handle: usize) -> [Call; 2] {
    [
        Call::Create(handle, [2, 1, 4, 1, 4, 0, 0]),
        Call::Update(handle, vec![1, 2, 3, 4, 5, 6, 7, 8], [2, 1, 4]),
    ]
}

fn load_textured_puppet(renderer: *mut NicxRenderer) -> *mut NicxPuppet {
    let (result, puppet) = load_memory(renderer, &textured_model());
    assert_eq!(result, NICX_OK, "{}", last_error());
    puppet
}

/// 取り寄せた `Arch Chan Model.inp`。
fn load_arch_chan(renderer: *mut NicxRenderer) -> *mut NicxPuppet {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/puppet-models/Arch Chan Model.inp");
    let model = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error}\nfetch the models: pwsh -NoProfile -File tools/puppet-model-fetch.ps1",
            path.display()
        )
    });
    let (result, puppet) = load_memory(renderer, &model);
    assert_eq!(result, NICX_OK, "{}", last_error());
    puppet
}

fn params(puppet: *mut NicxPuppet) -> Vec<(NicxParamInfo, Vec<u8>)> {
    let mut count = 0;
    // SAFETY: `puppet` は生きていて、`count` は書き込める。
    let result = unsafe { nicx_puppet_param_count(puppet, &mut count) };
    assert_eq!(result, NICX_OK);
    (0..count)
        .map(|index| param_info(puppet, index).unwrap())
        .collect()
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

fn parts(puppet: *mut NicxPuppet) -> Vec<(u32, Vec<u8>)> {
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

/// 1 フレーム進めて、最初の DrawPart の行列を上流の命令から読む。
fn first_render_matrix(renderer: *mut NicxRenderer, puppet: *mut NicxPuppet) -> [f32; 16] {
    begin_frame(renderer, 64, 64);
    // 命令の列の先頭と、命令の数。
    let mut view = [ptr::null::<u8>(); 2];
    // SAFETY: ハンドルは生きている。`NicxPuppet` の先頭の欄は上流のハンドルである。
    unsafe {
        assert_eq!(njgTickPuppet(puppet.cast::<*mut c_void>().read(), 0.0), 0);
        assert_eq!(njgEmitCommands(upstream_handle(renderer), &mut view), 0);
        assert_eq!((view[1].addr(), view[0].cast::<u32>().read()), (49, 0));
        // 種類・ポインタの大きさまでの詰め物・印 2 つと詰め物の 4 バイト・2 つの行列。
        let matrices = view[0].add(size_of::<usize>() + 4);
        matrices.cast::<[f32; 16]>().add(1).read()
    }
}

fn load_file(renderer: *mut NicxRenderer, path: &Path) -> (NicxResult, *mut NicxPuppet) {
    load_file_bytes(renderer, path.to_str().unwrap().as_bytes())
}

fn load_file_bytes(renderer: *mut NicxRenderer, path: &[u8]) -> (NicxResult, *mut NicxPuppet) {
    let mut puppet = ptr::null_mut();
    // SAFETY: `path` はその長さだけ読める。shim は表に無いハンドルの中身を読まない。
    let result =
        unsafe { nicx_puppet_load_file(renderer, path.as_ptr().cast(), path.len(), &mut puppet) };
    (result, puppet)
}

fn load_memory(renderer: *mut NicxRenderer, data: &[u8]) -> (NicxResult, *mut NicxPuppet) {
    let mut puppet = ptr::null_mut();
    // SAFETY: `data` はその長さだけ読める。shim は表に無いハンドルの中身を読まない。
    let result =
        unsafe { nicx_puppet_load_memory(renderer, data.as_ptr(), data.len(), &mut puppet) };
    (result, puppet)
}

fn unload(puppet: *mut NicxPuppet) -> NicxResult {
    // SAFETY: shim は表に無いハンドルの中身を読まない。
    unsafe { nicx_puppet_unload(puppet) }
}

fn unload_behind_the_shim(renderer: *mut NicxRenderer, puppet: *mut NicxPuppet) {
    // SAFETY: どちらも生きていて、`NicxPuppet` の先頭の欄も上流のハンドルである。
    let result = unsafe {
        njgUnloadPuppet(
            upstream_handle(renderer),
            puppet.cast::<*mut c_void>().read(),
        )
    };
    assert_eq!(result, 0);
}

/// 受けたログの文を順に控える。
#[derive(Default)]
struct Log(Mutex<Vec<String>>);

impl Log {
    /// `self` は、呼び返しを外す `Runtime` より後に消えること。
    fn attach(&self) {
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

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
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
    fn njgBeginFrame(renderer: *mut c_void, config: *const [c_int; 2]) -> c_int;
    fn njgTickPuppet(puppet: *mut c_void, delta_seconds: f64) -> c_int;
    fn njgEmitCommands(renderer: *mut c_void, out_view: *mut [*const u8; 2]) -> c_int;
    fn njgUnloadPuppet(renderer: *mut c_void, puppet: *mut c_void) -> c_int;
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
