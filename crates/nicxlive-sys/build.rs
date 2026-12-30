//! 同梱した nicxlive と shim を静的ライブラリ `nicxlive` にまとめ、リンクを cargo へ届け出る。

#[path = "build/settings.rs"]
mod settings;
#[path = "build/sources.rs"]
mod sources;

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

use settings::{cpp_opt_level, pin_value, required_compiler};
use sources::{FP_STRICT, SOURCES, TAKEN_BY_SHIM};

fn main() {
    for path in ["build.rs", "build", "shim", "vendor"] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=DOCS_RS");

    let pin = fs::read_to_string("vendor/PIN.toml").expect("cannot read vendor/PIN.toml");
    for (name, section, key) in [
        ("NICXLIVE_SYS_COMMIT", "nicxlive", "commit"),
        ("NICXLIVE_SYS_BOOST_VERSION", "boost", "version"),
    ] {
        let value = pin_value(&pin, section, key)
            .unwrap_or_else(|| panic!("vendor/PIN.toml has no {section}.{key}"));
        println!("cargo:rustc-env={name}={value}");
    }

    if env::var_os("DOCS_RS").is_some() {
        return;
    }

    let upstream = Path::new("vendor/nicxlive");
    for source in SOURCES.iter().chain(TAKEN_BY_SHIM) {
        let path = upstream.join(source);
        assert!(path.is_file(), "missing bundled source: {}", path.display());
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap();
    let msvc = target_env == "msvc";
    let zlib = env::var_os("DEP_Z_INCLUDE").expect("libz-sys did not report its include directory");

    let mut base = cc::Build::new();
    base.cpp(true)
        .std("c++20")
        .opt_level_str(cpp_opt_level(&env::var("OPT_LEVEL").unwrap()))
        .debug(false)
        .warnings(false)
        .define("NDEBUG", None)
        .include(upstream.join("core"))
        .include(upstream.join("core/third_party"))
        .include(upstream)
        .include("vendor/boost")
        .include("shim")
        .include(zlib);
    if msvc {
        // /EHsc だと、extern "C" の上流の関数から出た例外を shim の catch が受け止めずにプロセスが落ちる。
        base.flags(["/EHs", "/utf-8", "/bigobj"]);
    }

    let mut strict = base.clone();
    if msvc {
        strict.flag("/fp:strict");
    } else {
        strict.flags(["-ffp-contract=off", "-fno-fast-math"]);
    }

    if let Err(error) = probe_compiler(&base) {
        let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
        let tool = required_compiler(&target_env, &arch);
        panic!("nicxlive-sys needs a C++20 compiler: install {tool}\n{error}");
    }
    for build in [&strict, &base] {
        let args: Vec<_> = build
            .get_compiler()
            .args()
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        println!("nicxlive-sys: flags: {}", args.join(" "));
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

/// コンパイラを引数なしで 1 回起動し、見つかるかどうかを確かめる。
///
/// `cc` の誤りからは分からない: sccache を通すと、見つからないことがコンパイルの失敗と区別できない。
fn probe_compiler(build: &cc::Build) -> Result<(), String> {
    let tool = build
        .try_get_compiler()
        .map_err(|error| error.to_string())?;
    let mut probe = Command::new(tool.path());
    for (key, value) in tool.to_command().get_envs() {
        if let Some(value) = value {
            probe.env(key, value);
        }
    }
    probe
        .output()
        .map(drop)
        .map_err(|error| format!("cannot run {}: {error}", tool.path().display()))
}
