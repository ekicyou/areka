//! 同梱した nicxlive と shim を静的ライブラリ `nicxlive` にまとめ、リンクを cargo へ届け出る。

#[path = "build/sources.rs"]
mod sources;

use std::env;
use std::path::Path;

use sources::{FP_STRICT, SOURCES, TAKEN_BY_SHIM};

fn main() {
    let upstream = Path::new("vendor/nicxlive");
    for source in SOURCES.iter().chain(TAKEN_BY_SHIM) {
        let path = upstream.join(source);
        assert!(path.is_file(), "missing bundled source: {}", path.display());
    }

    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let zlib = env::var_os("DEP_Z_INCLUDE").expect("libz-sys did not report its include directory");

    let mut base = cc::Build::new();
    base.cpp(true)
        .std("c++20")
        .warnings(false)
        .define("NDEBUG", None)
        .include(upstream.join("core"))
        .include(upstream.join("core/third_party"))
        .include(upstream)
        .include("vendor/boost")
        .include("shim")
        .include(zlib);
    if msvc {
        base.flags(["/EHsc", "/utf-8", "/bigobj"]);
    }

    let mut strict = base.clone();
    if msvc {
        strict.flag("/fp:strict");
    } else {
        strict.flags(["-ffp-contract=off", "-fno-fast-math"]);
    }
    let strict_objects = strict
        .files(FP_STRICT.iter().map(|source| upstream.join(source)))
        .compile_intermediates();

    base.files(
        SOURCES
            .iter()
            .filter(|source| !FP_STRICT.contains(source))
            .map(|source| upstream.join(source)),
    )
    .file("shim/nicx_shim.cpp")
    .objects(strict_objects)
    .compile("nicxlive");

    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "linux" {
        println!("cargo:rustc-link-lib=pthread");
    }
}
