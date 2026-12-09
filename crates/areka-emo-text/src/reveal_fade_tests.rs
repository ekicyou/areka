//! 現れ方の語彙・読み取り・不透明度のテスト。

use areka_parsers::balloon::{
    BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
};
use dola::time::testing::{at_ms, ms};
use log_capture_kit::{capture, count_levels};

use super::{DEFAULT_FADE, RevealMode, RevealParseError, fade_opacity, parse_reveal};

fn model(text_reveal: Option<&str>) -> BalloonModel {
    BalloonModel::new(
        WindowPosition::new(None, None),
        Origin::new(None, None),
        WordWrapPoint::new(None, None),
        ValidRect::new(None, None, None, None),
        Font::new(None, None, FontColor::new(None, None, None)),
        None,
        None,
    )
    .with_text_reveal_raw(text_reveal.map(str::to_owned))
}

#[test]
fn opacity_rises_linearly_from_the_reveal_time() {
    let fade = RevealMode::Fade(ms(150));
    let at = at_ms(1_000);
    assert_eq!(fade_opacity(at_ms(999), at, fade), None);
    assert_eq!(fade_opacity(at, at, fade), Some(0.0));
    assert_eq!(fade_opacity(at_ms(1_075), at, fade), Some(0.5));
    assert_eq!(fade_opacity(at_ms(1_150), at, fade), Some(1.0));
    assert_eq!(fade_opacity(at_ms(5_000), at, fade), Some(1.0));
}

#[test]
fn opacity_is_not_rounded_to_whole_milliseconds() {
    let fade = RevealMode::Fade(ms(3));
    let at = at_ms(0);
    let third = fade_opacity(at_ms(1), at, fade).unwrap();
    assert_eq!(third, (1.0f64 / 3.0) as f32);
}

#[test]
fn instant_is_opaque_from_the_reveal_time() {
    let at = at_ms(1_000);
    assert_eq!(fade_opacity(at_ms(999), at, RevealMode::Instant), None);
    assert_eq!(fade_opacity(at, at, RevealMode::Instant), Some(1.0));
    assert_eq!(
        fade_opacity(at_ms(9_000), at, RevealMode::Instant),
        Some(1.0)
    );
}

#[test]
fn parse_table() {
    use RevealParseError::*;
    let table: &[(&[&str], Result<RevealMode, RevealParseError>)] = &[
        (&["fade"], Ok(RevealMode::Fade(DEFAULT_FADE))),
        (&["fade", "150"], Ok(RevealMode::Fade(ms(150)))),
        (&["fade", "1"], Ok(RevealMode::Fade(ms(1)))),
        (&["fade", "4294967295"], Ok(RevealMode::Fade(ms(u32::MAX)))),
        (&["fade", "0"], Ok(RevealMode::Instant)),
        (&["none"], Ok(RevealMode::Instant)),
        (&[], Err(Missing)),
        (&[""], Err(UnknownName)),
        (&["Fade"], Err(UnknownName)),
        (&["FADE", "150"], Err(UnknownName)),
        (&["None"], Err(UnknownName)),
        (&["fade", "-1"], Err(BadLength)),
        (&["fade", "+150"], Err(BadLength)),
        (&["fade", " 150"], Err(BadLength)),
        (&["fade", "abc"], Err(BadLength)),
        (&["fade", "150ms"], Err(BadLength)),
        (&["fade", "1.5"], Err(BadLength)),
        (&["fade", ""], Err(BadLength)),
        (&["fade", "4294967296"], Err(BadLength)),
        (&["fade", "150", "x"], Err(ExtraArgs)),
        (&["none", "150"], Err(ExtraArgs)),
    ];
    for (args, want) in table {
        assert_eq!(parse_reveal(args), *want, "args = {args:?}");
    }
    assert_eq!(DEFAULT_FADE, ms(150));
}

#[test]
fn resolve_without_the_key_is_instant_and_silent() {
    let (mode, events) = capture(|| RevealMode::resolve(&model(None)));
    assert_eq!(mode, RevealMode::Instant);
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn resolve_reads_the_comma_separated_value() {
    let (mode, counts) = count_levels(|| RevealMode::resolve(&model(Some("fade,150"))));
    assert_eq!(mode, RevealMode::Fade(ms(150)));
    assert_eq!(counts.warn, 0);
    assert_eq!(
        RevealMode::resolve(&model(Some("fade"))),
        RevealMode::Fade(DEFAULT_FADE)
    );
    assert_eq!(
        RevealMode::resolve(&model(Some("none"))),
        RevealMode::Instant
    );
    assert_eq!(
        RevealMode::resolve(&model(Some("fade,0"))),
        RevealMode::Instant
    );
}

#[test]
fn resolve_warns_once_with_the_value_and_falls_back_to_instant() {
    for raw in ["Fade", "fade,-1", "fade,150ms", "fade,150,x", ""] {
        let (mode, events) = capture(|| RevealMode::resolve(&model(Some(raw))));
        assert_eq!(mode, RevealMode::Instant, "raw = {raw:?}");
        let warns: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect();
        assert_eq!(warns.len(), 1, "raw = {raw:?}: {events:?}");
        assert_eq!(warns[0].field_str("value"), Some(raw), "raw = {raw:?}");
    }
}
