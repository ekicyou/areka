use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::fmt::Debug;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use nicxlive_sys::{
    NICX_OK, NicxTextureDesc, nicx_frame_commands, nicx_puppet_unload, nicx_runtime_init,
    nicx_runtime_term,
};
use tracing::field::Field;

use super::*;
use crate::error::HostError;
use crate::frame::Command;
use crate::gate::tests::runtime_lock;
use crate::host::TextureDesc;
use crate::puppet::PartId;

#[path = "test_model.rs"]
mod test_model;
use test_model::{part, small_model};

/// 今在るハンドルの一覧。ホストが消えた後も見られる。
type Living = Rc<RefCell<Vec<TextureHandle>>>;

#[derive(Default)]
struct Host {
    living: Living,
    created: usize,
    /// 作成をこの文の誤りで断る。
    refuse: Option<&'static str>,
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
        if let Some(text) = self.refuse {
            return Err(text.into());
        }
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
    let mut renderer = Renderer::new(CONFIG, host).unwrap();
    renderer.begin_frame(64, 32).unwrap();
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

/// 実行時を作り直す。shim はハンドルを忘れるので、その後の Flush と破棄を断る。
///
/// Hold the lock and own the runtime, and do not read a frame afterwards.
fn restart_runtime() {
    // SAFETY: the lock and the owner keep the other threads out of nicxlive.
    unsafe {
        assert_eq!(nicx_runtime_term(), NICX_OK);
        assert_eq!(nicx_runtime_init(), NICX_OK);
    }
}

#[test]
fn host_panic_leaves_close_when_the_shim_fails_and_the_subscriber_panics() {
    let _lock = runtime_lock();
    let (renderer, living) = renderer_with_targets(Some(Box::new(|| panic_any("release"))));
    // SAFETY: the bridge is alive on this thread, and nothing borrows from it.
    unsafe { HostBridge::<Host>::release(renderer.native().bridge.user_data(), 999) };
    restart_runtime();
    let closed = catch_unwind(AssertUnwindSafe(|| {
        tracing::subscriber::with_default(panicking_subscriber(), || renderer.close().map(drop))
    }));
    assert_eq!(closed.unwrap_err().downcast_ref(), Some(&"release"));
    assert_eq!(Rc::strong_count(&living), 1);
    assert_runtime_is_over();
}

#[test]
fn shim_failure_in_the_clean_up_does_not_stop_it() {
    let _lock = runtime_lock();
    for close in [true, false] {
        let renderer = Renderer::new(CONFIG, Host::default()).unwrap();
        restart_runtime();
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
    small_model(1, &[])
}

#[test]
fn puppet_whose_tables_cannot_be_read_is_unloaded() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(None);
    let call = enter("load").unwrap();
    let loaded = renderer.native_mut().load(&textured_model(), |_| {
        Err(Error::InvalidArgument { what: "tables" })
    });
    let loaded = finish(call, loaded).map(drop);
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
fn host_panic_in_the_unload_after_unreadable_tables_comes_before_their_error() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(Some(Box::new(|| panic_any("release"))));
    let loaded = catch_unwind(AssertUnwindSafe(|| {
        let call = enter("load").unwrap();
        let loaded = renderer.native_mut().load(&textured_model(), |_| {
            Err(Error::InvalidArgument { what: "tables" })
        });
        finish(call, loaded).map(drop)
    }));
    assert_eq!(loaded.unwrap_err().downcast_ref(), Some(&"release"));
    assert_eq!(living.borrow().len(), 2);
    assert_poisoned(renderer.begin_frame(64, 32));
    renderer.host_mut().release = None;
    renderer.close().unwrap();
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn subscriber_panic_while_the_tables_are_read_leaves_no_puppet() {
    let _lock = runtime_lock();
    for host_panics in [false, true] {
        let (mut renderer, living) = renderer_with_targets(None);
        if host_panics {
            renderer.host_mut().release = Some(Box::new(|| panic_any("release")));
        }
        let loaded = catch_unwind(AssertUnwindSafe(|| {
            let call = enter("load").unwrap();
            let subscriber = OnEvent(move |event| {
                if host_panics && *event.metadata().level() == tracing::Level::ERROR {
                    panic_any(PanicsWhenDropped);
                }
                panic_any("subscriber")
            });
            let loaded = tracing::subscriber::with_default(subscriber, || {
                renderer.native_mut().load(&textured_model(), |_| {
                    check("tables", NICX_EXCEPTION)?;
                    unreachable!("the subscriber panics")
                })
            });
            finish(call, loaded).map(drop)
        }));
        let expected = if host_panics { "release" } else { "subscriber" };
        assert_eq!(loaded.unwrap_err().downcast_ref(), Some(&expected));
        assert_eq!(living.borrow().len(), 2);

        renderer.host_mut().release = None;
        if host_panics {
            assert_poisoned(renderer.load_bytes(&textured_model()));
        } else {
            renderer.load_bytes(&textured_model()).unwrap();
        }
        renderer.close().unwrap();
        assert!(living.borrow().is_empty());
        assert_runtime_is_over();
    }
}

#[test]
fn first_subscriber_panic_reaches_the_caller_when_the_unload_after_it_fails_too() {
    let _lock = runtime_lock();
    let (mut renderer, living) = renderer_with_targets(None);
    let events = AtomicUsize::new(0);
    let subscriber = OnEvent(move |event| {
        if *event.metadata().level() == tracing::Level::ERROR {
            panic_any(events.fetch_add(1, Ordering::Relaxed) + 1);
        }
    });
    let loaded = catch_unwind(AssertUnwindSafe(|| {
        let call = enter("load").unwrap();
        let loaded = tracing::subscriber::with_default(subscriber, || {
            renderer.native_mut().load(&textured_model(), |handle| {
                // SAFETY: the puppet was just loaded on this thread, and nothing borrows from the bridge. The
                // shim refuses the handle from now on without reading it.
                assert_eq!(unsafe { nicx_puppet_unload(handle) }, NICX_OK);
                check("tables", NICX_EXCEPTION)?;
                unreachable!("the subscriber panics")
            })
        });
        finish(call, loaded).map(drop)
    }));
    assert_eq!(loaded.unwrap_err().downcast_ref(), Some(&1_usize));
    assert_eq!(living.borrow().len(), 2);

    renderer.load_bytes(&textured_model()).unwrap();
    renderer.close().unwrap();
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

#[test]
fn host_panic_goes_on_after_the_call_is_over() {
    let _lock = runtime_lock();
    let unwinding = Rc::new(Cell::new(None));
    let seen = unwinding.clone();
    let (mut renderer, living) = renderer_with_targets(Some(Box::new(move || {
        let seen = seen.clone();
        clean_up(move || seen.set(Some(std::thread::panicking())));
        panic_any("release")
    })));
    renderer.load_bytes(&textured_model()).unwrap();
    let unloaded = catch_unwind(AssertUnwindSafe(|| renderer.unload()));
    assert_eq!(unloaded.unwrap_err().downcast_ref(), Some(&"release"));
    assert_eq!(unwinding.get(), Some(false));
    assert!(renderer.puppet().is_none());
    assert_eq!(living.borrow().len(), 2);

    assert_poisoned(renderer.unload());
    renderer.host_mut().release = None;
    renderer.close().unwrap();
    assert!(living.borrow().is_empty());
    assert_runtime_is_over();
}

type Operation = fn(&mut Renderer<Host>) -> Result<()>;

/// ホストを呼びうる操作と、その手前まで進める操作。
const OPERATIONS: [(&str, Operation, Operation); 4] = [
    (
        "load",
        |_| Ok(()),
        |renderer| renderer.load_bytes(&textured_model()).map(drop),
    ),
    (
        "unload",
        |renderer| renderer.load_bytes(&textured_model()).map(drop),
        Renderer::unload,
    ),
    ("begin", |_| Ok(()), |renderer| renderer.begin_frame(64, 32)),
    (
        "window",
        |renderer| renderer.tick(0.0),
        |renderer| renderer.with_commands(|_, _| panic!("the window must stay closed")),
    ),
];

#[test]
fn host_failure_comes_before_the_failure_of_the_same_shim_call() {
    let _lock = runtime_lock();
    for (name, prepare, operation) in OPERATIONS {
        for (panics, subscriber_panics) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let (mut renderer, _) = renderer_with_targets(None);
            prepare(&mut renderer).unwrap();
            let alone = without_upstream(&mut renderer, operation);
            assert!(
                matches!(alone, Err(Error::Native { .. } | Error::Exception { .. })),
                "{name}: {alone:?}"
            );
            drop(renderer);

            let (mut renderer, _) = renderer_with_targets(None);
            prepare(&mut renderer).unwrap();
            fail_host(&mut renderer);
            if panics {
                renderer.host_mut().release = Some(Box::new(|| panic_any("release")));
                let user_data = renderer.native().bridge.user_data();
                // SAFETY: the bridge is alive on this thread, and nothing borrows from it.
                unsafe { HostBridge::<Host>::release(user_data, 999) };
            }

            let result = catch_unwind(AssertUnwindSafe(|| {
                let mut run = || without_upstream(&mut renderer, operation);
                if subscriber_panics {
                    tracing::subscriber::with_default(panicking_subscriber(), run)
                } else {
                    run()
                }
            }));
            match result {
                Ok(result) => assert!(
                    matches!(&result, Err(Error::Host(source)) if source.to_string() == "no memory")
                        && !panics,
                    "{name}: {result:?}"
                ),
                Err(payload) => {
                    assert_eq!(payload.downcast_ref(), Some(&"release"), "{name}");
                    assert!(panics, "{name}");
                }
            }
            assert_poisoned(renderer.begin_frame(64, 32));
            renderer.host_mut().release = None;
            renderer.close().unwrap();
            assert_runtime_is_over();
        }
    }
}

/// 次の shim の呼び出しの中で作成を断ったときと同じ失敗を、中継に控えさせる。
fn fail_host(renderer: &mut Renderer<Host>) {
    renderer.host_mut().refuse = Some("no memory");
    let desc = NicxTextureDesc {
        width: 1,
        height: 1,
        channels: 4,
        mip_levels: 1,
        format: 4,
        render_target: 0,
        stencil: 0,
    };
    let user_data = renderer.native().bridge.user_data();
    // SAFETY: the bridge is alive on this thread, nothing borrows from it, and `desc` is valid.
    assert_eq!(unsafe { HostBridge::<Host>::create(user_data, &desc) }, 0);
}

/// 出来事を受けるたびに panic する、`tracing` の受け手。
fn panicking_subscriber() -> impl tracing::Subscriber {
    OnEvent(|_| panic_any("subscriber"))
}

/// 出来事を関数へ渡す、`tracing` の受け手。
struct OnEvent<F: Fn(&tracing::Event<'_>) + Send + Sync + 'static>(F);

impl<F: Fn(&tracing::Event<'_>) + Send + Sync + 'static> tracing::Subscriber for OnEvent<F> {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        self.0(event);
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

#[test]
fn host_error_left_for_the_clean_up_is_logged() {
    let _lock = runtime_lock();
    let (mut renderer, _) = renderer_with_targets(None);
    fail_host(&mut renderer);
    let events = Arc::<Mutex<Vec<_>>>::default();
    let seen = events.clone();
    let recorder = OnEvent(move |event| {
        let (target, level) = (event.metadata().target(), *event.metadata().level());
        event.record(&mut |field: &Field, value: &dyn Debug| {
            let text = format!("{field}={value:?}");
            seen.lock().unwrap().push((target, level, text));
        });
    });
    tracing::subscriber::with_default(recorder, || renderer.close().map(drop)).unwrap();
    let text = "message=the texture host failed during a clean-up: no memory";
    assert_eq!(
        *events.lock().unwrap(),
        [("nicxlive::native", tracing::Level::ERROR, text.to_owned())]
    );
}

#[test]
fn exception_leaves_only_the_clean_up_when_the_subscriber_panics() {
    let _lock = runtime_lock();
    let tick: Operation = |renderer| renderer.tick(0.0);
    let window = OPERATIONS[3].2;
    for in_tick in [true, false] {
        let (mut renderer, living) = renderer_with_targets(None);
        renderer.load_bytes(&textured_model()).unwrap();
        renderer.begin_frame(64, 32).unwrap();
        if !in_tick {
            renderer.tick(0.0).unwrap();
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            tracing::subscriber::with_default(panicking_subscriber(), || {
                without_upstream(&mut renderer, if in_tick { tick } else { window })
            })
        }));
        assert_eq!(result.unwrap_err().downcast_ref(), Some(&"subscriber"));
        assert_poisoned(renderer.begin_frame(64, 32));
        assert_poisoned(renderer.puppet_mut().unwrap().set_scale(2.0, 2.0));
        assert_eq!(renderer.close().unwrap().1.current, 0);
        assert!(living.borrow().is_empty());
        assert_runtime_is_over();
    }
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

#[test]
fn real_frame_with_empty_meshes_is_readable_and_a_broken_index_is_refused() {
    const TRIANGLE: &str = r#""mesh":{"verts":[1,2,3,4,5,6],"uvs":[0.5,0.25,1,0,0,1],"indices":[2,0,1],"origin":[7,8]},"#;
    const NO_VERTICES: &str = r#""mesh":{"verts":[],"uvs":[],"indices":[],"origin":[0,0]},"#;
    const NO_INDICES: &str = r#""mesh":{"verts":[9,8],"uvs":[1,1],"indices":[],"origin":[0,0]},"#;
    let _lock = runtime_lock();

    let positions = with_first_frame(
        &[NO_VERTICES, "", TRIANGLE, NO_INDICES, TRIANGLE],
        |frame| {
            assert_eq!(frame.vertices().vertex_count(), 7);
            let parts = frame.commands().map(|command| match command {
                Command::DrawPart(part) => part,
                _ => panic!("only parts are drawn"),
            });
            let rows = parts.zip([1, 2, 3, 4, 5]).map(|(part, id)| {
                assert_eq!(part.part_id(), PartId(id));
                assert_eq!(part.textures(), [Some(handle(103)), None, None]);
                let triangle = [3, 5].contains(&id);
                assert_eq!(part.renderable(), triangle);
                if triangle {
                    assert_eq!(part.origin(), [7.0, 8.0]);
                    assert!(part.uvs().eq([[0.5, 0.25], [1.0, 0.0], [0.0, 1.0]]));
                    assert_eq!(part.indices(), [2, 0, 1]);
                } else {
                    assert!(part.indices().is_empty());
                }
                assert!(part.deforms().eq(part.positions().map(|_| [0.0; 2])));
                part.positions().collect::<Vec<_>>()
            });
            rows.collect::<Vec<_>>()
        },
    )
    .unwrap();
    let triangle = vec![[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]];
    assert_eq!(
        positions,
        [vec![], vec![], triangle.clone(), vec![[9.0, 8.0]], triangle]
    );

    // No shared buffer has any element.
    assert_eq!(
        with_first_frame(&[NO_VERTICES], |frame| frame.len()).unwrap(),
        1
    );

    let broken = TRIANGLE.replace("[2,0,1]", "[2,0,60000]");
    assert!(matches!(
        with_first_frame(&[TRIANGLE, &broken], |_| panic!("the window must stay closed")),
        Err(Error::Native { message, .. }) if message.contains("command 1 has an index")
    ));
    assert_runtime_is_over();
}

/// `model_with_parts` の最初のフレームを `read` に渡す。
fn with_first_frame<R>(meshes: &[&str], read: impl FnOnce(&Frame<'_>) -> R) -> Result<R> {
    let (mut renderer, _) = renderer_with_targets(None);
    renderer.load_bytes(&model_with_parts(meshes)).unwrap();
    advance(&mut renderer);
    let result = renderer.with_commands(|frame, _| read(frame));
    assert_flushed(&renderer);
    result
}

fn advance(renderer: &mut Renderer<Host>) {
    renderer.begin_frame(64, 32).unwrap();
    renderer.tick(0.0).unwrap();
}

/// 取り出しの結果がもう読めないこと。
#[track_caller]
fn assert_flushed(renderer: &Renderer<Host>) {
    assert_eq!(emitted_commands(renderer.native().renderer), 0);
}

/// 今読める命令の数。
fn emitted_commands(renderer: *mut NicxRenderer) -> usize {
    let (mut data, mut count) = (null(), usize::MAX);
    // SAFETY: the outputs are writable, and the shim refuses a handle that it does not know.
    let result = unsafe { nicx_frame_commands(renderer, &mut data, &mut count) };
    assert_eq!(result, NICX_OK);
    count
}

/// `mesh` の欄の JSON ごとに、パーツを 1 つ持つモデル。番号は 1 から順に付く。
fn model_with_parts(meshes: &[&str]) -> Vec<u8> {
    let parts = (1..).zip(meshes).map(|(uuid, mesh)| part(uuid, 0, mesh));
    small_model(1, &parts.collect::<Vec<_>>())
}

const POINT: &str = r#""mesh":{"verts":[9,8],"uvs":[1,1],"indices":[],"origin":[0,0]},"#;

#[test]
fn frame_is_flushed_after_the_window_its_panic_and_a_host_failure() {
    let _lock = runtime_lock();
    let (mut renderer, _) = renderer_with_targets(None);
    renderer.load_bytes(&model_with_parts(&[POINT])).unwrap();
    let native = renderer.native().renderer;

    advance(&mut renderer);
    let readable = renderer.with_commands(|_, _| emitted_commands(native));
    assert_eq!(readable.unwrap(), 1);
    assert_flushed(&renderer);

    advance(&mut renderer);
    let deferred = Rc::new(Cell::new(usize::MAX));
    let seen = deferred.clone();
    let window =
        renderer.with_commands(|_, _| clean_up(move || seen.set(emitted_commands(native))));
    window.unwrap();
    assert_eq!(
        deferred.get(),
        0,
        "a deferred clean-up runs after the flush"
    );

    advance(&mut renderer);
    let result = catch_unwind(AssertUnwindSafe(|| {
        renderer.with_commands(|_, _| panic_any("window"))
    }));
    assert_eq!(result.unwrap_err().downcast_ref(), Some(&"window"));
    assert_flushed(&renderer);

    advance(&mut renderer);
    fail_host(&mut renderer);
    let result = renderer.with_commands(|_, _| panic!("the window must stay closed"));
    assert!(matches!(result, Err(Error::Host(_))));
    assert_flushed(&renderer);
}

#[test]
fn failed_flush_is_returned_but_does_not_replace_a_panic() {
    let _lock = runtime_lock();
    let (mut renderer, _) = renderer_with_targets(None);
    renderer.tick(0.0).unwrap();
    let result = renderer.with_commands(|_, _| restart_runtime());
    assert!(matches!(
        result,
        Err(Error::InvalidArgument {
            what: "nicx_frame_flush"
        })
    ));
    drop(renderer);

    let (mut renderer, _) = renderer_with_targets(None);
    renderer.tick(0.0).unwrap();
    let result = catch_unwind(AssertUnwindSafe(|| {
        renderer.with_commands(|_, _| {
            restart_runtime();
            panic_any("window")
        })
    }));
    assert_eq!(result.unwrap_err().downcast_ref(), Some(&"window"));
    drop(renderer);
    assert_runtime_is_over();
}

/// `work` の間、shim の Renderer から上流のハンドルを外す。Tick と取り出しは、それを探して例外を投げる。
fn without_upstream<R>(
    renderer: &mut Renderer<Host>,
    work: impl FnOnce(&mut Renderer<Host>) -> R,
) -> R {
    struct Restore(*mut *mut c_void, *mut c_void);
    impl Drop for Restore {
        fn drop(&mut self) {
            // SAFETY: `work` keeps the renderer alive, and this is the field that the handle came from.
            unsafe { self.0.write(self.1) };
        }
    }
    let field = renderer.native().renderer.cast::<*mut c_void>();
    // SAFETY: the renderer is alive on this thread, and its first field is the handle that nicxlive gave.
    let _restore = Restore(field, unsafe { field.replace(null_mut()) });
    work(renderer)
}

#[track_caller]
fn assert_poisoned<T>(result: Result<T>) {
    assert!(matches!(result.map(drop), Err(Error::Poisoned)));
}

#[test]
fn exception_in_a_tick_or_an_emit_leaves_only_the_clean_up() {
    let _lock = runtime_lock();
    for (in_tick, close) in [(true, true), (true, false), (false, true), (false, false)] {
        let (mut renderer, living) = renderer_with_targets(None);
        renderer.load_bytes(&textured_model()).unwrap();
        renderer.begin_frame(64, 32).unwrap();
        let (result, thrower) = if in_tick {
            let result = without_upstream(&mut renderer, |renderer| renderer.tick(0.0));
            (result, "nicx_puppet_tick")
        } else {
            renderer.tick(0.0).unwrap();
            let result = without_upstream(&mut renderer, |renderer| {
                renderer.with_commands(|_, _| panic!("the window must stay closed"))
            });
            (result, "nicx_frame_emit")
        };
        assert!(
            matches!(
                &result,
                Err(Error::Exception { op, message }) if *op == thrower && !message.is_empty()
            ),
            "{result:?}"
        );

        assert_poisoned(renderer.begin_frame(64, 32));
        assert_poisoned(renderer.tick(0.0));
        assert_poisoned(renderer.with_commands(|_, _| panic!("the window must stay closed")));
        assert_poisoned(renderer.load_bytes(&textured_model()));
        assert_poisoned(renderer.load_file("no such puppet.inx"));
        assert_poisoned(renderer.unload());
        assert_poisoned(renderer.render_targets());
        let mut puppet = renderer.puppet_mut().unwrap();
        assert!(puppet.as_ref().params().is_empty());
        assert_poisoned(puppet.set_scale(2.0, 2.0));
        assert_poisoned(puppet.set_translation(2.0, 2.0));

        assert_eq!(living.borrow().len(), 3);
        assert_eq!(renderer.texture_stats().current, 3);
        assert_eq!(renderer.host().created, 3);
        renderer.host_mut().created = 0;
        if close {
            assert_eq!(renderer.close().unwrap().1.released, 3);
        } else {
            drop(renderer);
        }
        assert!(living.borrow().is_empty());
        assert_runtime_is_over();
    }
}
