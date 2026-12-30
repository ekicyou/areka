//! ビルドの設定の決め方と、`PIN.toml` から出す定数。

#[path = "../build/settings.rs"]
mod settings;

use settings::{cpp_opt_level, pin_value, required_compiler};

const PIN: &str = include_str!("../vendor/PIN.toml");

#[test]
fn only_opt_level_0_is_raised() {
    assert_eq!(cpp_opt_level("0"), "2");
    for level in ["1", "2", "3", "s", "z"] {
        assert_eq!(cpp_opt_level(level), level);
    }
}

#[test]
fn pin_value_reads_the_named_section() {
    let pin = "# note\r\n[a]\r\nurl = \"1\"\r\n\r\n[b]\r\nurl = \"2\"\r\nurls = \"3\"\r\n";
    assert_eq!(pin_value(pin, "a", "url"), Some("1"));
    assert_eq!(pin_value(pin, "b", "url"), Some("2"));
    assert_eq!(pin_value(pin, "a", "urls"), None);
    assert_eq!(pin_value(pin, "c", "url"), None);
}

#[test]
fn constants_come_from_the_pin_file() {
    let commit = nicxlive_sys::NICXLIVE_COMMIT;
    assert!(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(pin_value(PIN, "nicxlive", "commit"), Some(commit));
    assert_eq!(
        pin_value(PIN, "boost", "version"),
        Some(nicxlive_sys::BOOST_VERSION)
    );
}

#[test]
fn required_compiler_names_the_tools_of_the_target() {
    assert!(required_compiler("msvc", "x86_64").contains("Visual Studio 2022"));
    assert!(!required_compiler("msvc", "x86").contains("ARM64"));
    assert!(required_compiler("msvc", "aarch64").contains("VC.Tools.ARM64"));
    assert!(required_compiler("gnu", "x86_64").contains("g++ 11"));
}
