//! ビルドの設定の決め方（最適化の段・`PIN.toml` の値・要るコンパイラの名前）。

/// cargo の最適化の段 `opt_level` から、C++ の最適化の段を決める（0 だけを 2 に上げる）。
pub fn cpp_opt_level(opt_level: &str) -> &str {
    if opt_level == "0" { "2" } else { opt_level }
}

/// `PIN.toml` の本文 `pin` から、節 `section` の `key` の文字列の値を取り出す。
pub fn pin_value<'a>(pin: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let header = format!("[{section}]");
    pin.lines()
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once(" = "))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value.trim_matches('"'))
}

/// 的 `target_env`・`target_arch` のビルドに要るコンパイラの名前。
pub fn required_compiler(target_env: &str, target_arch: &str) -> &'static str {
    match (target_env, target_arch) {
        ("msvc", "aarch64") => {
            "Visual Studio 2022 or later (or its Build Tools) with the C++ build tools \
             and the ARM64 component (VC.Tools.ARM64)"
        }
        ("msvc", _) => "Visual Studio 2022 or later (or its Build Tools) with the C++ build tools",
        _ => "g++ 11 or later, or an equivalent Clang",
    }
}
