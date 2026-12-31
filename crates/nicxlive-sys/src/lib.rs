//! nicxlive（nijilive 形式のパペットを動かす C++ のライブラリ）の生の束縛。
//!
#![doc = include_str!("../README.md")]

// 名前を使わないと rustc は libz-sys をリンクせず、nicxlive が呼ぶ zlib の関数が見つからない。
use libz_sys as _;

mod raw;
pub use raw::*;

/// 固定したコミット（`vendor/PIN.toml` の値）。
///
/// The commit id of the bundled nicxlive sources, 40 hexadecimal digits.
pub const NICXLIVE_COMMIT: &str = env!("NICXLIVE_SYS_COMMIT");
/// 同梱した Boost の版（`vendor/PIN.toml` の値）。
///
/// The version of the bundled Boost headers, such as `1.90.0`.
pub const BOOST_VERSION: &str = env!("NICXLIVE_SYS_BOOST_VERSION");

const _: () = assert!(
    fnv1a64(include_bytes!("../shim/nicx_shim.h")) == raw::HEADER_FNV1A64,
    "src/raw.rs does not match shim/nicx_shim.h: run tools/nicxlive-bindings.ps1"
);

const fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}
