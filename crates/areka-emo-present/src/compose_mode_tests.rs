//! 合成の色空間の宣言の読みのテスト。
//!
//! 値の読み（`u8`・`f16`・大文字と空白・鍵なし・知らない値）と、知らない値の `warn!` の欄と、
//! 記録を出さない読みでは知らない値でも `warn!` を出さないことを固定する。

use std::path::Path;

use areka_emo_compose::ComposeMode;
use log_capture_kit::CapturedEvent;

use super::{COMPOSE_MODE_KEY, read_compose_mode, read_compose_mode_quiet};

fn read(descript: Option<&str>) -> (ComposeMode, Vec<CapturedEvent>) {
    log_capture_kit::capture(|| read_compose_mode(Path::new("ghost/master"), descript))
}

fn warns(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN && e.message().starts_with("compose_mode:"))
        .collect()
}

#[test]
fn known_values_are_read_ignoring_case_and_surrounding_spaces() {
    let table: &[(&str, ComposeMode)] = &[
        ("areka.compose,u8\n", ComposeMode::U8),
        ("areka.compose,f16\n", ComposeMode::F16),
        ("areka.compose,F16\n", ComposeMode::F16),
        ("areka.compose, F16 \r\n", ComposeMode::F16),
        ("areka.compose,U8\n", ComposeMode::U8),
    ];
    for &(text, expected) in table {
        let (got, events) = read(Some(text));
        assert_eq!(got, expected, "{text:?}");
        assert!(warns(&events).is_empty(), "{text:?}: {events:?}");
    }
}

#[test]
fn missing_key_is_u8_without_warn() {
    for descript in [None, Some("charset,UTF-8\nname,ghost\n")] {
        let (got, events) = read(descript);
        assert_eq!(got, ComposeMode::U8, "{descript:?}");
        assert!(warns(&events).is_empty(), "{descript:?}: {events:?}");
    }
}

#[test]
fn unknown_value_is_u8_with_one_warn_naming_key_value_and_dir() {
    let (got, events) = read(Some("areka.compose,f32\n"));
    assert_eq!(got, ComposeMode::U8);
    let warns = warns(&events);
    assert_eq!(warns.len(), 1, "{events:?}");
    assert_eq!(
        warns[0].field_str("key"),
        Some(COMPOSE_MODE_KEY),
        "{:?}",
        warns[0]
    );
    assert_eq!(warns[0].field_str("value"), Some("f32"), "{:?}", warns[0]);
    assert_eq!(
        warns[0].field("dir"),
        Some("ghost/master"),
        "{:?}",
        warns[0]
    );
}

#[test]
fn quiet_read_gives_the_same_value_without_warn() {
    for text in ["areka.compose,f32\n", "areka.compose,f16\n"] {
        let (got, events) = log_capture_kit::capture(|| {
            read_compose_mode_quiet(Path::new("ghost/master"), Some(text))
        });
        assert_eq!(got, read(Some(text)).0, "{text:?}");
        assert!(warns(&events).is_empty(), "{text:?}: {events:?}");
    }
}
