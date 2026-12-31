//! Renderer の生成と破棄・描き先の情報・統計・テクスチャの呼び返し。

use std::ptr;

use nicxlive_sys::*;

use crate::support::*;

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
