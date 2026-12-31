//! Renderer の生成・後始末と、描き先の情報。

use std::any::Any;
use std::fs;
use std::mem::{self, ManuallyDrop};
use std::panic::{catch_unwind, resume_unwind};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::slice;

use nicxlive_sys::{
    NICX_BUFFER_DEFORM, NICX_BUFFER_UVS, NICX_BUFFER_VERTICES, NICX_EXCEPTION, NICX_OK, NicxPuppet,
    NicxRenderTargets, NicxRenderer, NicxResult, nicx_frame_begin, nicx_frame_commands,
    nicx_frame_emit, nicx_frame_flush, nicx_frame_indices, nicx_frame_shared_buffer,
    nicx_puppet_load_memory, nicx_puppet_set_scale, nicx_puppet_set_translation, nicx_puppet_tick,
    nicx_puppet_unload, nicx_renderer_create, nicx_renderer_destroy, nicx_renderer_render_targets,
};

use crate::error::{Error, Result, check, check_clean_up};
use crate::frame::Frame;
use crate::gate::{Call, RuntimeShare, clean_up, contain, enter};
use crate::host::{HostBridge, HostFailure, TextureHandle, TextureHost, TextureStats, size};
use crate::log::TARGET;
use crate::puppet::{Puppet, PuppetMut, PuppetRef};

/// Renderer の作り方。
///
/// How to create a [`Renderer`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RendererConfig {
    /// viewport の幅（画素）。1 以上で、`i32` に収まる値。
    ///
    /// The width of the viewport in pixels, from 1 to `i32::MAX`.
    pub viewport_width: u32,
    /// viewport の高さ（画素）。1 以上で、`i32` に収まる値。
    ///
    /// The height of the viewport in pixels, from 1 to `i32::MAX`.
    pub viewport_height: u32,
}

/// 描き先のテクスチャと、最後に始めたフレームの viewport。最初のフレームの前は、全部が無いか 0 である。
///
/// The render target textures and the viewport of the last frame that was begun. Before the first frame, everything
/// is `None` or 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RenderTargets {
    /// 描き先。
    ///
    /// The main render target.
    pub render: Option<TextureHandle>,
    /// 合成の描き先。
    ///
    /// The texture for compositing.
    pub composite: Option<TextureHandle>,
    /// ブレンドの描き先。
    ///
    /// The texture for blending. The bundled nicxlive always gives `None`.
    pub blend: Option<TextureHandle>,
    /// viewport の幅（画素）。
    ///
    /// The width of the viewport in pixels.
    pub viewport_width: u32,
    /// viewport の高さ（画素）。
    ///
    /// The height of the viewport in pixels.
    pub viewport_height: u32,
}

/// nicxlive の Renderer。手放すと後始末される。
///
/// A frame is [`begin_frame`](Self::begin_frame), [`tick`](Self::tick) and
/// [`with_commands`](Self::with_commands), in this order, also without a puppet; another order gives
/// [`Error::CallOrder`]. Parameters can be moved at any time outside the command window, and the next tick uses
/// them. Loading or unloading a puppet ends a frame that was begun.
///
/// The renderer becomes unusable after [`Error::Host`] or a panic of the host from any operation, and after
/// [`Error::Exception`] from a tick or from making the commands. Only [`close`](Self::close), dropping it,
/// [`texture_stats`](Self::texture_stats), [`host`](Self::host) and [`host_mut`](Self::host_mut) are left then,
/// and every other operation on it and its puppet gives [`Error::Poisoned`]. The tables of the puppet can still
/// be read.
///
/// Several renderers can live at the same time, all on one thread: while a renderer lives, creating one on
/// another thread gives [`Error::OtherThread`].
///
/// A renderer that is dropped inside a host callback is cleaned up when the running call ends. A failure
/// while dropping, a panic of the host included, is only logged.
///
/// A renderer stays on its thread, even when its host could move:
///
/// ```
/// # use nicxlive::{Renderer, TextureHost};
/// fn share<H: TextureHost + Send + Sync + 'static>(host: H) {
///     std::thread::scope(|scope| {
///         scope.spawn(|| _ = &host);
///     });
///     std::thread::spawn(move || drop(host));
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use nicxlive::{Renderer, TextureHost};
/// fn share<H: TextureHost + Send + Sync + 'static>(renderer: Renderer<H>) {
///     std::thread::spawn(move || drop(renderer));
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use nicxlive::{Renderer, TextureHost};
/// fn share<H: TextureHost + Send + Sync + 'static>(renderer: Renderer<H>) {
///     std::thread::scope(|scope| {
///         scope.spawn(|| _ = &renderer);
///     });
/// }
/// ```
pub struct Renderer<H: TextureHost + 'static> {
    /// `None` only after `close` or `drop` took it.
    native: Option<Native<H>>,
}

impl<H: TextureHost + 'static> Renderer<H> {
    /// Renderer を作る。
    ///
    /// Creates a renderer. nicxlive starts with the first renderer and ends with the last one.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidArgument`] for a viewport side that is 0 or does not fit in an `i32`, and
    /// [`Error::OtherThread`] while another thread has a renderer. [`Error::Reentrant`] inside a host callback
    /// or a command window. [`Error::Native`] or [`Error::Exception`] when nicxlive fails. The host is dropped
    /// then.
    pub fn new(config: RendererConfig, host: H) -> Result<Self> {
        let (width, height) = viewport(config.viewport_width, config.viewport_height)?;
        let _call = enter("Renderer::new")?;
        Ok(Self {
            native: Some(Native::create(width, height, host)?),
        })
    }

    /// ファイルからパペット（INP か INX）を読む。拡張子は見ない。
    ///
    /// Loads a puppet (INP or INX) from a file, whatever its extension is.
    ///
    /// See [`load_bytes`](Self::load_bytes).
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when the file cannot be read, and the errors of [`load_bytes`](Self::load_bytes). The file
    /// is not read when the renderer has a puppet already.
    ///
    /// # Panics
    ///
    /// As [`load_bytes`](Self::load_bytes).
    pub fn load_file(&mut self, path: impl AsRef<Path>) -> Result<PuppetMut<'_>> {
        let call = self.enter_load("Renderer::load_file")?;
        let bytes = fs::read(path)?;
        finish(call, self.native_mut().load(&bytes, Puppet::read))
    }

    /// ファイルの中身のバイト列からパペット（INP か INX）を読む。
    ///
    /// Loads a puppet (INP or INX) from the content of a file.
    ///
    /// A renderer holds one puppet. Make a renderer for each puppet, or [`unload`](Self::unload) the first one.
    ///
    /// # Errors
    ///
    /// [`Error::CallOrder`] when the renderer has a puppet already; that puppet stays. [`Error::Native`] for
    /// bytes that are not a readable puppet; the renderer can load again. [`Error::Reentrant`] inside a host
    /// callback or a command window. [`Error::Host`] when the host fails: every texture that it made for the
    /// puppet is released, and the renderer is unusable.
    ///
    /// # Panics
    ///
    /// Continues a panic of the host, after the same clean-up.
    pub fn load_bytes(&mut self, bytes: &[u8]) -> Result<PuppetMut<'_>> {
        let call = self.enter_load("Renderer::load_bytes")?;
        finish(call, self.native_mut().load(bytes, Puppet::read))
    }

    /// 後始末でない操作の入口。
    fn enter(&self, op: &'static str) -> Result<Call> {
        let call = enter(op)?;
        if self.native().stage == Stage::Poisoned {
            return Err(Error::Poisoned);
        }
        Ok(call)
    }

    fn enter_load(&self, op: &'static str) -> Result<Call> {
        let call = self.enter(op)?;
        if self.native().puppet.is_some() {
            return Err(Error::CallOrder {
                op,
                state: "the renderer already has a puppet",
            });
        }
        Ok(call)
    }

    /// パペットを後始末する。無ければ何もしない。
    ///
    /// Unloads the puppet; does nothing without one.
    ///
    /// The renderer can load another puppet afterwards.
    ///
    /// # Errors
    ///
    /// [`Error::Reentrant`] inside a host callback or a command window: the puppet stays. A failure of nicxlive
    /// is returned too, but the puppet is gone all the same.
    ///
    /// # Panics
    ///
    /// Continues a panic of the host, after the puppet is unloaded. The renderer is unusable then.
    pub fn unload(&mut self) -> Result<()> {
        let call = self.enter("Renderer::unload")?;
        let native = self.native_mut();
        let Some(puppet) = native.puppet.take() else {
            return Ok(());
        };
        native.stage = Stage::Idle;
        let result = native.unload(puppet.handle());
        finish(call, native.settle("nicx_puppet_unload", result))
    }

    /// 読み込んだパペットを、読むだけの形で借りる。
    ///
    /// Borrows the loaded puppet for reading.
    pub fn puppet(&self) -> Option<PuppetRef<'_>> {
        self.native().puppet.as_ref().map(PuppetRef)
    }

    /// 読み込んだパペットを、書ける形で借りる。
    ///
    /// Borrows the loaded puppet for moving it.
    pub fn puppet_mut(&mut self) -> Option<PuppetMut<'_>> {
        self.native_mut().puppet.as_mut().map(PuppetMut)
    }

    /// フレームを始める。途中のフレームが在れば、それを捨てる。
    ///
    /// Begins a frame, and drops an unfinished one. Dropping a frame after its tick can lose drawing: see the
    /// [crate documentation](crate#drawing).
    ///
    /// The host makes the render targets again when the viewport differs from the last frame.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidArgument`] for a viewport side that is 0 or does not fit in an `i32`; nothing changes
    /// then. [`Error::Reentrant`] inside a host callback or a command window, and [`Error::Native`] or
    /// [`Error::Exception`] when nicxlive fails. [`Error::Host`] when the host fails: the renderer is unusable
    /// then.
    ///
    /// # Panics
    ///
    /// Continues a panic of the host. The renderer is unusable then.
    pub fn begin_frame(&mut self, viewport_width: u32, viewport_height: u32) -> Result<()> {
        let call = self.enter("Renderer::begin_frame")?;
        let (width, height) = viewport(viewport_width, viewport_height)?;
        let native = self.native_mut();
        // The old frame is gone even when the new one fails.
        native.stage = Stage::Idle;
        // SAFETY: the renderer is alive on this thread, and `&mut self` rules out a borrow from the bridge.
        let result = unsafe { nicx_frame_begin(native.renderer, width, height) };
        let begun = native.settle("nicx_frame_begin", result);
        if begun.is_ok() {
            native.stage = Stage::Begun;
        }
        finish(call, begun)
    }

    /// パペットを経過秒だけ進める。パペットが無ければ、フレームの段だけを進める。
    ///
    /// Advances the puppet by the elapsed seconds. Without a puppet, only the step of the frame changes.
    ///
    /// Each puppet has its own clock: it starts at 0 when the puppet is loaded, and ticks of other puppets do not move
    /// it.
    ///
    /// # Errors
    ///
    /// [`Error::CallOrder`] unless [`begin_frame`](Self::begin_frame) was the last step, and
    /// [`Error::InvalidArgument`] for a time that is negative or not finite; nothing changes then.
    /// [`Error::Reentrant`] inside a host callback or a command window, and [`Error::Native`] or
    /// [`Error::Exception`] when nicxlive fails.
    pub fn tick(&mut self, delta_seconds: f64) -> Result<()> {
        let op = "Renderer::tick";
        let _call = self.enter(op)?;
        let native = self.native_mut();
        if native.stage != Stage::Begun {
            return Err(Error::CallOrder {
                op,
                state: "`begin_frame` must come right before it",
            });
        }
        if !(delta_seconds.is_finite() && delta_seconds >= 0.0) {
            return Err(Error::InvalidArgument {
                what: "the time must be finite and not negative",
            });
        }
        if let Some(puppet) = &native.puppet {
            let (handle, scale, translation) = (puppet.handle(), puppet.scale, puppet.translation);
            if let Some([x, y]) = scale {
                // SAFETY: the puppet is alive on this thread, and `&mut self` rules out a borrow from the bridge.
                let result = unsafe { nicx_puppet_set_scale(handle, x, y) };
                native.check_frame("nicx_puppet_set_scale", result)?;
            }
            if let Some([x, y]) = translation {
                // SAFETY: as above.
                let result = unsafe { nicx_puppet_set_translation(handle, x, y) };
                native.check_frame("nicx_puppet_set_translation", result)?;
            }
            // SAFETY: as above. None of the three functions calls the host, so there is no failure of it to take.
            let result = unsafe { nicx_puppet_tick(handle, delta_seconds) };
            native.check_frame("nicx_puppet_tick", result)?;
        }
        native.stage = Stage::Ticked;
        Ok(())
    }

    /// 命令の窓を開く。描画の命令を作り、`f` に借用で渡し、`f` から戻るか panic したらフレームを終える。
    ///
    /// Opens the command window: makes the drawing commands and lends them to `f`. The frame is over when `f` returns or
    /// panics.
    ///
    /// Inside `f`, every operation of every renderer and puppet that needs nicxlive gives [`Error::Reentrant`],
    /// and a renderer that is dropped is cleaned up right after the window. Return
    /// [`Frame::to_owned`] to use the commands later.
    ///
    /// # Errors
    ///
    /// [`Error::CallOrder`] unless [`tick`](Self::tick) was the last step. [`Error::Reentrant`] inside a host
    /// callback or a command window. [`Error::Native`] when nicxlive fails, also when a command of a broken model
    /// points outside of the shared buffers; the frame is over then, and the next one can begin, but the drawing of
    /// its dynamic composites is lost (see the [crate documentation](crate#drawing)). [`Error::Exception`] when
    /// nicxlive throws and [`Error::Host`] when the host fails; the renderer is unusable then. `f` is not called after
    /// any of these.
    ///
    /// If nicxlive cannot end the frame after `f`, its error replaces the result of `f`. When `f` panicked, that
    /// error is only logged.
    ///
    /// # Panics
    ///
    /// Continues a panic of `f`, after the frame is ended. Continues a panic of the host while nicxlive makes the
    /// commands, too; `f` is not called and the renderer is unusable then.
    ///
    /// # Examples
    ///
    /// ```
    /// # use nicxlive::{OwnedFrame, Renderer, Result, TextureHost};
    /// fn frame<H: TextureHost + 'static>(renderer: &mut Renderer<H>) -> Result<OwnedFrame> {
    ///     renderer.begin_frame(320, 240)?;
    ///     renderer.tick(1.0 / 60.0)?;
    ///     let mut indices = Vec::new();
    ///     renderer.with_commands(|frame, _host| {
    ///         indices = frame.indices().to_vec();
    ///         frame.to_owned()
    ///     })
    /// }
    /// ```
    ///
    /// The borrows cannot leave the window, neither as a result nor through a variable:
    ///
    /// ```compile_fail
    /// # use nicxlive::{Renderer, TextureHost};
    /// fn frame<H: TextureHost + 'static>(renderer: &mut Renderer<H>) {
    ///     _ = renderer.with_commands(|frame, _| frame.indices());
    /// }
    /// ```
    ///
    /// ```compile_fail
    /// # use nicxlive::{Renderer, TextureHost};
    /// fn frame<H: TextureHost + 'static>(renderer: &mut Renderer<H>) {
    ///     _ = renderer.with_commands(|_, host| host);
    /// }
    /// ```
    ///
    /// ```compile_fail,E0521
    /// # use nicxlive::{Renderer, TextureHost};
    /// fn frame<H: TextureHost + 'static>(renderer: &mut Renderer<H>) {
    ///     let mut indices = &[][..];
    ///     _ = renderer.with_commands(|frame, _| indices = frame.indices());
    /// }
    /// ```
    ///
    /// ```compile_fail,E0521
    /// # use nicxlive::{Renderer, TextureHost};
    /// fn frame<H: TextureHost + 'static>(renderer: &mut Renderer<H>) {
    ///     let mut first = None;
    ///     _ = renderer.with_commands(|frame, _| first = frame.commands().next());
    /// }
    /// ```
    ///
    /// Nor can `f` use the renderer itself:
    ///
    /// ```compile_fail,E0500
    /// # use nicxlive::{Renderer, TextureHost};
    /// fn frame<H: TextureHost + 'static>(renderer: &mut Renderer<H>) {
    ///     _ = renderer.with_commands(|_, _| _ = renderer.host_mut());
    /// }
    /// ```
    pub fn with_commands<R>(&mut self, f: impl FnOnce(&Frame<'_>, &mut H) -> R) -> Result<R> {
        let op = "Renderer::with_commands";
        // Declared first, so the clean-ups that wait for the end of the window run after the flush.
        let call = self.enter(op)?;
        let native = self.native_mut();
        if native.stage != Stage::Ticked {
            return Err(Error::CallOrder {
                op,
                state: "`tick` must come right before it",
            });
        }
        native.stage = Stage::Idle;
        let emitted = match native.emit() {
            Ok(emitted) => emitted,
            Err(stop) => return finish(call, Err(stop)),
        };
        let frame = emitted.frame()?;
        let host = native.bridge.host_mut();
        let result = call.window(|| f(&frame, host));
        emitted.flush()?;
        Ok(result)
    }

    /// 描き先の情報を返す。
    ///
    /// Gives the render targets.
    ///
    /// # Errors
    ///
    /// [`Error::Reentrant`] inside a host callback or a command window, and [`Error::Native`] or
    /// [`Error::Exception`] when nicxlive fails.
    pub fn render_targets(&self) -> Result<RenderTargets> {
        let _call = self.enter("Renderer::render_targets")?;
        let mut targets = NicxRenderTargets {
            render: 0,
            composite: 0,
            blend: 0,
            viewport_width: 0,
            viewport_height: 0,
        };
        // SAFETY: the renderer is alive on this thread, and `targets` is writable. The function does not call
        // the host, so a borrow from `host` may be alive.
        let result = unsafe { nicx_renderer_render_targets(self.native().renderer, &mut targets) };
        check("nicx_renderer_render_targets", result)?;
        Ok(RenderTargets {
            render: TextureHandle::from_native(targets.render),
            composite: TextureHandle::from_native(targets.composite),
            blend: TextureHandle::from_native(targets.blend),
            viewport_width: size(targets.viewport_width),
            viewport_height: size(targets.viewport_height),
        })
    }

    /// ホストが受けたテクスチャの統計を返す。
    ///
    /// Gives the numbers of textures that the host created and released.
    pub fn texture_stats(&self) -> TextureStats {
        self.native().bridge.stats()
    }

    /// ホストを借りる。
    ///
    /// Borrows the host.
    pub fn host(&self) -> &H {
        self.native().bridge.host()
    }

    /// ホストを書き換えられる形で借りる。
    ///
    /// Borrows the host for changing it.
    ///
    /// Do not swap it with the host of another renderer: see the [crate documentation](crate#textures).
    pub fn host_mut(&mut self) -> &mut H {
        self.native_mut().bridge.host_mut()
    }

    /// 後始末を済ませて、ホストと最後の統計を返す。
    ///
    /// Cleans up, and gives back the host and the last numbers of textures.
    ///
    /// Failures of nicxlive during the clean-up are logged, and the host is returned all the same.
    ///
    /// # Errors
    ///
    /// [`Error::Reentrant`] inside a host callback or a command window: the renderer is then cleaned up as by a
    /// drop.
    ///
    /// # Panics
    ///
    /// Continues a panic of the host during the clean-up, after everything is cleaned up.
    pub fn close(mut self) -> Result<(H, TextureStats)> {
        let call = enter("Renderer::close")?;
        let native = self.native.take().expect(TAKEN_AT_THE_END);
        let (host, stats, panic) = native.destroy();
        drop(call);
        if let Some(payload) = panic {
            // A host that panics when dropped would end the process during the unwinding.
            contain(|| drop(host));
            resume_unwind(payload);
        }
        Ok((host, stats))
    }

    fn native(&self) -> &Native<H> {
        self.native.as_ref().expect(TAKEN_AT_THE_END)
    }

    fn native_mut(&mut self) -> &mut Native<H> {
        self.native.as_mut().expect(TAKEN_AT_THE_END)
    }
}

/// 操作を止めた物。
enum Stop {
    Error(Error),
    Host(HostFailure),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Error(error)
    }
}

/// 呼び出しを終えて、結果を呼び手へ渡す。ホストの panic は、呼び出しが終わった後で続ける。
fn finish<T>(call: Call, result: core::result::Result<T, Stop>) -> Result<T> {
    drop(call);
    match result {
        Ok(value) => Ok(value),
        Err(Stop::Error(error)) => Err(error),
        Err(Stop::Host(HostFailure::Error(error))) => Err(Error::Host(error)),
        Err(Stop::Host(HostFailure::Panic(payload))) => resume_unwind(payload),
    }
}

fn viewport(width: u32, height: u32) -> Result<(i32, i32)> {
    match (i32::try_from(width), i32::try_from(height)) {
        (Ok(width @ 1..), Ok(height @ 1..)) => Ok((width, height)),
        _ => Err(Error::InvalidArgument {
            what: "the viewport sides must be from 1 to i32::MAX",
        }),
    }
}

const TAKEN_AT_THE_END: &str = "only `close` and `drop` take it";

impl<H: TextureHost + 'static> Drop for Renderer<H> {
    fn drop(&mut self) {
        let Some(native) = self.native.take() else {
            return;
        };
        clean_up(move || {
            let (_host, _, panic) = native.destroy();
            if let Some(payload) = panic {
                let text = payload
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                    .unwrap_or("(no text)");
                tracing::error!(target: TARGET, "the texture host panicked during a clean-up: {text}");
                // Dropping the payload could panic again.
                mem::forget(payload);
            }
        });
    }
}

/// フレームの段。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Idle,
    /// `begin_frame` が済んだ。
    Begun,
    /// `tick` が済んだ。
    Ticked,
    /// 後始末だけを受ける。[`Native::poison`] だけが入れる。
    Poisoned,
}

/// shim の Renderer と、それより長く生きる物。後始末は [`destroy`](Self::destroy) だけが行う。
///
/// The fields after `renderer` are in the order in which they must go.
struct Native<H> {
    renderer: *mut NicxRenderer,
    stage: Stage,
    puppet: Option<Puppet>,
    bridge: HostBridge<H>,
    _share: RuntimeShare,
}

impl<H: TextureHost> Native<H> {
    /// Call it inside a [`Call`](crate::gate::Call).
    fn create(width: i32, height: i32, host: H) -> Result<Self> {
        let share = RuntimeShare::acquire()?;
        let bridge = HostBridge::new(host);
        let mut renderer = null_mut();
        // SAFETY: the share keeps the runtime alive on this thread. The relays get the bridge of the same `H`,
        // which outlives the native renderer: only `destroy` frees it, after the native renderer.
        let result = unsafe {
            nicx_renderer_create(
                width,
                height,
                bridge.user_data(),
                Some(HostBridge::<H>::create),
                Some(HostBridge::<H>::update),
                Some(HostBridge::<H>::release),
                &mut renderer,
            )
        };
        check("nicx_renderer_create", result)?;
        Ok(Self {
            renderer,
            stage: Stage::Idle,
            puppet: None,
            bridge,
            _share: share,
        })
    }

    /// パペットを読み、`read` で表を作る。表を作れなければ、パペットを後始末する。
    ///
    /// Call it inside a [`Call`] and without a puppet.
    fn load(
        &mut self,
        bytes: &[u8],
        read: unsafe fn(*mut NicxPuppet) -> Result<Puppet>,
    ) -> core::result::Result<PuppetMut<'_>, Stop> {
        self.stage = Stage::Idle;
        let mut handle = null_mut();
        // SAFETY: the renderer is alive on this thread, `bytes` is readable, and `&mut self` rules out a borrow
        // from the bridge.
        let result = unsafe {
            nicx_puppet_load_memory(self.renderer, bytes.as_ptr(), bytes.len(), &mut handle)
        };
        if result == NICX_OK && self.bridge.has_failure() {
            // Before the failure is taken: a release can panic, too.
            let unloaded = self.unload(handle);
            contain(|| check_clean_up("nicx_puppet_unload", unloaded));
        }
        self.settle("nicx_puppet_load_memory", result)?;
        // A `tracing` subscriber can panic in `read`, and the shim must not keep the puppet then, either.
        // SAFETY: the puppet was just loaded on this thread.
        let failure = match catch_unwind(|| unsafe { read(handle) }) {
            Ok(Ok(puppet)) => return Ok(PuppetMut(self.puppet.insert(puppet))),
            Ok(Err(error)) => Ok(error),
            // Dropping the payload could panic again.
            Err(payload) => Err(ManuallyDrop::new(payload)),
        };
        let unloaded = self.unload(handle);
        self.take_host_failure("nicx_puppet_unload", unloaded)?;
        contain(|| check_clean_up("nicx_puppet_unload", unloaded));
        match failure {
            Ok(error) => Err(error.into()),
            Err(payload) => resume_unwind(ManuallyDrop::into_inner(payload)),
        }
    }

    /// Renderer とその Puppet を、後始末だけを受ける状態にする。
    fn poison(&mut self) {
        self.stage = Stage::Poisoned;
        if let Some(puppet) = &mut self.puppet {
            puppet.poisoned = true;
        }
    }

    /// ホストを呼びうる shim の呼び出しの [`check`]。
    fn settle(&mut self, op: &'static str, result: NicxResult) -> core::result::Result<(), Stop> {
        self.take_host_failure(op, result)?;
        Ok(check(op, result)?)
    }

    /// 控えたホストの失敗が在れば、後始末だけを受ける状態にして返す。shim の失敗より先で、それはログへ流すだけにする。
    fn take_host_failure(
        &mut self,
        op: &'static str,
        result: NicxResult,
    ) -> core::result::Result<(), Stop> {
        let Some(failure) = self.bridge.take_failure() else {
            return Ok(());
        };
        self.poison();
        // A panic of the `tracing` subscriber must not replace the failure.
        contain(|| _ = check(op, result));
        Err(Stop::Host(failure))
    }

    /// 命令を取り出す。失敗しても Flush する。
    ///
    /// Call it inside a [`Call`], once after each tick.
    fn emit(&mut self) -> core::result::Result<Emitted, Stop> {
        let emitted = Emitted(self.renderer);
        // SAFETY: the renderer is alive on this thread, the count is writable, and `&mut self` rules out a
        // borrow from the bridge.
        let result = unsafe { nicx_frame_emit(self.renderer, &mut 0) };
        self.take_host_failure("nicx_frame_emit", result)?;
        self.check_frame("nicx_frame_emit", result)?;
        Ok(emitted)
    }

    /// Tick と取り出しの [`check`]。C++ の例外は、上流の状態を途中で止めている。
    fn check_frame(&mut self, op: &'static str, result: NicxResult) -> Result<()> {
        if result == NICX_EXCEPTION {
            // Before `check`: a `tracing` subscriber can panic there.
            self.poison();
        }
        check(op, result)
    }

    /// パペットを後始末する。結果の値に関係なく、ハンドルは使えなくなる。
    ///
    /// Call it inside a [`Call`] with the living puppet of this renderer.
    fn unload(&mut self, puppet: *mut NicxPuppet) -> NicxResult {
        // SAFETY: the shim refuses a handle that it does not know, this is the thread of the renderer, and
        // `&mut self` rules out a borrow from the bridge.
        unsafe { nicx_puppet_unload(puppet) }
    }

    /// 後始末で控えたホストの panic を取り出す。控えた誤りはログへ流す。
    fn take_panic(&mut self) -> Option<Box<dyn Any + Send>> {
        match self.bridge.take_failure()? {
            HostFailure::Panic(payload) => Some(payload),
            HostFailure::Error(error) => {
                tracing::error!(target: TARGET, "the texture host failed during a clean-up: {error}");
                None
            }
        }
    }

    /// 後始末を済ませ、ホスト・最後の統計・ホストの panic を返す。ほかの失敗はログへ流すだけにする。
    ///
    /// Call it inside a [`Call`](crate::gate::Call).
    fn destroy(mut self) -> (H, TextureStats, Option<Box<dyn Any + Send>>) {
        // SAFETY: the renderer is alive on this thread, and `self` rules out a borrow from the bridge. The
        // puppet is unloaded by the same function.
        let result = unsafe { nicx_renderer_destroy(self.renderer) };
        // A panic of the `tracing` subscriber must not replace the one of the host.
        contain(|| check_clean_up("nicx_renderer_destroy", result));
        let panic = self.take_panic();
        let stats = self.bridge.stats();
        (self.bridge.into_host(), stats, panic)
    }
}

/// 取り出しの結果。手放すと Flush する。
///
/// The [`Call`] that made it stays until it is gone, so no other call replaces the result.
struct Emitted(*mut NicxRenderer);

impl Emitted {
    fn frame(&self) -> Result<Frame<'_>> {
        let renderer = self.0;
        // SAFETY: the renderer is alive on this thread and the outputs are writable. The shim gives as many
        // elements as it counts, 2 for each vertex, and they stay until the flush, which ends `self`.
        unsafe {
            let buffer = |which| {
                read("nicx_frame_shared_buffer", 2, |data, count| {
                    nicx_frame_shared_buffer(renderer, which, data, count)
                })
            };
            Frame::new(
                read("nicx_frame_commands", 1, |data, count| {
                    nicx_frame_commands(renderer, data, count)
                })?,
                read("nicx_frame_indices", 1, |data, count| {
                    nicx_frame_indices(renderer, data, count)
                })?,
                [
                    buffer(NICX_BUFFER_VERTICES)?,
                    buffer(NICX_BUFFER_UVS)?,
                    buffer(NICX_BUFFER_DEFORM)?,
                ],
            )
        }
    }

    fn flush(self) -> Result<()> {
        check("nicx_frame_flush", ManuallyDrop::new(self).end())
    }

    fn end(&self) -> NicxResult {
        // SAFETY: the renderer is alive on this thread. The function does not call the host.
        unsafe { nicx_frame_flush(self.0) }
    }
}

impl Drop for Emitted {
    fn drop(&mut self) {
        let result = self.end();
        // This can run during a panic, and a `tracing` subscriber can panic too.
        contain(|| check_clean_up("nicx_frame_flush", result));
    }
}

/// shim の列を借りる。`width` は、数えた 1 つぶんの要素の数。
///
/// # Safety
///
/// `get` gives a pointer to `count * width` elements that live for `'a`, or NULL with 0.
unsafe fn read<'a, T>(
    op: &'static str,
    width: usize,
    get: impl FnOnce(&mut *const T, &mut usize) -> NicxResult,
) -> Result<&'a [T]> {
    let (mut data, mut count) = (null(), 0);
    check(op, get(&mut data, &mut count))?;
    if count == 0 {
        return Ok(&[]);
    }
    // SAFETY: the caller promises it.
    Ok(unsafe { slice::from_raw_parts(data, count * width) })
}

#[cfg(test)]
#[path = "renderer_tests.rs"]
mod tests;
