//! strict の語彙の檻。
//!
//! 21 の検出点の名前・種類・文面の組、位置の数え方（前から 1 度だけ数え、戻ったら数え直す）、
//! 記録 1 件の宛先と欄と本文の形を固定する。

use super::*;

/// 21 の点と、その（名前・種類・文面）の組。文面は `check_script` の ⑶ の表と同じ定数。
#[test]
fn every_point_name_kind_message() {
    use DetectionPoint::*;
    let expected: [(DetectionPoint, &str, &str, &str); 21] = [
        (
            ReadUnknownTag,
            "ReadUnknownTag",
            "unknown_tag",
            MSG_UNKNOWN_TAG,
        ),
        (
            ReadUnclosed,
            "ReadUnclosed",
            "unreadable_argument",
            MSG_UNCLOSED,
        ),
        (
            ReadDefaulted,
            "ReadDefaulted",
            "unreadable_argument",
            MSG_DEFAULTED,
        ),
        (
            CommandUnhandled,
            "CommandUnhandled",
            "unknown_command",
            MSG_UNKNOWN_COMMAND,
        ),
        (
            ChoiceTimeoutUnreadable,
            "ChoiceTimeoutUnreadable",
            "unreadable_argument",
            MSG_DEFAULTED,
        ),
        (
            CharCodeDropped,
            "CharCodeDropped",
            "unreadable_argument",
            MSG_CHAR_CODE_DROPPED,
        ),
        (FontIgnored, "FontIgnored", "ignored", MSG_IGNORED),
        (
            FontUnknownKey,
            "FontUnknownKey",
            "unknown_tag",
            MSG_UNKNOWN_TAG,
        ),
        (
            AnchorReopened,
            "AnchorReopened",
            "unpaired_tag",
            MSG_ANCHOR_REOPENED,
        ),
        (
            AnchorUnclosed,
            "AnchorUnclosed",
            "unpaired_tag",
            MSG_ANCHOR_UNCLOSED,
        ),
        (
            AnchorStrayClose,
            "AnchorStrayClose",
            "unpaired_tag",
            MSG_ANCHOR_STRAY_CLOSE,
        ),
        (
            SurfaceUnresolved,
            "SurfaceUnresolved",
            "missing_surface",
            MSG_MISSING_SURFACE,
        ),
        (
            SurfaceAbsent,
            "SurfaceAbsent",
            "missing_surface",
            MSG_MISSING_SURFACE,
        ),
        (
            BalloonInvalid,
            "BalloonInvalid",
            "missing_balloon",
            MSG_MISSING_BALLOON,
        ),
        (
            BalloonAbsent,
            "BalloonAbsent",
            "missing_balloon",
            MSG_MISSING_BALLOON,
        ),
        (
            BalloonBoxMissing,
            "BalloonBoxMissing",
            "missing_balloon",
            MSG_MISSING_BALLOON,
        ),
        (
            ParallelTagIgnored,
            "ParallelTagIgnored",
            "ignored",
            MSG_PARALLEL_TAG_IGNORED,
        ),
        (
            ParallelMarkMisplaced,
            "ParallelMarkMisplaced",
            "ignored",
            MSG_PARALLEL_MARK_MISPLACED,
        ),
        (
            ParallelNestedOpen,
            "ParallelNestedOpen",
            "unpaired_tag",
            MSG_PARALLEL_NESTED_OPEN,
        ),
        (
            ParallelStrayClose,
            "ParallelStrayClose",
            "unpaired_tag",
            MSG_PARALLEL_STRAY_CLOSE,
        ),
        (
            ParallelMarkUnreadable,
            "ParallelMarkUnreadable",
            "unreadable_argument",
            MSG_PARALLEL_MARK_UNREADABLE,
        ),
    ];
    assert_eq!(DetectionPoint::ALL.len(), 21);
    for (i, (point, name, kind, message)) in expected.into_iter().enumerate() {
        assert_eq!(DetectionPoint::ALL[i], point, "ALL の {i} 番目");
        assert_eq!(point.name(), name);
        assert_eq!(format!("{point:?}"), name, "名前は列挙子と同じ綴り");
        assert_eq!(point.kind(), kind, "{name}");
        assert_eq!(point.message(), message, "{name}");
        assert_eq!(
            point.finding(),
            dola::cue::CueFinding {
                point: name,
                kind,
                message
            }
        );
    }
}

/// 文面の定数 16 個の文字列そのもの（`check_script` の答えを 1 バイトも変えない）。文面は `:` を含まない。
#[test]
fn message_constants_verbatim() {
    let all = [
        (
            MSG_UNKNOWN_TAG,
            "areka does not know this tag; playback drops it",
        ),
        (
            MSG_UNKNOWN_COMMAND,
            "no part of areka handles this \\! command; playback ignores it",
        ),
        (
            MSG_MISSING_SURFACE,
            "no such surface in the current shell; playback does not change the surface",
        ),
        (
            MSG_MISSING_BALLOON,
            "no such balloon ID in the current balloon; playback does not change the balloon",
        ),
        (
            MSG_UNCLOSED,
            "the bracket or quote is not closed; playback drops everything from here to the end",
        ),
        (
            MSG_DEFAULTED,
            "the argument is missing or unreadable; playback uses the default value",
        ),
        (MSG_IGNORED, "areka accepts this but it has no effect yet"),
        (
            MSG_ANCHOR_UNCLOSED,
            "the anchor is not closed; playback extends it to the end of the script",
        ),
        (
            MSG_ANCHOR_REOPENED,
            "a new anchor opens before the previous one closes; playback closes the previous one here",
        ),
        (
            MSG_ANCHOR_STRAY_CLOSE,
            "no anchor is open; playback ignores this close",
        ),
        (
            MSG_CHAR_CODE_DROPPED,
            "areka cannot show this character number; playback drops it",
        ),
        (
            MSG_PARALLEL_TAG_IGNORED,
            "this tag has no effect in a parallel flow; playback drops it",
        ),
        (
            MSG_PARALLEL_MARK_MISPLACED,
            "the parallel mark has no effect at this position; playback drops it",
        ),
        (
            MSG_PARALLEL_NESTED_OPEN,
            "a parallel section is already open; playback ignores this open mark",
        ),
        (
            MSG_PARALLEL_STRAY_CLOSE,
            "no parallel section is open; playback ignores this close mark",
        ),
        (
            MSG_PARALLEL_MARK_UNREADABLE,
            "the parallel mark takes 1 or 0; playback drops it",
        ),
    ];
    for (got, want) in all {
        assert_eq!(got, want);
        assert!(!got.contains(':'), "{got}");
    }
    // `\!` は逆斜線 1 つ（逃がしが化けていないこと）。
    assert!(
        MSG_UNKNOWN_COMMAND
            .as_bytes()
            .windows(3)
            .any(|w| w == b" \\!")
    );
    assert!(!MSG_UNKNOWN_COMMAND.contains("\\\\"));
}

/// 位置は文字の数。同じ範囲は数え直さず、前へ進めば差分だけ数え、戻ったら先頭から数え直す。
#[test]
fn char_cursor_counts_chars_forward_and_recounts_backward() {
    let script = "あい\\s[99]う\\x";
    // バイト: あ=0..3 い=3..6 \s[99]=6..12 う=12..15 \x=15..17
    let mut cursor = CharCursor::new(script);
    let p = cursor.place(6..12);
    assert_eq!((p.start, p.end, p.text.as_str()), (2, 8, "\\s[99]"));
    // 同じ命令に 2 件目。
    let p = cursor.place(6..12);
    assert_eq!((p.start, p.end, p.text.as_str()), (2, 8, "\\s[99]"));
    let p = cursor.place(15..17);
    assert_eq!((p.start, p.end, p.text.as_str()), (9, 11, "\\x"));
    let p = cursor.place(0..3);
    assert_eq!((p.start, p.end, p.text.as_str()), (0, 1, "あ"));
    let p = cursor.place(12..15);
    assert_eq!((p.start, p.end, p.text.as_str()), (8, 9, "う"));
}

/// 記録 1 件は `areka::log::error` へ、欄 `ghost`・`point` 付きで、本文は `<kind> <start>-<end> <message>: <text>`。
#[test]
fn record_writes_one_event_with_convention_fields() {
    assert_eq!(RECORD_TARGET, "areka::log::error");
    let place = Place {
        start: 2,
        end: 11,
        text: "\\s[99999]".to_string(),
    };
    let ((), events) = log_capture_kit::capture(|| {
        record("さくら", DetectionPoint::SurfaceAbsent.finding(), &place)
    });
    assert_eq!(events.len(), 1);
    let ev = &events[0];
    assert_eq!(ev.target, RECORD_TARGET);
    assert_eq!(ev.level, tracing::Level::WARN);
    assert_eq!(ev.field_str("ghost"), Some("さくら"));
    assert_eq!(ev.field_str("point"), Some("SurfaceAbsent"));
    assert_eq!(
        ev.message(),
        "missing_surface 2-11 no such surface in the current shell; playback does not change the surface: \\s[99999]"
    );
}

/// 読みの印の全部から点へ（`compile` と `check_script` が同じ写しを使う）。
#[test]
fn read_note_point_every_note() {
    use areka_parsers::sakura::ReadNote;
    let rows = [
        (ReadNote::UnknownTag, DetectionPoint::ReadUnknownTag),
        (ReadNote::Unclosed, DetectionPoint::ReadUnclosed),
        (ReadNote::ArgumentDefaulted, DetectionPoint::ReadDefaulted),
        (ReadNote::ReservedCommand, DetectionPoint::CommandUnhandled),
    ];
    for (note, point) in rows {
        assert_eq!(read_note_point(&note), point, "{note:?}");
    }
}

/// `\!` の点の 6 通り: 誰も拾わなければ値によらず `CommandUnhandled`、拾われて読めない
/// `choicetimeout` だけが `ChoiceTimeoutUnreadable`、ほかは点なし。
#[test]
fn command_point_six_cases() {
    use crate::compile::ChoiceTimeoutDirective::{Default, Delta, Unreadable};
    use DetectionPoint::{ChoiceTimeoutUnreadable, CommandUnhandled};
    let rows = [
        (false, None, Some(CommandUnhandled)),
        (false, Some(Unreadable), Some(CommandUnhandled)),
        (true, None, None),
        (true, Some(Default), None),
        (true, Some(Delta(dola::time::testing::delta_ms(500))), None),
        (true, Some(Unreadable), Some(ChoiceTimeoutUnreadable)),
    ];
    for (handled, choice_timeout, point) in rows {
        assert_eq!(
            command_point(handled, choice_timeout),
            point,
            "{handled} {choice_timeout:?}"
        );
    }
}
