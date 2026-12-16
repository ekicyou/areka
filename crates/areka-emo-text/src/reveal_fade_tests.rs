//! 現れ方の語彙・読み取り・不透明度のテスト。

use areka_parsers::balloon::{
    BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
};
use dola::time::TimeSpan;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::{capture, count_levels};

use super::{DEFAULT_FADE, RevealMode, RevealParseError, fade_opacity, parse_fade, parse_reveal};
use crate::reveal_motion::{Motion, MotionKind};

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

fn fade(length: TimeSpan) -> RevealMode {
    RevealMode {
        fade: Some(length),
        motion: None,
    }
}

fn motion(kind: MotionKind, millis: u32) -> RevealMode {
    RevealMode {
        fade: None,
        motion: Some(Motion {
            kind,
            length: ms(millis),
        }),
    }
}

fn fade_and_motion(fade_ms: u32, kind: MotionKind, motion_ms: u32) -> RevealMode {
    RevealMode {
        fade: Some(ms(fade_ms)),
        ..motion(kind, motion_ms)
    }
}

#[test]
fn opacity_rises_linearly_from_the_reveal_time() {
    let mode = fade(ms(150));
    let at = at_ms(1_000);
    assert_eq!(fade_opacity(at_ms(999), at, mode), None);
    assert_eq!(fade_opacity(at, at, mode), Some(0.0));
    assert_eq!(fade_opacity(at_ms(1_075), at, mode), Some(0.5));
    assert_eq!(fade_opacity(at_ms(1_150), at, mode), Some(1.0));
    assert_eq!(fade_opacity(at_ms(5_000), at, mode), Some(1.0));
}

#[test]
fn opacity_is_not_rounded_to_whole_milliseconds() {
    let mode = fade(ms(3));
    let at = at_ms(0);
    let third = fade_opacity(at_ms(1), at, mode).unwrap();
    assert_eq!(third, (1.0f64 / 3.0) as f32);
}

#[test]
fn instant_is_opaque_from_the_reveal_time() {
    let at = at_ms(1_000);
    assert_eq!(fade_opacity(at_ms(999), at, RevealMode::default()), None);
    assert_eq!(fade_opacity(at, at, RevealMode::default()), Some(1.0));
    assert_eq!(
        fade_opacity(at_ms(9_000), at, RevealMode::default()),
        Some(1.0)
    );
}

#[test]
fn parse_table() {
    use RevealParseError::*;
    let table: &[(&[&str], Result<RevealMode, RevealParseError>)] = &[
        (&["fade"], Ok(fade(DEFAULT_FADE))),
        (&["fade", "150"], Ok(fade(ms(150)))),
        (&["fade", "1"], Ok(fade(ms(1)))),
        (&["fade", "4294967295"], Ok(fade(ms(u32::MAX)))),
        (&["fade", "0"], Ok(RevealMode::default())),
        (&["none"], Ok(RevealMode::default())),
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
fn a_motion_without_a_fade_is_opaque_from_the_reveal_time() {
    let at = at_ms(1_000);
    let hop = motion(MotionKind::Hop, 300);
    assert_eq!(fade_opacity(at_ms(999), at, hop), None);
    assert_eq!(fade_opacity(at, at, hop), Some(1.0));
}

#[test]
fn motions_are_read_alone_or_after_a_fade() {
    use MotionKind::{Hop, Swing};
    let table: &[(&[&str], RevealMode)] = &[
        (&["hop"], motion(Hop, 200)),
        (&["swing"], motion(Swing, 300)),
        (&["hop", "400"], motion(Hop, 400)),
        (&["swing", "1"], motion(Swing, 1)),
        (&["hop", "4294967295"], motion(Hop, u32::MAX)),
        (&["fade", "hop"], fade_and_motion(150, Hop, 200)),
        (&["fade", "80", "hop"], fade_and_motion(80, Hop, 200)),
        (&["fade", "hop", "400"], fade_and_motion(150, Hop, 400)),
        (
            &["fade", "80", "swing", "400"],
            fade_and_motion(80, Swing, 400),
        ),
        (&["hop", "0"], RevealMode::default()),
        (&["fade", "0", "hop"], motion(Hop, 200)),
        (&["fade", "80", "hop", "0"], fade(ms(80))),
        (&["fade", "0", "swing", "0"], RevealMode::default()),
    ];
    for (args, want) in table {
        assert_eq!(parse_reveal(args), Ok(*want), "args = {args:?}");
    }
}

#[test]
fn unreadable_motions_are_errors() {
    use RevealParseError::*;
    let table: &[(&[&str], RevealParseError)] = &[
        (&["Hop"], UnknownName),
        (&["SWING", "300"], UnknownName),
        (&["jump", "hop"], UnknownName),
        (&["hop", "-1"], BadLength),
        (&["hop", "+300"], BadLength),
        (&["hop", "abc"], BadLength),
        (&["hop", ""], BadLength),
        (&["hop", "4294967296"], BadLength),
        (&["hop", "fade"], BadLength),
        (&["hop", "swing"], BadLength),
        (&["fade", "x", "hop"], BadLength),
        (&["fade", "Hop"], BadLength),
        (&["hop", "300", "fade"], ExtraArgs),
        (&["hop", "300", "swing"], ExtraArgs),
        (&["hop", "300", "x"], ExtraArgs),
        (&["fade", "150", "x", "hop"], ExtraArgs),
        (&["none", "hop"], ExtraArgs),
        (&["hop", "300", "none"], ExtraArgs),
    ];
    for (args, want) in table {
        assert_eq!(parse_reveal(args), Err(*want), "args = {args:?}");
    }
}

#[test]
fn the_fade_only_reading_refuses_every_motion() {
    assert_eq!(parse_fade(&["fade", "300"]), Ok(Some(ms(300))));
    assert_eq!(parse_fade(&["fade"]), Ok(Some(DEFAULT_FADE)));
    assert_eq!(parse_fade(&["fade", "0"]), Ok(None));
    assert_eq!(parse_fade(&["none"]), Ok(None));
    for args in [
        &["hop"][..],
        &["hop", "0"],
        &["swing", "300"],
        &["fade", "hop"],
        &["fade", "150", "hop"],
    ] {
        assert!(parse_fade(args).is_err(), "args = {args:?}");
    }
}

#[test]
fn resolve_without_the_key_is_instant_and_silent() {
    let (mode, events) = capture(|| RevealMode::resolve(&model(None)));
    assert_eq!(mode, RevealMode::default());
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn resolve_reads_the_comma_separated_value() {
    let (mode, counts) = count_levels(|| RevealMode::resolve(&model(Some("fade,150"))));
    assert_eq!(mode, fade(ms(150)));
    assert_eq!(counts.warn, 0);
    assert_eq!(
        RevealMode::resolve(&model(Some("fade"))),
        fade(DEFAULT_FADE)
    );
    assert_eq!(
        RevealMode::resolve(&model(Some("none"))),
        RevealMode::default()
    );
    assert_eq!(
        RevealMode::resolve(&model(Some("fade,0"))),
        RevealMode::default()
    );
}

#[test]
fn resolve_warns_once_with_the_value_and_falls_back_to_instant() {
    for raw in ["Fade", "fade,-1", "fade,150ms", "fade,150,x", ""] {
        let (mode, events) = capture(|| RevealMode::resolve(&model(Some(raw))));
        assert_eq!(mode, RevealMode::default(), "raw = {raw:?}");
        let warns: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect();
        assert_eq!(warns.len(), 1, "raw = {raw:?}: {events:?}");
        assert_eq!(warns[0].field_str("value"), Some(raw), "raw = {raw:?}");
    }
}

#[test]
fn resolve_reads_a_motion_from_the_key() {
    let (mode, events) = capture(|| RevealMode::resolve(&model(Some("fade,80,swing,400"))));
    assert_eq!(mode, fade_and_motion(80, MotionKind::Swing, 400));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn resolve_warns_once_about_an_unreadable_motion_and_names_the_motions() {
    for raw in [
        "Hop",
        "hop,-1",
        "hop,300,x",
        "hop,swing",
        "hop,fade",
        "none,hop",
    ] {
        let (mode, events) = capture(|| RevealMode::resolve(&model(Some(raw))));
        assert_eq!(mode, RevealMode::default(), "raw = {raw:?}");
        let warns: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect();
        assert_eq!(warns.len(), 1, "raw = {raw:?}: {events:?}");
        assert_eq!(warns[0].field_str("value"), Some(raw), "raw = {raw:?}");
    }
    let (_, events) = capture(|| RevealMode::resolve(&model(Some("bad"))));
    let text = format!("{events:?}");
    assert!(text.contains("hop") && text.contains("swing"), "{text}");
}
