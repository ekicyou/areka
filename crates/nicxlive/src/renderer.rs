//! Renderer の生成・後始末と、描き先の情報。

use std::any::Any;
use std::mem;
use std::panic::resume_unwind;
use std::ptr::null_mut;

use nicxlive_sys::{
    NicxRenderTargets, NicxRenderer, nicx_renderer_create, nicx_renderer_destroy,
    nicx_renderer_render_targets,
};

use crate::error::{Error, Result, check, check_clean_up};
use crate::gate::{RuntimeShare, clean_up, enter};
use crate::host::{HostBridge, HostFailure, TextureHandle, TextureHost, TextureStats, size};
use crate::log::TARGET;

/// Renderer の作り方。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RendererConfig {
    /// viewport の幅（画素）。1 以上で、`i32` に収まる値。
    pub viewport_width: u32,
    /// viewport の高さ（画素）。1 以上で、`i32` に収まる値。
    pub viewport_height: u32,
}

/// 描き先のテクスチャと、最後に始めたフレームの viewport。最初のフレームの前は、全部が無いか 0 である。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RenderTargets {
    /// 描き先。
    pub render: Option<TextureHandle>,
    /// 合成の描き先。
    pub composite: Option<TextureHandle>,
    /// ブレンドの描き先。
    pub blend: Option<TextureHandle>,
    /// viewport の幅（画素）。
    pub viewport_width: u32,
    /// viewport の高さ（画素）。
    pub viewport_height: u32,
}

/// nicxlive の Renderer。手放すと後始末される。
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
    /// # Errors
    ///
    /// [`Error::InvalidArgument`] for a viewport side that is 0 or does not fit in an `i32`, and
    /// [`Error::OtherThread`] while another thread has a renderer. The host is dropped then.
    pub fn new(config: RendererConfig, host: H) -> Result<Self> {
        let (Ok(width @ 1..), Ok(height @ 1..)) = (
            i32::try_from(config.viewport_width),
            i32::try_from(config.viewport_height),
        ) else {
            return Err(Error::InvalidArgument {
                what: "the viewport sides must be from 1 to i32::MAX",
            });
        };
        let _call = enter("Renderer::new")?;
        Ok(Self {
            native: Some(Native::create(width, height, host)?),
        })
    }

    /// 描き先の情報を返す。
    pub fn render_targets(&self) -> Result<RenderTargets> {
        let _call = enter("Renderer::render_targets")?;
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
    pub fn texture_stats(&self) -> TextureStats {
        self.native().bridge.stats()
    }

    /// ホストを借りる。
    pub fn host(&self) -> &H {
        self.native().bridge.host()
    }

    /// ホストを書き換えられる形で借りる。
    pub fn host_mut(&mut self) -> &mut H {
        self.native
            .as_mut()
            .expect(TAKEN_AT_THE_END)
            .bridge
            .host_mut()
    }

    /// 後始末を済ませて、ホストと最後の統計を返す。
    ///
    /// Failures of nicxlive during the clean-up are logged, and the host is returned all the same.
    ///
    /// # Errors
    ///
    /// [`Error::Reentrant`] inside a host callback: the renderer is then cleaned up as by a drop.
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
            drop(host);
            resume_unwind(payload);
        }
        Ok((host, stats))
    }

    fn native(&self) -> &Native<H> {
        self.native.as_ref().expect(TAKEN_AT_THE_END)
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

/// shim の Renderer と、それより長く生きる物。後始末は [`destroy`](Self::destroy) だけが行う。
///
/// The fields after `renderer` are in the order in which they must go.
struct Native<H> {
    renderer: *mut NicxRenderer,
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
            bridge,
            _share: share,
        })
    }

    /// 後始末を済ませ、ホスト・最後の統計・ホストの panic を返す。ほかの失敗はログへ流すだけにする。
    ///
    /// Call it inside a [`Call`](crate::gate::Call).
    fn destroy(mut self) -> (H, TextureStats, Option<Box<dyn Any + Send>>) {
        // SAFETY: the renderer is alive on this thread, and `self` rules out a borrow from the bridge. The
        // puppet is unloaded by the same function.
        let result = unsafe { nicx_renderer_destroy(self.renderer) };
        check_clean_up("nicx_renderer_destroy", result);
        let panic = match self.bridge.take_failure() {
            Some(HostFailure::Panic(payload)) => Some(payload),
            Some(HostFailure::Error(error)) => {
                tracing::error!(target: TARGET, "the texture host failed during a clean-up: {error}");
                None
            }
            None => None,
        };
        let stats = self.bridge.stats();
        (self.bridge.into_host(), stats, panic)
    }
}

#[cfg(test)]
#[path = "renderer_tests.rs"]
mod tests;
