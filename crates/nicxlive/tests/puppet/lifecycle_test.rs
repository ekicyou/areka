//! Renderer と Puppet の寿命・スレッドの持ち主・`close`。

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use nicxlive::{
    Error, HostError, ParamAxes, PuppetRef, RenderTargets, Renderer, RendererConfig, TextureDesc,
    TextureHandle, TextureHost, TextureStats,
};

use crate::common::{CountingHost, model, runtime_lock};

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

const ARCH_CHAN: &str = "Arch Chan Model.inp";

/// パラメータ 19 個とパーツ 33 個の表を持つこと。
#[track_caller]
fn assert_arch_chan(puppet: PuppetRef<'_>) {
    assert_eq!(puppet.params().len(), 19);
    assert_eq!(puppet.parts().len(), 33);
}

#[test]
fn loaded_puppet_has_its_tables() {
    let _lock = runtime_lock();
    let mut renderer = renderer(&CountingHost::default());
    let bytes = model(ARCH_CHAN);
    let loaded = renderer.load_bytes(&bytes).unwrap();
    drop(bytes);
    assert_arch_chan(loaded.as_ref());
    assert_arch_chan(renderer.puppet_mut().unwrap().as_ref());

    let puppet = renderer.puppet().unwrap();
    let (params, parts) = (puppet.params(), puppet.parts());
    let scalar = &params[5];
    assert_eq!(scalar.name, "Eye:: Left:: Open");
    assert_eq!(scalar.axes, ParamAxes::One);
    assert_eq!(
        (scalar.min[0], scalar.max[0], scalar.default[0]),
        (0.0, 1.2, 1.0)
    );
    let vec2 = &params[18];
    assert_eq!(vec2.name, "Mouth:: Open / Emotion");
    assert_eq!(vec2.axes, ParamAxes::Two);
    assert_eq!(
        (vec2.min, vec2.max, vec2.default),
        ([-1.0, 0.0], [1.0, 1.0], [0.0, 0.0])
    );
    for param in [scalar, vec2] {
        assert_eq!(puppet.param_key(&param.name).unwrap(), param.key);
    }

    let ids: HashSet<_> = parts.iter().map(|part| part.id).collect();
    assert_eq!(ids.len(), parts.len());
    let eyebrows: Vec<_> = parts
        .iter()
        .filter(|part| part.name == "Eyebrow")
        .map(|part| part.id.0)
        .collect();
    assert_eq!(eyebrows, [136481401, 3013389344]);
    for part in parts {
        assert_eq!(puppet.part_name(part.id), Some(part.name.as_str()));
    }

    let (params, parts) = (params.to_vec(), parts.to_vec());
    renderer.unload().unwrap();
    assert!(renderer.puppet().is_none());
    assert!(renderer.puppet_mut().is_none());
    renderer.unload().unwrap();
    let again = renderer.load_bytes(&model(ARCH_CHAN)).unwrap();
    assert_eq!(again.as_ref().params(), params);
    assert_eq!(again.as_ref().parts(), parts);
}

#[test]
fn textures_of_a_puppet_are_all_released() {
    let _lock = runtime_lock();
    let bytes = model(ARCH_CHAN);
    let loaded = || {
        let host = CountingHost::default();
        let mut renderer = renderer(&host);
        renderer.load_bytes(&bytes).unwrap();
        let stats = host.stats();
        assert!(stats.created > 0);
        assert_eq!(stats.current, stats.created);
        assert_eq!(renderer.texture_stats(), stats);
        (renderer, host)
    };
    #[track_caller]
    fn assert_all_released(stats: TextureStats, created: u64) {
        assert_eq!(
            stats,
            TextureStats {
                created,
                released: created,
                current: 0,
            }
        );
    }

    let (mut renderer, host) = loaded();
    let created = host.stats().created;
    renderer.unload().unwrap();
    assert_all_released(host.stats(), created);
    renderer.load_bytes(&bytes).unwrap();
    assert_eq!(host.stats().current, created);
    drop(renderer);
    assert_all_released(host.stats(), 2 * created);

    let (renderer, host) = loaded();
    let (_, stats) = renderer.close().unwrap();
    assert_all_released(stats, created);
    assert_all_released(host.stats(), created);
    assert_runtime_is_over();
}

#[test]
fn puppet_is_loaded_from_a_path_that_is_not_ascii() {
    let _lock = runtime_lock();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("人形の置き場");
    std::fs::create_dir_all(&folder).unwrap();
    let mut renderer = renderer(&CountingHost::default());
    for name in ["empty08.inx", "拡張子の無い写し"] {
        let path = folder.join(name);
        std::fs::write(&path, model("empty08.inx")).unwrap();
        let puppet = renderer.load_file(&path).unwrap();
        assert!(puppet.as_ref().parts().is_empty());
        renderer.unload().unwrap();
    }
}

#[test]
fn unreadable_puppets_give_an_error_and_leave_the_renderer_usable() {
    let _lock = runtime_lock();
    let host = CountingHost::default();
    let mut renderer = renderer(&host);
    let aka = model("Aka.inx");
    for bytes in [&[][..], &aka[..12], &aka[..aka.len() / 2]] {
        let loaded = renderer.load_bytes(bytes).map(drop);
        assert!(
            matches!(&loaded, Err(Error::Native { message, .. }) if !message.is_empty()),
            "{} bytes: {loaded:?}",
            bytes.len()
        );
        assert!(renderer.puppet().is_none());
        assert_eq!(host.stats().current, 0);
    }
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no such puppet.inx");
    assert!(matches!(
        renderer.load_file(missing).map(drop),
        Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound
    ));
    renderer.load_bytes(&aka).unwrap();
}

#[test]
fn second_puppet_is_refused() {
    let _lock = runtime_lock();
    let host = CountingHost::default();
    let mut renderer = renderer(&host);
    renderer.load_bytes(&model(ARCH_CHAN)).unwrap();
    let stats = host.stats();

    assert!(matches!(
        renderer.load_bytes(&model("empty08.inx")).map(drop),
        Err(Error::CallOrder { .. })
    ));
    // The file is not even looked for.
    assert!(matches!(
        renderer.load_file("no such puppet.inx").map(drop),
        Err(Error::CallOrder { .. })
    ));
    assert_arch_chan(renderer.puppet().unwrap());
    assert_eq!(host.stats(), stats);
}
