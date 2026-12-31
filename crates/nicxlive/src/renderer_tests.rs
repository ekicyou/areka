use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::rc::Rc;

use nicxlive_sys::{NICX_OK, nicx_frame_begin, nicx_runtime_init, nicx_runtime_term};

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
