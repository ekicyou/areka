use std::io::{Error, ErrorKind};

use super::{os_error, to_ascii};

#[test]
fn japanese_and_path_mixed_text_becomes_ascii_only() {
    let out = to_ascii("読めない: crates/箱/src/a.rs");
    assert!(out.is_ascii());
    assert_eq!(
        out,
        r"\u{8aad}\u{3081}\u{306a}\u{3044}: crates/\u{7bb1}/src/a.rs"
    );
}

#[test]
fn plain_ascii_newline_and_tab_are_kept() {
    assert_eq!(to_ascii("a\tb\nc \\ /"), "a\tb\nc \\ /");
}

#[test]
fn other_control_characters_are_escaped() {
    assert_eq!(to_ascii("a\r\x1b[0m\x7f"), r"a\u{d}\u{1b}[0m\u{7f}");
}

#[test]
fn os_error_has_only_kind_and_number() {
    let raw = Error::from_raw_os_error(2);
    assert_eq!(os_error(&raw), "NotFound (os error 2)");
}

#[test]
fn os_error_without_number_drops_the_message() {
    let custom = Error::new(ErrorKind::InvalidData, "日本語の文");
    assert_eq!(os_error(&custom), "InvalidData");
}
