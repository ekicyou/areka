use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::rc::Rc;

use nicxlive_sys::{
    NICX_OK, nicx_frame_begin, nicx_puppet_unload, nicx_runtime_init, nicx_runtime_term,
};

use super::*;
use crate::error::HostError;
use crate::gate::tests::runtime_lock;
use crate::host::TextureDesc;

/// 今在るハンドルの一覧。ホストが消えた後も見られる。
type Living = Rc<RefCell<Vec<TextureHandle>>>;

#[derive(Default)]
struct Host {
    living: Living,
    created: usize,
    release: Option<Box<dyn FnMut()>>,
    end: Option<PanicsWhenDropped>,
}

struct PanicsWhenDropped;

impl Drop for PanicsWhenDropped {
    fn drop(&mut self) {
        panic_any("drop");
    }
}

impl TextureHost for Host {
    fn create(&mut self, _: &TextureDesc) -> core::result::Result<TextureHandle, HostError> {
        self.created += 1;
        let handle = handle(100 + self.created);
        self.living.borrow_mut().push(handle);
        Ok(handle)
    }

    fn update(
        &mut self,
        _: TextureHandle,
        _: &[u8],
        _: u32,
        _: u32,
        _: u32,
    ) -> core::result::Result<(), HostError> {
        Ok(())
    }

    fn release(&mut self, handle: TextureHandle) {
        self.living.borrow_mut().retain(|living| *living != handle);
        if let Some(release) = &mut self.release {
            release();
        }
    }
}

fn handle(value: usize) -> TextureHandle {
    TextureHandle::new(NonZeroUsize::new(value).unwrap())
}

const CONFIG: RendererConfig = RendererConfig {
    viewport_width: 64,
    viewport_height: 32,
};

/// 描き先の 2 枚を持つ Renderer と、その一覧。
fn renderer_with_targets(release: Option<Box<dyn FnMut()>>) -> (Renderer<Host>, Living) {
    let living = Living::default();
    let host = Host {
        living: living.clone(),
        release,
        ..Host::default()
    };
    let renderer = Renderer::new(CONFIG, host).unwrap();
    let _call = enter("frame").unwrap();
    // SAFETY: the renderer is alive on this thread, and nothing borrows from its bridge.
    let result = unsafe { nicx_frame_begin(renderer.native().renderer, 64, 32) };
    assert_eq!(result, NICX_OK);
    assert_eq!(living.borrow().len(), 2);
    (renderer, living)
}

fn assert_runtime_is_over() {
    std::thread::spawn(|| Renderer::new(CONFIG, Host::default()).map(drop))
        .join()
        .unwrap()
        .unwrap();
}

#[test]
fn close_releases_the_textures_and_returns_the_last_numbers() {
    let _lock = runtime_lock();
    let (renderer, living) = renderer_with_targets(None);
    assert_eq!(
        renderer.render_targets().unwrap(),
        RenderTargets {
            render: Some(handle(101)),
            composite: Some(handle(102)),
            blend: None,
            viewport_width: 64,
            viewport_height: 32,
        }
    );
    let stats = |released| TextureStats {
        created: 2,
        released,
        current: 2 - released,
    };
    assert_eq!(renderer.texture_stats(), stats(0));

    let (host, last) = renderer.close().unwrap();
    assert_eq!(last, stats(2));
    assert_eq!(host.created, 2);
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn host_panic_leaves_close_but_not_drop() {
    let _lock = runtime_lock();
    let panics = || -> Option<Box<dyn FnMut()>> { Some(Box::new(|| panic_any("release"))) };

    let (renderer, living) = renderer_with_targets(panics());
    let closed = catch_unwind(AssertUnwindSafe(|| renderer.close().map(drop)));
    assert_eq!(closed.unwrap_err().downcast_ref(), Some(&"release"));
    assert!(living.borrow().is_empty());
    assert_eq!(Rc::strong_count(&living), 1);
    assert_runtime_is_over();

    let (renderer, living) = renderer_with_targets(panics());
    drop(renderer);
    assert!(living.borrow().is_empty());
    assert_eq!(Rc::strong_count(&living), 1);
    assert_runtime_is_over();
}

#[test]
fn release_panic_reaches_the_caller_when_the_host_also_panics_as_it_is_dropped() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(Some(Box::new(|| panic_any("release"))));
    renderer.host_mut().end = Some(PanicsWhenDropped);
    let closed = catch_unwind(AssertUnwindSafe(|| renderer.close().map(drop)));
    assert_eq!(closed.unwrap_err().downcast_ref(), Some(&"release"));
    assert!(living.borrow().is_empty());
    assert_eq!(Rc::strong_count(&living), 1);
    assert_runtime_is_over();
}

#[test]
fn renderer_dropped_in_a_host_callback_is_cleaned_up_after_the_call() {
    let _lock = runtime_lock();
    let (inner, inner_living) = renderer_with_targets(None);
    let mut inner = Some(inner);
    let seen = inner_living.clone();
    let (outer, outer_living) = renderer_with_targets(Some(Box::new(move || {
        drop(inner.take());
        assert_eq!(seen.borrow().len(), 2, "the clean-up waits for the call");
    })));

    // `close` hands on a failed assertion of the callback.
    outer.close().unwrap();
    assert!(outer_living.borrow().is_empty());
    assert!(inner_living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn close_inside_a_call_is_refused_and_cleans_up_later() {
    let _lock = runtime_lock();
    let (renderer, living) = renderer_with_targets(None);
    let call = enter("outer").unwrap();
    assert!(matches!(
        Renderer::new(CONFIG, Host::default()),
        Err(Error::Reentrant { .. })
    ));
    assert!(matches!(
        renderer.render_targets(),
        Err(Error::Reentrant { .. })
    ));
    assert!(matches!(renderer.close(), Err(Error::Reentrant { .. })));
    assert_eq!(living.borrow().len(), 2);
    drop(call);
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn failed_creation_leaves_nothing() {
    let _lock = runtime_lock();
    let living = Living::default();
    let host = Host {
        living: living.clone(),
        ..Host::default()
    };
    let call = enter("new").unwrap();
    assert!(matches!(
        Native::create(0, 32, host),
        Err(Error::InvalidArgument { .. })
    ));
    drop(call);
    assert_eq!(Rc::strong_count(&living), 1);
    assert_runtime_is_over();
}

#[test]
fn shim_failure_in_the_clean_up_does_not_stop_it() {
    let _lock = runtime_lock();
    for close in [true, false] {
        let renderer = Renderer::new(CONFIG, Host::default()).unwrap();
        // The restart drops the handles, so the shim refuses to destroy the renderer.
        // SAFETY: the lock and the owner keep the other threads out of nicxlive.
        unsafe {
            assert_eq!(nicx_runtime_term(), NICX_OK);
            assert_eq!(nicx_runtime_init(), NICX_OK);
        }
        if close {
            renderer.close().unwrap();
        } else {
            drop(renderer);
        }
        assert_runtime_is_over();
    }
}

/// テクスチャを 1 枚だけ持つモデル。
fn textured_model() -> Vec<u8> {
    // An uncompressed TGA of 2x1 with 32 bits per pixel.
    const TGA: [u8; 26] = [
        0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 8, 3, 2, 1, 4, 7, 6, 5, 8,
    ];
    let empty = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendors/puppet_models/empty08.inx"
    );
    let mut model = std::fs::read(empty).unwrap();
    assert!(model.ends_with(b"TEX_SECT\0\0\0\0"));
    model.truncate(model.len() - 4);
    model.extend(1_u32.to_be_bytes());
    model.extend(26_u32.to_be_bytes());
    model.push(1);
    model.extend(TGA);
    model
}

#[test]
fn puppet_whose_tables_cannot_be_read_is_unloaded() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(None);
    let call = enter("load").unwrap();
    let loaded = renderer.native_mut().load(&textured_model(), |_| {
        Err(Error::InvalidArgument { what: "tables" })
    });
    drop(call);
    assert!(matches!(
        loaded,
        Err(Error::InvalidArgument { what: "tables" })
    ));
    assert!(renderer.puppet().is_none());
    assert_eq!(renderer.host().created, 3);
    assert_eq!(living.borrow().len(), 2);

    renderer.load_bytes(&textured_model()).unwrap();
    assert_eq!(living.borrow().len(), 3);
    renderer.close().unwrap();
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn host_panic_in_an_unload_reaches_the_caller_after_the_unload() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(Some(Box::new(|| panic_any("release"))));
    renderer.load_bytes(&textured_model()).unwrap();
    let unloaded = catch_unwind(AssertUnwindSafe(|| renderer.unload()));
    assert_eq!(unloaded.unwrap_err().downcast_ref(), Some(&"release"));
    assert!(renderer.puppet().is_none());
    assert_eq!(living.borrow().len(), 2);

    renderer.unload().unwrap();
    renderer.host_mut().release = None;
    renderer.close().unwrap();
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn failed_unload_leaves_a_renderer_that_can_load_again() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(None);
    renderer.load_bytes(&textured_model()).unwrap();
    let handle = renderer.native().puppet.as_ref().unwrap().handle();
    // SAFETY: the puppet is alive on this thread, and nothing borrows from the bridge. The shim refuses the
    // handle from now on without reading it.
    assert_eq!(unsafe { nicx_puppet_unload(handle) }, NICX_OK);

    assert!(matches!(
        renderer.unload(),
        Err(Error::InvalidArgument { .. })
    ));
    assert!(renderer.puppet().is_none());
    renderer.unload().unwrap();
    renderer.load_bytes(&textured_model()).unwrap();
    assert_eq!(living.borrow().len(), 3);
    drop(renderer);
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn load_and_unload_inside_a_call_are_refused() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(None);
    renderer.load_bytes(&textured_model()).unwrap();
    let call = enter("outer").unwrap();
    assert!(matches!(renderer.unload(), Err(Error::Reentrant { .. })));
    assert!(matches!(
        renderer.load_bytes(&textured_model()).map(drop),
        Err(Error::Reentrant { .. })
    ));
    assert!(matches!(
        renderer.load_file("missing.inx").map(drop),
        Err(Error::Reentrant { .. })
    ));
    assert!(renderer.puppet().is_some());
    assert_eq!(living.borrow().len(), 3);
    drop(call);
    drop(renderer);
    assert_runtime_is_over();
}

#[test]
fn kept_scale_and_translation_end_with_their_puppet() {
    let _lock = runtime_lock();
    let (mut renderer, _) = renderer_with_targets(None);
    let mut puppet = renderer.load_bytes(&textured_model()).unwrap();
    puppet.set_scale(2.0, 3.0).unwrap();
    puppet.set_translation(4.0, 5.0).unwrap();
    let kept = |renderer: &Renderer<Host>| {
        let puppet = renderer.native().puppet.as_ref().unwrap();
        (puppet.scale, puppet.translation)
    };
    assert_eq!(kept(&renderer), (Some([2.0, 3.0]), Some([4.0, 5.0])));

    renderer.unload().unwrap();
    renderer.load_bytes(&textured_model()).unwrap();
    assert_eq!(kept(&renderer), (None, None));
}
