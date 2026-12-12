//! 押し出された行の薄れの純粋層のテスト

use dola::time::TimeSpan;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::capture;

use super::{
    PushPermit, PushStep, SCROLL_OUT_KEY, push_cause, resolve_scroll_out, resolve_scroll_out_raw,
    scroll_out_opacity,
};
use crate::viewbox::{PxRect, block_axis_vector};
use crate::writing::WritingMode;
use areka_parsers::balloon::parse_str;

#[test]
fn key_name_is_the_balloon_key() {
    assert_eq!(SCROLL_OUT_KEY, "text_scroll_out");
}

#[test]
fn valid_values_resolve_silently() {
    let table: &[(&str, Option<TimeSpan>)] = &[
        ("fade", Some(ms(150))),
        ("fade,300", Some(ms(300))),
        ("fade,1", Some(ms(1))),
        ("fade,4294967295", Some(ms(u32::MAX))),
        ("none", None),
        ("fade,0", None),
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
    assert_eq!(mode, None);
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
        assert_eq!(mode, None, "raw = {raw:?}");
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
fn motions_are_unreadable_and_warn_once_without_being_offered() {
    for raw in [
        "hop",
        "hop,0",
        "swing,300",
        "fade,hop",
        "fade,150,hop",
        "fade,0,hop,0",
    ] {
        let (length, events) = capture(|| resolve_scroll_out_raw(Some(raw)));
        assert_eq!(length, None, "raw = {raw:?}");
        let warns: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect();
        assert_eq!(warns.len(), 1, "raw = {raw:?}: {events:?}");
        assert_eq!(warns[0].field_str("value"), Some(raw), "raw = {raw:?}");
    }
    let (_, events) = capture(|| resolve_scroll_out_raw(Some("bad")));
    let text = format!("{events:?}");
    assert!(!text.contains("hop") && !text.contains("swing"), "{text}");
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
    assert_eq!(resolve_scroll_out(&fade), Some(ms(300)));
    let none = parse_str("origin.x,4", None);
    let (mode, events) = capture(|| resolve_scroll_out(&none));
    assert_eq!(mode, None);
    assert!(events.is_empty(), "{events:?}");
}

const SURFACE: (u32, u32) = (100, 40);

fn permit(before: i32, committed: [i32; 3]) -> PushPermit {
    PushPermit {
        first_visible_line: 3,
        before,
        steps: committed
            .iter()
            .enumerate()
            .map(|(i, &c)| PushStep {
                ordinal: i * 4,
                at: at_ms(1000 + 10 * i as i64),
                committed: c,
            })
            .collect(),
        length: ms(300),
    }
}

/// 外れた段を最後の段にする形（規則を外した答え）。
fn last_step_cause(range: PxRect, mode: WritingMode, permit: &PushPermit) -> Option<(usize, i32)> {
    let index = permit.steps.iter().rposition(|step| {
        let (dx, dy) = block_axis_vector(mode, step.committed);
        !range.translate(dx, dy).meets(SURFACE)
    })?;
    Some((
        index,
        index
            .checked_sub(1)
            .map_or(permit.before, |i| permit.steps[i].committed),
    ))
}

/// ブロック軸の区間 `[start, end)` と、インライン軸の区間 `[0, 30)` の行の範囲。
fn line(mode: WritingMode, start: i32, end: i32) -> PxRect {
    match mode {
        WritingMode::HorizontalTb => PxRect {
            left: 0,
            top: start,
            right: 30,
            bottom: end,
        },
        _ => PxRect {
            left: start,
            top: 0,
            right: end,
            bottom: 30,
        },
    }
}

#[test]
fn push_cause_picks_the_first_step_that_leaves_the_surface() {
    // 横書きと vertical_lr は送りが負へ進み、vertical_rl は正へ進む（面の幅 100・高さ 40）。
    let cases = [
        (
            WritingMode::HorizontalTb,
            5,
            [-10, -20, -30],
            [(0, 8), (5, 18), (20, 38)],
        ),
        (
            WritingMode::VerticalLr,
            5,
            [-10, -20, -30],
            [(0, 8), (5, 18), (20, 38)],
        ),
        (
            WritingMode::VerticalRl,
            -5,
            [10, 20, 30],
            [(92, 99), (85, 95), (60, 68)],
        ),
    ];
    for (mode, before, committed, [first, second, never]) in cases {
        let permit = permit(before, committed);
        let expected = [
            (first, Some((0, before))),
            (second, Some((1, committed[0]))),
            (never, None),
        ];
        for ((start, end), want) in expected {
            let range = line(mode, start, end);
            let (bx, by) = block_axis_vector(mode, before);
            assert!(range.translate(bx, by).meets(SURFACE), "{mode:?} {range:?}");
            assert_eq!(
                push_cause(range, mode, SURFACE, &permit),
                want,
                "{mode:?} {range:?}"
            );
        }
        let range = line(mode, first.0, first.1);
        assert_ne!(
            last_step_cause(range, mode, &permit),
            push_cause(range, mode, SURFACE, &permit),
            "{mode:?}"
        );
    }
}
