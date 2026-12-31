//! nicxlive（nijilive 形式のパペットを動かす C++ のライブラリ）の安全な API。
//!
#![doc = include_str!("../README.md")]
//!
//! # Guide
//!
//! ## A frame
//!
//! 1. Move parameters with [`Renderer::puppet_mut`]. [`PuppetMut`] and [`ParamState`] say what nicxlive does with a
//!    value outside the range, and when the current value changes.
//! 2. [`Renderer::begin_frame`] sets the viewport.
//! 3. [`Renderer::tick`] advances the puppet by the elapsed seconds.
//! 4. [`Renderer::with_commands`] opens the *command window*: it makes the commands and lends them, as a [`Frame`],
//!    to your closure together with the host. The frame is over when the closure returns.
//!
//! ## The command window
//!
//! nicxlive keeps the shared buffers in memory of its own. Any tick writes into them, and loading or unloading any
//! puppet rebuilds them. So a [`Frame`] is a borrow that cannot leave the closure, and inside it every call that
//! needs nicxlive gives [`Error::Reentrant`]. To use the commands later or on another thread, take an [`OwnedFrame`]
//! with [`Frame::to_owned`].
//!
//! ## Drawing
//!
//! The number of commands changes from frame to frame. A [dynamic composite](Command::BeginDynamicComposite) is
//! drawn into textures of its own, and a later [`DrawPart`] draws those textures. While its content stays the same,
//! nicxlive can leave out the commands that draw into it, but the [`DrawPart`] still comes. **So keep the content of
//! these textures from frame to frame**, until the host is asked to release them.
//!
//! **Also carry out the commands of every frame, in order, even when you do not show the frame.** nicxlive does not
//! know what you draw: for it, a composite is drawn as soon as [`tick`](Renderer::tick) has run. When you skip those
//! commands, nicxlive may never give them again, and a later [`DrawPart`] reads a texture without its content.
//!
//! - For a frame that you do not show, this part is enough: the commands from each
//!   [`BeginDynamicComposite`](Command::BeginDynamicComposite) to its
//!   [`EndDynamicComposite`](Command::EndDynamicComposite), with the shared buffers of the same frame. Composites and
//!   masks inside of a composite are between the two.
//! - A frame is also lost when no [`with_commands`](Renderer::with_commands) follows the tick, or when it fails.
//! - After a loss, [`unload`](Renderer::unload) the puppet and load it again: a new puppet draws all its composites.
//!   Its parameters and its clock start again, too. No other operation is sure to do this. A new viewport does not, and
//!   a parameter can make nicxlive draw only the composites that it changes.
//!
//! ## Shared buffers
//!
//! [`Frame::vertices`], [`Frame::uvs`] and [`Frame::deform`] hold two `f32` values for each vertex: first the x of
//! all vertices, then the y of all vertices. Accessors such as [`DrawPart::positions`] read the values of one command
//! for you. To send whole buffers to the GPU, calculate the places from a [`BufferRange`], which counts `f32`
//! elements, not bytes.
//!
//! ## Textures
//!
//! nicxlive reaches your [`TextureHost`] only during these operations:
//!
//! | Operation | Calls to the host |
//! |---|---|
//! | [`load_file`](Renderer::load_file), [`load_bytes`](Renderer::load_bytes) | creates and fills the textures of the model; releases them again when the load fails |
//! | [`begin_frame`](Renderer::begin_frame) | creates the two [render targets](RenderTargets) in the first frame; releases them and creates new ones when the viewport changes |
//! | [`with_commands`](Renderer::with_commands), before your closure | creates and fills the textures and stencils of dynamic composites; releases those no longer used |
//! | [`unload`](Renderer::unload) | releases the textures of the puppet |
//! | [`close`](Renderer::close) or dropping the renderer | releases all that are left |
//!
//! - The host cannot call back into this crate: every call that needs nicxlive gives [`Error::Reentrant`].
//! - When the host fails or panics, nicxlive itself would go on with a wrong handle. This crate therefore stops: the
//!   operation returns [`Error::Host`] or continues the panic, and only the clean-up of the renderer is left. See
//!   [`Renderer`].
//! - Do not swap the hosts of two renderers through [`Renderer::host_mut`]. Each would then be asked to release
//!   textures of the other, and its own would stay.
//!
//! ## Threads
//!
//! nicxlive is not thread-safe, so one thread at a time owns it: the thread that creates a [`Renderer`] while there
//! is none. Until the last renderer of that thread is gone, creating one on another thread gives
//! [`Error::OtherThread`]. A renderer and the borrows of its puppet cannot move to another thread; an [`OwnedFrame`]
//! can.
//!
//! Close or drop every renderer before its thread ends. If a thread ends with a leaked renderer (for example after
//! [`std::mem::forget`]), the other threads get [`Error::OtherThread`] until the process ends. Do not leave a
//! renderer in a [`thread_local!`](std::thread_local) either: nicxlive has thread-local state of its own, which can
//! be destroyed first.
//!
//! ## Several puppets
//!
//! A renderer holds one puppet, because with two of them nicxlive gives only the commands of the one loaded last.
//! Loading a second one gives [`Error::CallOrder`]. Create a renderer for each puppet, all on one thread. Their
//! commands, parameters, textures and clocks are separate; only the shared buffers hold the vertices of all puppets.
//!
//! Measure the time early when you show several puppets. In one measurement (x64, release build, a model with about
//! 200 commands), tick and commands took about 4 ms a frame for one puppet and 13 ms for two.
//!
//! ## Models from others
//!
//! The model file is parsed by C++ code: nicxlive, the stb image reader and zlib. This crate turns C++ exceptions
//! into errors and refuses commands that point outside of the buffers, but it cannot prevent memory errors inside
//! that code. Load only models that you trust, or load them in a separate process.
//!
//! ## Logs
//!
//! The messages of nicxlive go to [`tracing`] with the target `nicxlive::native`: its log as `DEBUG`, failures as
//! `WARN`, and C++ exceptions and failures during a clean-up as `ERROR`. The exception is the profile that nicxlive
//! prints when the environment variable `NJCX_PROFILE` is `1`, `true` or `TRUE`: it goes directly to the standard
//! error.

mod error;
mod frame;
mod gate;
mod host;
mod log;
mod puppet;
mod renderer;

pub use error::{Error, HostError, Result};
pub use frame::{
    ApplyMask, BufferRange, Command, DrawPart, DynamicPass, Frame, MaskDraw, OwnedFrame,
    SharedBuffer,
};
pub use host::{TextureDesc, TextureHandle, TextureHost, TextureStats};
pub use puppet::{
    ParamAxes, ParamInfo, ParamKey, ParamState, ParamValue, PartId, PartInfo, PuppetMut, PuppetRef,
};
pub use renderer::{RenderTargets, Renderer, RendererConfig};
