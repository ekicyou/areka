//! 記憶の置き場ごとに areka を 1 つにする見張りと、2 つ目からの頼みの受け口。

pub(crate) mod door;
pub mod enter;
#[doc(hidden)]
pub mod facts;
pub mod inbox;
pub(crate) mod name;
pub mod policy;
pub(crate) mod win32;
pub mod wire;
