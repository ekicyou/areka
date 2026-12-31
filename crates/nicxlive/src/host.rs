//! テクスチャのホストの口と、C++ からの呼び返しをホストへ渡す中継（HostBridge）。

use std::any::Any;
use std::ffi::c_void;
use std::mem::{self, ManuallyDrop};
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::slice;

use nicxlive_sys::NicxTextureDesc;

use crate::error::HostError;
use crate::gate::contain;
use crate::log::TARGET;

/// 作るテクスチャの説明。
///
/// What [`TextureHost::create`] has to create.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TextureDesc {
    /// 幅（画素）。
    ///
    /// The width in pixels.
    pub width: u32,
    /// 高さ（画素）。
    ///
    /// The height in pixels.
    pub height: u32,
    /// チャネルの数。
    ///
    /// The number of channels, from 1 to 4. A model image with 2 channels is gray with alpha and is not converted.
    pub channels: u32,
    /// ミップの段数。
    ///
    /// The number of mip levels. nicxlive always gives 1.
    pub mip_levels: u32,
    /// nicxlive が渡す format の値。
    ///
    /// The format value of nicxlive. It is always the same number as [`channels`](Self::channels), from 1 to 4.
    pub format: i32,
    /// 描き先に使う印。
    ///
    /// Whether the commands draw into the texture. False for the images of the model.
    pub render_target: bool,
    /// ステンシルに使う印。
    ///
    /// Whether the texture is the stencil of a dynamic composite.
    pub stencil: bool,
}

/// ホストが決めるテクスチャのハンドル。0 は無い。
///
/// The number that the host gave to a texture. nicxlive returns it in the commands.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextureHandle(NonZeroUsize);

impl TextureHandle {
    /// ホストの番号からハンドルを作る。
    ///
    /// Makes a handle from a number of the host.
    pub const fn new(value: NonZeroUsize) -> Self {
        Self(value)
    }

    /// ホストの番号を返す。
    ///
    /// Gives the number of the host.
    pub const fn get(self) -> NonZeroUsize {
        self.0
    }

    /// shim の値から作る。0 は「無い」。
    pub(crate) fn from_native(value: u64) -> Option<Self> {
        // The value came from `get`, so it fits.
        NonZeroUsize::new(value as usize).map(Self)
    }
}

/// ホストが受けたテクスチャの統計。
///
/// The numbers of textures that the host created and released for one renderer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TextureStats {
    /// ホストが作成に成功した数。
    ///
    /// The number of creations that succeeded.
    pub created: u64,
    /// ホストへ解放を届けた数。
    ///
    /// The number of releases that the host was asked for.
    pub released: u64,
    /// 今在る数。
    ///
    /// The number of textures that exist now.
    pub current: u64,
}

/// nicxlive のテクスチャを、自分の GPU の資源として持つ側の口。
///
/// The [crate documentation](crate#textures) says when the functions are called and what they must not do.
///
/// After an error or a panic, only [`release`](Self::release) is called.
pub trait TextureHost {
    /// テクスチャを作り、そのハンドルを返す。
    ///
    /// The handle must differ from those of the other living textures and stay valid until it is released.
    fn create(&mut self, desc: &TextureDesc) -> core::result::Result<TextureHandle, HostError>;

    /// テクスチャの画素を書き換える。
    ///
    /// nicxlive fills a texture once, right after creating it, but not the two render targets of the frame.
    /// `pixels` has `width * height * channels` bytes, or is empty when nicxlive has no pixels to give. Each channel is
    /// 8 bits, and nicxlive does not premultiply the colors by the alpha.
    fn update(
        &mut self,
        handle: TextureHandle,
        pixels: &[u8],
        width: u32,
        height: u32,
        channels: u32,
    ) -> core::result::Result<(), HostError>;

    /// テクスチャを手放す。
    ///
    /// Each texture is released once, also after a failure.
    fn release(&mut self, handle: TextureHandle);
}

/// 呼び返しの中で起きた、C++ を越えさせずに控えた物。
pub(crate) enum HostFailure {
    Error(HostError),
    Panic(Box<dyn Any + Send>),
}

struct State<H> {
    host: H,
    created: u64,
    released: u64,
    /// Stays set after the kept values are taken.
    failed: bool,
    error: Option<HostError>,
    panic: Option<Box<dyn Any + Send>>,
}

impl<H: TextureHost> State<H> {
    fn ask<R>(
        &mut self,
        call: impl FnOnce(&mut H) -> core::result::Result<R, HostError>,
    ) -> Option<R> {
        if self.failed {
            return None;
        }
        match self.contain(call)? {
            Ok(value) => Some(value),
            Err(error) => {
                self.failed = true;
                self.error = Some(error);
                None
            }
        }
    }

    fn contain<R>(&mut self, call: impl FnOnce(&mut H) -> R) -> Option<R> {
        match catch_unwind(AssertUnwindSafe(|| call(&mut self.host))) {
            Ok(value) => Some(value),
            Err(payload) => {
                self.failed = true;
                if self.panic.is_none() {
                    self.panic = Some(payload);
                } else {
                    // Dropping the payload could panic again.
                    mem::forget(payload);
                }
                None
            }
        }
    }
}

/// Renderer 1 つ分の中継。ホストを番地の変わらない箱に持つ。
///
/// The box is held as a raw pointer, because the shim keeps a copy of it: moving or borrowing a `Box`
/// would claim its content and invalidate that copy.
///
/// The renderer must keep two rules:
/// - The bridge outlives the native renderer that got [`user_data`](Self::user_data).
/// - No borrow from [`host`](Self::host) or [`host_mut`](Self::host_mut) is alive during a shim call that
///   can call back.
pub(crate) struct HostBridge<H>(NonNull<State<H>>);

impl<H: TextureHost> HostBridge<H> {
    pub(crate) fn new(host: H) -> Self {
        let state = Box::new(State {
            host,
            created: 0,
            released: 0,
            failed: false,
            error: None,
            panic: None,
        });
        Self(NonNull::from(Box::leak(state)))
    }

    pub(crate) fn user_data(&self) -> *mut c_void {
        self.0.as_ptr().cast()
    }

    /// `nicx_renderer_create` に渡す、作成の受け手。
    ///
    /// # Safety
    ///
    /// `user_data` comes from a living bridge of the same `H`, on its thread, and nothing borrows from that
    /// bridge during the call. `desc` is valid during the call.
    pub(crate) unsafe extern "C" fn create(
        user_data: *mut c_void,
        desc: *const NicxTextureDesc,
    ) -> usize {
        // SAFETY: `user_data` points to the state of a living bridge, and nothing else borrows it.
        let state = unsafe { &mut *user_data.cast::<State<H>>() };
        // SAFETY: the caller gives a valid description.
        let desc = unsafe { &*desc };
        let desc = TextureDesc {
            width: size(desc.width),
            height: size(desc.height),
            channels: size(desc.channels),
            mip_levels: size(desc.mip_levels),
            format: desc.format,
            render_target: desc.render_target != 0,
            stencil: desc.stencil != 0,
        };
        let Some(handle) = state.ask(|host| host.create(&desc)) else {
            return 0;
        };
        state.created += 1;
        handle.get().get()
    }

    /// `nicx_renderer_create` に渡す、更新の受け手。
    ///
    /// # Safety
    ///
    /// Same as [`create`](Self::create) for `user_data`. `data` is NULL or points to `data_length` bytes, at
    /// most `isize::MAX`, that stay valid during the call.
    pub(crate) unsafe extern "C" fn update(
        user_data: *mut c_void,
        handle: usize,
        data: *const u8,
        data_length: usize,
        width: i32,
        height: i32,
        channels: i32,
    ) {
        let Some(handle) = NonZeroUsize::new(handle).map(TextureHandle) else {
            return;
        };
        // SAFETY: as in `create`.
        let state = unsafe { &mut *user_data.cast::<State<H>>() };
        let pixels = if data.is_null() {
            &[]
        } else {
            // SAFETY: `data` is not NULL, so it points to `data_length` readable bytes, and
            // the caller keeps the length within `isize::MAX`.
            unsafe { slice::from_raw_parts(data, data_length) }
        };
        state.ask(|host| host.update(handle, pixels, size(width), size(height), size(channels)));
    }

    /// `nicx_renderer_create` に渡す、解放の受け手。失敗を控えた後もホストへ届ける。
    ///
    /// # Safety
    ///
    /// Same as [`create`](Self::create) for `user_data`.
    pub(crate) unsafe extern "C" fn release(user_data: *mut c_void, handle: usize) {
        let Some(handle) = NonZeroUsize::new(handle).map(TextureHandle) else {
            return;
        };
        // SAFETY: as in `create`.
        let state = unsafe { &mut *user_data.cast::<State<H>>() };
        state.released += 1;
        state.contain(|host| host.release(handle));
    }

    /// 控えた失敗を取り出す。shim の呼び出しから戻るたびに見る。
    ///
    /// A panic wins over an error, which is then logged. Creations and updates stay refused afterwards.
    pub(crate) fn take_failure(&mut self) -> Option<HostFailure> {
        let state = self.state_mut();
        let error = state.error.take();
        let Some(payload) = state.panic.take() else {
            return error.map(HostFailure::Error);
        };
        if let Some(error) = error {
            // A panic of the `tracing` subscriber or of the dropped error must not replace the one of the host.
            contain(move || {
                tracing::error!(target: TARGET, "the texture host failed before it panicked: {error}");
            });
        }
        Some(HostFailure::Panic(payload))
    }

    /// まだ取り出していない失敗が在るか。
    pub(crate) fn has_failure(&self) -> bool {
        let state = self.state();
        state.error.is_some() || state.panic.is_some()
    }

    pub(crate) fn stats(&self) -> TextureStats {
        let State {
            created, released, ..
        } = *self.state();
        TextureStats {
            created,
            released,
            current: created.saturating_sub(released),
        }
    }

    pub(crate) fn host(&self) -> &H {
        &self.state().host
    }

    pub(crate) fn host_mut(&mut self) -> &mut H {
        &mut self.state_mut().host
    }

    /// ホストを返す。shim の Renderer を破棄し、控えた失敗を取り出した後で呼ぶ。
    pub(crate) fn into_host(self) -> H {
        let this = ManuallyDrop::new(self);
        // SAFETY: the pointer came from a `Box`, and `ManuallyDrop` keeps `drop` from freeing it again.
        unsafe { Box::from_raw(this.0.as_ptr()) }.host
    }

    fn state(&self) -> &State<H> {
        // SAFETY: the box lives as long as `self`, `&self` rules out a borrow from `state_mut`, and the
        // renderer lets no relay run while the result is alive.
        unsafe { self.0.as_ref() }
    }

    fn state_mut(&mut self) -> &mut State<H> {
        // SAFETY: as in `state`; `&mut self` rules out every other borrow.
        unsafe { self.0.as_mut() }
    }
}

/// 負の大きさを、大きな数へ化けさせない。
pub(crate) fn size(value: i32) -> u32 {
    value.try_into().unwrap_or(0)
}

impl<H> Drop for HostBridge<H> {
    fn drop(&mut self) {
        // SAFETY: the pointer came from a `Box`, and nothing else frees it.
        drop(unsafe { Box::from_raw(self.0.as_ptr()) });
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
