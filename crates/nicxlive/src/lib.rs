//! nicxlive（nijilive 形式のパペットを動かす C++ のライブラリ）の安全な API。

mod error;
mod gate;
mod log;

pub use error::{Error, HostError, Result};
