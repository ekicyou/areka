//! nicxlive（nijilive 形式のパペットを動かす C++ のライブラリ）の生の束縛。

// 名前を使わないと rustc は libz-sys をリンクせず、nicxlive が呼ぶ zlib の関数が見つからない。
use libz_sys as _;

/// 固定したコミット（`vendor/PIN.toml` の値）。
pub const NICXLIVE_COMMIT: &str = env!("NICXLIVE_SYS_COMMIT");
/// 同梱した Boost の版（`vendor/PIN.toml` の値）。
pub const BOOST_VERSION: &str = env!("NICXLIVE_SYS_BOOST_VERSION");
