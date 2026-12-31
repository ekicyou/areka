use std::panic::panic_any;
use std::ptr::null;

use nicxlive_sys::{NicxCreateTextureFn, NicxReleaseTextureFn, NicxUpdateTextureFn};

use super::*;
use crate::gate::tests::runtime_lock;

const NATIVE_DESC: NicxTextureDesc = NicxTextureDesc {
    width: 11,
    height: 12,
    channels: 13,
    mip_levels: 14,
    format: -15,
    render_target: 1,
    stencil: 0,
};

const DESC: TextureDesc = TextureDesc {
    width: 11,
    height: 12,
    channels: 13,
    mip_levels: 14,
    format: -15,
    render_target: true,
    stencil: false,
};

fn handle(value: usize) -> TextureHandle {
    TextureHandle::new(NonZeroUsize::new(value).unwrap())
}

#[derive(PartialEq, Debug)]
enum Seen {
    Create(TextureDesc),
    Update(TextureHandle, Vec<u8>, [u32; 3]),
    Release(TextureHandle),
}

#[derive(Clone, Copy, Default)]
enum Act {
    #[default]
    Succeed,
    Fail(&'static str),
    Panic(&'static str),
    PanicTwice,
}

impl Act {
    fn run(self) -> core::result::Result<(), HostError> {
        match self {
            Act::Succeed => Ok(()),
            Act::Fail(text) => Err(text.into()),
            Act::Panic(text) => panic_any(text),
            Act::PanicTwice => panic_any(PanicsOnDrop),
        }
    }
}

struct PanicsOnDrop;

impl Drop for PanicsOnDrop {
    fn drop(&mut self) {
        panic!("the payload is dropped");
    }
}

/// 受けた物を記録し、決めたとおりに失敗するホスト。ハンドルは 101 から数える。
#[derive(Default)]
struct Host {
    seen: Vec<Seen>,
    handles: usize,
    create: Act,
    update: Act,
    release: Act,
}

impl TextureHost for Host {
    fn create(&mut self, desc: &TextureDesc) -> core::result::Result<TextureHandle, HostError> {
        self.seen.push(Seen::Create(*desc));
        self.create.run()?;
        self.handles += 1;
        Ok(handle(100 + self.handles))
    }

    fn update(
        &mut self,
        handle: TextureHandle,
        pixels: &[u8],
        width: u32,
        height: u32,
        channels: u32,
    ) -> core::result::Result<(), HostError> {
        let size = [width, height, channels];
        self.seen.push(Seen::Update(handle, pixels.to_vec(), size));
        self.update.run()
    }

    fn release(&mut self, handle: TextureHandle) {
        self.seen.push(Seen::Release(handle));
        self.release.run().unwrap();
    }
}

/// C++ の側。shim と同じく、`user_data` の写しと 3 つの関数の番地だけを持つ。
struct Native {
    user_data: *mut c_void,
    create: NicxCreateTextureFn,
    update: NicxUpdateTextureFn,
    release: NicxReleaseTextureFn,
}

impl Native {
    fn create(&self, desc: NicxTextureDesc) -> usize {
        // SAFETY: the bridge is alive, no borrow of its host is, and `desc` is valid during the call.
        unsafe { self.create.unwrap()(self.user_data, &desc) }
    }

    fn update(&self, handle: usize, pixels: &[u8]) {
        self.update_raw(handle, pixels.as_ptr(), pixels.len(), [21, 22, 23]);
    }

    fn update_raw(&self, handle: usize, data: *const u8, length: usize, size: [i32; 3]) {
        let [width, height, channels] = size;
        // SAFETY: as in `create`; the callers give NULL or the pointer and the length of one slice.
        unsafe {
            self.update.unwrap()(
                self.user_data,
                handle,
                data,
                length,
                width,
                height,
                channels,
            )
        }
    }

    fn release(&self, handle: usize) {
        // SAFETY: as in `create`.
        unsafe { self.release.unwrap()(self.user_data, handle) }
    }
}

fn connect(host: Host) -> (HostBridge<Host>, Native) {
    let bridge = HostBridge::new(host);
    let native = Native {
        user_data: bridge.user_data(),
        create: Some(HostBridge::<Host>::create),
        update: Some(HostBridge::<Host>::update),
        release: Some(HostBridge::<Host>::release),
    };
    (bridge, native)
}

fn stats(created: u64, released: u64, current: u64) -> TextureStats {
    TextureStats {
        created,
        released,
        current,
    }
}

fn error_text(failure: Option<HostFailure>) -> String {
    match failure {
        Some(HostFailure::Error(error)) => error.to_string(),
        Some(HostFailure::Panic(_)) => panic!("a panic is kept"),
        None => panic!("nothing is kept"),
    }
}

fn panic_text(failure: Option<HostFailure>) -> &'static str {
    match failure {
        Some(HostFailure::Panic(payload)) => payload.downcast_ref::<&str>().unwrap(),
        Some(HostFailure::Error(error)) => panic!("an error is kept: {error}"),
        None => panic!("nothing is kept"),
    }
}

/// 失敗を控えた後の中継が、解放だけをホストへ届ける。
fn assert_only_release_is_delivered(bridge: &mut HostBridge<Host>, native: &Native) {
    *bridge.host_mut() = Host::default();
    let before = bridge.stats();
    assert_eq!(native.create(NATIVE_DESC), 0);
    native.update(101, &[1]);
    native.release(101);
    assert_eq!(bridge.host().seen, [Seen::Release(handle(101))]);
    assert_eq!(bridge.stats().created, before.created);
    assert_eq!(bridge.stats().released, before.released + 1);
}

#[test]
fn description_reaches_the_host_and_its_handle_comes_back() {
    let (mut bridge, native) = connect(Host::default());
    assert_eq!(native.create(NATIVE_DESC), 101);
    let stencil = NicxTextureDesc {
        render_target: 0,
        stencil: 1,
        ..NATIVE_DESC
    };
    assert_eq!(native.create(stencil), 102);

    let expected = [
        Seen::Create(DESC),
        Seen::Create(TextureDesc {
            render_target: false,
            stencil: true,
            ..DESC
        }),
    ];
    assert_eq!(bridge.host().seen, expected);
    assert!(bridge.take_failure().is_none());
}

#[test]
fn update_and_release_reach_the_host() {
    let (mut bridge, native) = connect(Host::default());
    native.update(7, &[1, 2, 3]);
    native.release(8);
    let expected = [
        Seen::Update(handle(7), vec![1, 2, 3], [21, 22, 23]),
        Seen::Release(handle(8)),
    ];
    assert_eq!(bridge.host().seen, expected);
    assert!(bridge.take_failure().is_none());
}

#[test]
fn update_without_pixels_gives_an_empty_slice() {
    let (bridge, native) = connect(Host::default());
    native.update_raw(7, null(), 0, [0, 2, 4]);
    native.update_raw(7, null(), 9, [1, 2, 4]);
    native.update(7, &[]);
    let expected = [
        Seen::Update(handle(7), vec![], [0, 2, 4]),
        Seen::Update(handle(7), vec![], [1, 2, 4]),
        Seen::Update(handle(7), vec![], [21, 22, 23]),
    ];
    assert_eq!(bridge.host().seen, expected);
}

#[test]
fn negative_sizes_reach_the_host_as_zero() {
    let (bridge, native) = connect(Host::default());
    native.create(NicxTextureDesc {
        width: -1,
        ..NATIVE_DESC
    });
    native.update_raw(7, null(), 0, [i32::MAX, i32::MIN, 4]);
    let expected = [
        Seen::Create(TextureDesc { width: 0, ..DESC }),
        Seen::Update(handle(7), vec![], [i32::MAX as u32, 0, 4]),
    ];
    assert_eq!(bridge.host().seen, expected);
}

#[test]
fn zero_handle_does_not_reach_the_host() {
    let (mut bridge, native) = connect(Host::default());
    native.update(0, &[1]);
    native.release(0);
    assert_eq!(bridge.host().seen, []);
    assert_eq!(bridge.stats(), stats(0, 0, 0));
    assert!(bridge.take_failure().is_none());
}

#[test]
fn statistics_count_what_the_host_did() {
    let (mut bridge, native) = connect(Host::default());
    for _ in 0..3 {
        native.create(NATIVE_DESC);
    }
    native.release(102);
    assert_eq!(bridge.stats(), stats(3, 1, 2));

    bridge.host_mut().create = Act::Fail("full");
    assert_eq!(native.create(NATIVE_DESC), 0);
    assert_eq!(bridge.stats(), stats(3, 1, 2));
    native.release(101);
    native.release(103);
    assert_eq!(bridge.stats(), stats(3, 3, 0));
}

#[test]
fn error_of_create_or_update_is_kept_and_stops_the_calls() {
    for (create, update) in [
        (Act::Fail("broken"), Act::Succeed),
        (Act::Succeed, Act::Fail("broken")),
    ] {
        let (mut bridge, native) = connect(Host {
            create,
            update,
            ..Host::default()
        });
        let created = native.create(NATIVE_DESC);
        assert_eq!(created == 0, matches!(create, Act::Fail(_)));
        native.update(101, &[1]);

        assert_only_release_is_delivered(&mut bridge, &native);
        assert_eq!(error_text(bridge.take_failure()), "broken");
        assert!(bridge.take_failure().is_none());
        assert_only_release_is_delivered(&mut bridge, &native);
    }
}

#[test]
fn panic_of_each_callback_is_kept_and_stops_the_calls() {
    let on_create = Host {
        create: Act::Panic("boom"),
        ..Host::default()
    };
    let on_update = Host {
        update: Act::Panic("boom"),
        ..Host::default()
    };
    let on_release = Host {
        release: Act::Panic("boom"),
        ..Host::default()
    };
    for (host, created, expected) in [
        (on_create, 0, stats(0, 1, 0)),
        (on_update, 101, stats(1, 1, 0)),
        (on_release, 101, stats(1, 1, 0)),
    ] {
        let (mut bridge, native) = connect(host);
        assert_eq!(native.create(NATIVE_DESC), created);
        native.update(101, &[1]);
        native.release(101);
        assert_eq!(bridge.stats(), expected);

        assert_only_release_is_delivered(&mut bridge, &native);
        assert_eq!(panic_text(bridge.take_failure()), "boom");
        assert!(bridge.take_failure().is_none());
        assert_only_release_is_delivered(&mut bridge, &native);
    }
}

#[test]
fn first_panic_stays_when_the_releases_panic_too() {
    let (mut bridge, native) = connect(Host {
        update: Act::Panic("first"),
        release: Act::PanicTwice,
        ..Host::default()
    });
    native.create(NATIVE_DESC);
    native.create(NATIVE_DESC);
    native.update(101, &[1]);
    native.release(101);
    native.release(102);
    assert_eq!(bridge.stats(), stats(2, 2, 0));
    assert_eq!(panic_text(bridge.take_failure()), "first");
    assert!(bridge.take_failure().is_none());
}

#[test]
fn panic_comes_before_an_earlier_error() {
    let _lock = runtime_lock();
    let (mut bridge, native) = connect(Host {
        create: Act::Fail("error"),
        release: Act::Panic("panic"),
        ..Host::default()
    });
    native.create(NATIVE_DESC);
    native.release(101);
    assert_eq!(panic_text(bridge.take_failure()), "panic");
    assert!(bridge.take_failure().is_none());
}

#[test]
fn host_can_be_borrowed_between_the_calls_and_comes_back() {
    let (bridge, native) = connect(Host::default());
    let mut moved = Box::new(bridge);
    assert_eq!(moved.user_data(), native.user_data);

    native.create(NATIVE_DESC);
    moved.host_mut().handles = 200;
    assert_eq!(native.create(NATIVE_DESC), 301);
    assert_eq!(moved.host().seen.len(), 2);
    native.release(301);
    assert_eq!(moved.into_host().seen.len(), 3);
}

#[test]
fn bridge_drops_its_host_once() {
    struct Counted(std::rc::Rc<()>);
    impl TextureHost for Counted {
        fn create(&mut self, _: &TextureDesc) -> core::result::Result<TextureHandle, HostError> {
            unreachable!()
        }
        fn update(
            &mut self,
            _: TextureHandle,
            _: &[u8],
            _: u32,
            _: u32,
            _: u32,
        ) -> core::result::Result<(), HostError> {
            unreachable!()
        }
        fn release(&mut self, _: TextureHandle) {}
    }

    let count = std::rc::Rc::new(());
    drop(HostBridge::new(Counted(count.clone())));
    assert_eq!(std::rc::Rc::strong_count(&count), 1);

    let host = HostBridge::new(Counted(count.clone())).into_host();
    assert_eq!(std::rc::Rc::strong_count(&count), 2);
    drop(host.0);
    assert_eq!(std::rc::Rc::strong_count(&count), 1);
}
