//! nicxlive（nijilive 形式のパペットを動かす C++ のライブラリ）の安全な API。

mod error;
mod gate;
mod host;
mod log;
mod puppet;
mod renderer;

pub use error::{Error, HostError, Result};
pub use host::{TextureDesc, TextureHandle, TextureHost, TextureStats};
pub use puppet::{
    ParamAxes, ParamInfo, ParamKey, ParamState, ParamValue, PartId, PartInfo, PuppetMut, PuppetRef,
};
pub use renderer::{RenderTargets, Renderer, RendererConfig};
