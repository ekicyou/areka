use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::rc::Rc;

use nicxlive_sys::{
    NICX_BUFFER_DEFORM, NICX_BUFFER_UVS, NICX_BUFFER_VERTICES, NICX_OK, nicx_frame_begin,
    nicx_frame_commands, nicx_frame_emit, nicx_frame_indices, nicx_frame_shared_buffer,
    nicx_puppet_tick, nicx_puppet_unload, nicx_runtime_init, nicx_runtime_term,
};

use super::*;
use crate::error::HostError;
use crate::frame::{Command, Frame};
use crate::gate::tests::runtime_lock;
use crate::host::TextureDesc;
use crate::puppet::PartId;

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

#[test]
fn real_frame_with_empty_meshes_is_readable_and_a_broken_index_is_refused() {
    const TRIANGLE: &str = r#""mesh":{"verts":[1,2,3,4,5,6],"uvs":[0.5,0.25,1,0,0,1],"indices":[2,0,1],"origin":[7,8]},"#;
    const NO_VERTICES: &str = r#""mesh":{"verts":[],"uvs":[],"indices":[],"origin":[0,0]},"#;
    const NO_INDICES: &str = r#""mesh":{"verts":[9,8],"uvs":[1,1],"indices":[],"origin":[0,0]},"#;
    let _lock = runtime_lock();

    let positions = with_first_frame(
        &[NO_VERTICES, "", TRIANGLE, NO_INDICES, TRIANGLE],
        |frame| {
            let frame = frame.unwrap_or_else(|error| panic!("{error}"));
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
    );
    let triangle = vec![[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]];
    assert_eq!(
        positions,
        [vec![], vec![], triangle.clone(), vec![[9.0, 8.0]], triangle]
    );

    // No shared buffer has any element.
    with_first_frame(&[NO_VERTICES], |frame| {
        assert_eq!(frame.map(|frame| frame.len()).unwrap(), 1);
    });

    let broken = TRIANGLE.replace("[2,0,1]", "[2,0,60000]");
    with_first_frame(&[TRIANGLE, &broken], |frame| {
        assert!(matches!(
            frame,
            Err(Error::Native { message, .. }) if message.contains("command 1 has an index")
        ));
    });
    assert_runtime_is_over();
}

/// `model_with_parts` の最初のフレームを `read` に渡す。
fn with_first_frame<R>(meshes: &[&str], read: impl FnOnce(Result<Frame<'_>>) -> R) -> R {
    /// `width` は、数えた 1 つぶんの要素の数。
    ///
    /// # Safety
    ///
    /// `get` gives a pointer to `count * width` elements that live for `'a`, or NULL with 0.
    unsafe fn slice<'a, T>(
        width: usize,
        get: impl FnOnce(&mut *const T, &mut usize) -> NicxResult,
    ) -> &'a [T] {
        let (mut data, mut count) = (std::ptr::null(), 0);
        assert_eq!(get(&mut data, &mut count), NICX_OK);
        if count == 0 {
            return &[];
        }
        // SAFETY: the caller promises it.
        unsafe { std::slice::from_raw_parts(data, count * width) }
    }

    let (mut renderer, _) = renderer_with_targets(None);
    renderer.load_bytes(&model_with_parts(meshes)).unwrap();
    let native = renderer.native();
    let handle = native.puppet.as_ref().unwrap().handle();
    let renderer = native.renderer;
    let _call = enter("frame").unwrap();
    let mut count = 0;
    // SAFETY: the renderer and the puppet are alive on this thread, and nothing borrows from the bridge. The
    // result stays until the next change, which comes after `read`.
    unsafe {
        assert_eq!(nicx_puppet_tick(handle, 0.0), NICX_OK);
        assert_eq!(nicx_frame_emit(renderer, &mut count), NICX_OK);
        assert_eq!(count, meshes.len());
        read(Frame::new(
            slice(1, |data, count| nicx_frame_commands(renderer, data, count)),
            slice(1, |data, count| nicx_frame_indices(renderer, data, count)),
            [NICX_BUFFER_VERTICES, NICX_BUFFER_UVS, NICX_BUFFER_DEFORM].map(|which| {
                slice(2, |data, count| {
                    nicx_frame_shared_buffer(renderer, which, data, count)
                })
            }),
        ))
    }
}

/// `mesh` の欄の JSON ごとに、パーツを 1 つ持つモデル。番号は 1 から順に付く。
fn model_with_parts(meshes: &[&str]) -> Vec<u8> {
    let model = textured_model();
    let length = u32::from_be_bytes(model[8..12].try_into().unwrap()) as usize;
    let (json, rest) = model[12..].split_at(length);
    let parts: String = (1..)
        .zip(meshes)
        .map(|(uuid, mesh)| {
            format!(r#"{{"uuid":{uuid},"name":"Part","type":"Part","enabled":true,"zsort":0,"transform":{{"trans":[0,0,0],"rot":[0,0,0],"scale":[1,1]}},"lockToRoot":false,{mesh}"textures":[0],"blend_mode":"Normal","tint":[1,1,1],"screenTint":[0,0,0],"mask_threshold":0.5,"opacity":1}},"#)
        })
        .collect();
    let json = std::str::from_utf8(json).unwrap().replacen(
        r#""children":["#,
        &format!(r#""children":[{parts}"#),
        1,
    );
    let length = u32::try_from(json.len()).unwrap().to_be_bytes();
    [&model[..8], &length, json.as_bytes(), rest].concat()
}
