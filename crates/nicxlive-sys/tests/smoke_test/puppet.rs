//! パペットの読み込みと後始末。

use std::ffi::{c_int, c_void};
use std::path::Path;
use std::ptr;

use nicxlive_sys::*;

use crate::support::*;

#[test]
fn file_and_memory_loads_make_the_same_calls_and_the_renderer_can_load_again() {
    let (host, log) = (Host::new(100), Log::default());
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    log.attach();

    for (model, has_texture) in [(empty_model(), false), (textured_model(), true)] {
        let path = temporary_file("same-calls.inx");
        std::fs::write(&*path, &model).unwrap();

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
        std::fs::write(&*path, data).unwrap();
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
    std::fs::write(&*wrong_extension, &model).unwrap();
    for path in [&*wrong_extension, Path::new("")] {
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
    std::fs::write(&*path, &model).unwrap();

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
    std::fs::write(&*path, empty_model()).unwrap();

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
fn failed_load_keeps_a_puppet_that_an_earlier_failed_unloading_left() {
    let missing = temporary_file("no such puppet.inx");
    failed_load_keeps_the_left_puppet(|renderer| load_file(renderer, &missing).0);
    failed_load_keeps_the_left_puppet(|renderer| load_memory(renderer, b"not a puppet").0);
}

fn failed_load_keeps_the_left_puppet(load: impl FnOnce(*mut NicxRenderer) -> NicxResult) {
    let host = Host::new(100);
    let _runtime = runtime();
    let [owner, other] = [(); 2].map(|()| host.create_renderer(64, 64));
    let puppet = load_textured_puppet(owner);
    let field = owner.cast::<*mut c_void>();
    // SAFETY: どちらも生きていて、先頭の欄は上流のハンドルである。
    let (upstream_owner, upstream_puppet) =
        unsafe { (field.read(), puppet.cast::<*mut c_void>().read()) };

    // 上流が後始末の途中で止まったときと同じく、shim の控えだけが消える。
    // SAFETY: `owner` は生きている。上流は NULL の Renderer を断る。
    unsafe { field.write(ptr::null_mut()) };
    assert_eq!(unload(puppet), NICX_FAILURE);
    // SAFETY: `owner` は生きていて、元の値を戻す。
    unsafe { field.write(upstream_owner) };
    host.take_calls();

    assert_eq!(load(other), NICX_FAILURE);

    // SAFETY: 上流は、知らないハンドルの中身を読まずに断る。
    let result = unsafe { njgUnloadPuppet(upstream_owner, upstream_puppet) };
    assert_eq!(result, 0, "the failed load unloaded the puppet");
    assert_eq!(host.take_calls(), [Call::Release(100)]);
    for renderer in [owner, other] {
        assert_eq!(destroy(renderer.cast()), NICX_OK);
    }
}

fn unload_behind_the_shim(renderer: *mut NicxRenderer, puppet: *mut NicxPuppet) {
    // SAFETY: どちらも生きていて、`NicxRenderer` と `NicxPuppet` の先頭の欄は上流のハンドルである。
    let result = unsafe {
        njgUnloadPuppet(
            renderer.cast::<*mut c_void>().read(),
            puppet.cast::<*mut c_void>().read(),
        )
    };
    assert_eq!(result, 0);
}

unsafe extern "C" {
    fn njgUnloadPuppet(renderer: *mut c_void, puppet: *mut c_void) -> c_int;
}
