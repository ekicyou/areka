//! 押し出された行の薄れの純粋層のテスト

use dola::time::testing::{at_ms, ms};
use log_capture_kit::capture;

use super::{SCROLL_OUT_KEY, resolve_scroll_out, resolve_scroll_out_raw, scroll_out_opacity};
use crate::reveal_fade::RevealMode;
use areka_parsers::balloon::parse_str;

#[test]
fn key_name_is_the_balloon_key() {
    assert_eq!(SCROLL_OUT_KEY, "text_scroll_out");
}

#[test]
fn valid_values_resolve_silently() {
    let table: &[(&str, RevealMode)] = &[
        ("fade", RevealMode::Fade(ms(150))),
        ("fade,300", RevealMode::Fade(ms(300))),
        ("fade,1", RevealMode::Fade(ms(1))),
        ("fade,4294967295", RevealMode::Fade(ms(u32::MAX))),
        ("none", RevealMode::Instant),
        ("fade,0", RevealMode::Instant),
    ];
    for (raw, want) in table {
        let (mode, events) = capture(|| resolve_scroll_out_raw(Some(raw)));
        assert_eq!(mode, *want, "raw = {raw:?}");
        assert!(events.is_empty(), "raw = {raw:?}: {events:?}");
    }
}

#[test]
fn missing_key_is_instant_and_silent() {
    let (mode, events) = capture(|| resolve_scroll_out_raw(None));
    assert_eq!(mode, RevealMode::Instant);
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn invalid_values_warn_once_with_key_and_value() {
    for raw in [
        "Fade",
        "Fade,150",
        "FADE,150",
        "None",
        "fade,150,x",
        "none,1",
        "fade,-1",
        "fade,abc",
        "fade,1.5",
        "fade,4294967296",
        "",
    ] {
        let (mode, events) = capture(|| resolve_scroll_out_raw(Some(raw)));
        assert_eq!(mode, RevealMode::Instant, "raw = {raw:?}");
        let warns: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect();
        assert_eq!(warns.len(), 1, "raw = {raw:?}: {events:?}");
        assert_eq!(warns[0].field_str("value"), Some(raw), "raw = {raw:?}");
        assert_eq!(warns[0].field_str("key"), Some(SCROLL_OUT_KEY));
        assert!(
            format!("{:?}", warns[0]).contains("reason"),
            "{:?}",
            warns[0]
        );
    }
}

#[test]
fn warning_message_differs_from_text_reveal() {
    let (_, events) = capture(|| resolve_scroll_out_raw(Some("bad")));
    let text = format!("{events:?}");
    assert!(text.contains("text_scroll_out"), "{text}");
    assert!(!text.contains("text_reveal"), "{text}");
}

#[test]
fn opacity_is_one_at_push_time_and_falls_linearly() {
    let len = ms(300);
    let at = at_ms(1_000);
    assert_eq!(scroll_out_opacity(at, at, len), Some(1.0));
    assert_eq!(scroll_out_opacity(at_ms(1_150), at, len), Some(0.5));
    assert_eq!(
        scroll_out_opacity(at_ms(1_299), at, len).map(|v| v < 0.01),
        Some(true)
    );
    assert_eq!(scroll_out_opacity(at_ms(1_300), at, len), None);
    assert_eq!(scroll_out_opacity(at_ms(9_000), at, len), None);
    assert_eq!(scroll_out_opacity(at_ms(999), at, len), Some(1.0));
    assert_ne!(
        scroll_out_opacity(at_ms(1_150), at_ms(1_016), len),
        Some(0.5)
    );
    assert_ne!(scroll_out_opacity(at, at_ms(984), len), Some(1.0));
}

#[test]
fn opacity_is_not_rounded_and_is_bit_stable() {
    let at = at_ms(0);
    let v = scroll_out_opacity(at_ms(1), at, ms(3)).unwrap();
    assert_eq!(v.to_bits(), ((1.0f64 - 1.0 / 3.0) as f32).to_bits());
    let again = scroll_out_opacity(at_ms(1), at, ms(3)).unwrap();
    assert_eq!(v.to_bits(), again.to_bits());
}

#[test]
fn model_key_is_read_from_the_parsed_descript() {
    let fade = parse_str("text_scroll_out,fade,300", None);
    assert_eq!(resolve_scroll_out(&fade), RevealMode::Fade(ms(300)));
    let none = parse_str("origin.x,4", None);
    let (mode, events) = capture(|| resolve_scroll_out(&none));
    assert_eq!(mode, RevealMode::Instant);
    assert!(events.is_empty(), "{events:?}");
}
