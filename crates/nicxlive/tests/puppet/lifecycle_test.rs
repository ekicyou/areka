//! Renderer の生成と後始末・スレッドの持ち主・`close`。

use std::panic::{AssertUnwindSafe, catch_unwind};

use nicxlive::{
    Error, HostError, RenderTargets, Renderer, RendererConfig, TextureDesc, TextureHandle,
    TextureHost, TextureStats,
};

use crate::common::{CountingHost, runtime_lock};

fn config(viewport_width: u32, viewport_height: u32) -> RendererConfig {
    RendererConfig {
        viewport_width,
        viewport_height,
    }
}

fn renderer(host: &CountingHost) -> Renderer<CountingHost> {
    Renderer::new(config(320, 240), host.clone()).unwrap()
}

/// 別のスレッドで Renderer を作って手放した結果。
fn create_on_another_thread() -> Result<(), Error> {
    std::thread::spawn(|| Renderer::new(config(320, 240), CountingHost::default()).map(drop))
        .join()
        .unwrap()
}

/// 前の Renderer が全部後始末されていれば、別のスレッドが実行時を持てる。
#[track_caller]
fn assert_runtime_is_over() {
    create_on_another_thread().unwrap();
}

const NO_TARGETS: RenderTargets = RenderTargets {
    render: None,
    composite: None,
    blend: None,
    viewport_width: 0,
    viewport_height: 0,
};

#[test]
fn dropped_renderer_is_cleaned_up() {
    let _lock = runtime_lock();
    let host = CountingHost::default();
    let renderer = renderer(&host);
    assert_eq!(renderer.render_targets().unwrap(), NO_TARGETS);
    assert_eq!(renderer.texture_stats(), TextureStats::default());

    drop(renderer);
    assert!(!host.is_shared());
    assert_eq!(host.stats().created, host.stats().released);
    assert_runtime_is_over();
}

#[test]
fn renderer_dropped_by_a_panic_is_cleaned_up() {
    let _lock = runtime_lock();
    let host = CountingHost::default();
    let result = catch_unwind(AssertUnwindSafe(|| {
        let _renderer = renderer(&host);
        panic!("while a renderer lives");
    }));
    assert!(result.is_err());
    assert!(!host.is_shared());
    assert_runtime_is_over();
}

#[test]
fn viewport_sides_must_fit() {
    let _lock = runtime_lock();
    let largest = i32::MAX as u32;
    for (width, height) in [
        (0, 1),
        (1, 0),
        (largest + 1, 1),
        (1, largest + 1),
        (1, u32::MAX),
    ] {
        let host = CountingHost::default();
        assert!(
            matches!(
                Renderer::new(config(width, height), host.clone()),
                Err(Error::InvalidArgument { .. })
            ),
            "{width}x{height}"
        );
        assert!(!host.is_shared());
    }
    assert_runtime_is_over();
    for (width, height) in [(1, 1), (largest, largest)] {
        Renderer::new(config(width, height), CountingHost::default()).unwrap();
    }
}

#[test]
fn renderers_live_together_and_end_in_any_order() {
    let _lock = runtime_lock();
    for first_ends_first in [true, false] {
        let hosts = [CountingHost::default(), CountingHost::default()];
        let mut first = renderer(&hosts[0]);
        let second = renderer(&hosts[1]);

        first
            .host_mut()
            .create(&TextureDesc {
                width: 1,
                height: 1,
                channels: 4,
                mip_levels: 1,
                format: 4,
                render_target: false,
                stencil: false,
            })
            .unwrap();
        assert_eq!(first.host().stats().created, 1);
        assert_eq!(second.host().stats().created, 0);

        let (ended, left) = if first_ends_first {
            (first, second)
        } else {
            (second, first)
        };
        drop(ended);
        assert!(matches!(
            create_on_another_thread(),
            Err(Error::OtherThread)
        ));
        assert_eq!(left.render_targets().unwrap(), NO_TARGETS);
        drop(left);
        assert_runtime_is_over();
    }
}

#[test]
fn another_thread_is_refused_while_a_renderer_lives() {
    let _lock = runtime_lock();
    let renderer = renderer(&CountingHost::default());
    assert!(matches!(
        create_on_another_thread(),
        Err(Error::OtherThread)
    ));
    assert_eq!(renderer.render_targets().unwrap(), NO_TARGETS);
    drop(renderer);
    assert_runtime_is_over();
}

#[test]
fn close_returns_the_host_and_the_statistics() {
    let _lock = runtime_lock();
    let host = CountingHost::default();
    let (closed, stats) = renderer(&host).close().unwrap();
    assert_eq!(stats, TextureStats::default());
    assert!(host.is_shared());
    drop(closed);
    assert!(!host.is_shared());
    assert_runtime_is_over();
}

/// 手放されるときに、持っている別の Renderer を閉じるか手放すホスト。
struct Nested {
    inner: Option<Renderer<CountingHost>>,
    close: bool,
}

impl Drop for Nested {
    fn drop(&mut self) {
        let inner = self.inner.take().unwrap();
        if self.close {
            assert!(matches!(inner.close(), Err(Error::Reentrant { .. })));
        }
    }
}

impl TextureHost for Nested {
    fn create(&mut self, _: &TextureDesc) -> Result<TextureHandle, HostError> {
        unreachable!()
    }

    fn update(
        &mut self,
        _: TextureHandle,
        _: &[u8],
        _: u32,
        _: u32,
        _: u32,
    ) -> Result<(), HostError> {
        unreachable!()
    }

    fn release(&mut self, _: TextureHandle) {}
}

#[test]
fn renderer_that_ends_inside_the_clean_up_of_another_is_cleaned_up() {
    let _lock = runtime_lock();
    for close in [false, true] {
        let host = CountingHost::default();
        let nested = Nested {
            inner: Some(renderer(&host)),
            close,
        };
        drop(Renderer::new(config(1, 1), nested).unwrap());
        assert!(!host.is_shared(), "close: {close}");
        assert_runtime_is_over();
    }
}
