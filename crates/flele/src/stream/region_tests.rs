use log_capture_kit::capture;

use super::*;
use crate::reader::{ChannelLayout, LoopTags};
use crate::types::{FailureKind, Looping, Position};

const LENGTH: u64 = 1000;

fn info(length: Option<u64>) -> SourceInfo {
    SourceInfo {
        sample_rate: 48_000,
        channels: ChannelLayout {
            count: 2,
            mask: None,
        },
        length,
        seekable: true,
        loop_tags: None,
    }
}

fn tagged(length: Option<u64>, tags: [Option<u64>; 3]) -> SourceInfo {
    SourceInfo {
        loop_tags: Some(LoopTags {
            start: tags[0],
            length: tags[1],
            end: tags[2],
        }),
        ..info(length)
    }
}

/// 検査の結果と、出た記録の行。
fn run(
    start: Position,
    looping: Looping,
    info: &SourceInfo,
) -> (Result<Checked, OpenError>, Vec<String>) {
    let open = OpenRequest {
        path: "a.wav".into(),
        start,
        looping,
    };
    let (result, events) = capture(|| check(SoundId(7), &open, info));
    let lines = events.iter().map(|e| e.message().to_owned()).collect();
    (result, lines)
}

#[track_caller]
fn accepts(
    start: Position,
    looping: Looping,
    info: &SourceInfo,
    frame: u64,
    region: Option<(u64, Option<u64>)>,
    logged: usize,
) {
    let (result, lines) = run(start, looping, info);
    let expected = Checked {
        start: frame,
        looping: region.map(|(start, end)| Region { start, end }),
    };
    assert_eq!(result.expect("accepted"), expected);
    assert_eq!(lines.len(), logged, "{lines:?}");
    assert!(lines.iter().all(|line| line.starts_with("[reader] ")));
}

#[track_caller]
fn rejects(start: Position, looping: Looping, info: &SourceInfo) {
    let (result, lines) = run(start, looping, info);
    assert_eq!(result.expect_err("rejected").kind, FailureKind::OutOfRange);
    // 失敗の記録は呼ぶ側が書く。
    assert!(lines.is_empty(), "{lines:?}");
}

fn range(start: u64, end: u64) -> Looping {
    Looping::Range { start, end }
}

#[test]
fn start_position_inside_the_length() {
    let info = info(Some(LENGTH));
    for frame in [0, 1, LENGTH - 1] {
        accepts(Position::Frame(frame), Looping::Off, &info, frame, None, 0);
    }
    for frame in [LENGTH, LENGTH + 1, u64::MAX] {
        rejects(Position::Frame(frame), Looping::Off, &info);
    }
}

#[test]
fn start_time_is_converted_to_a_frame() {
    let info = info(Some(48_000));
    // 1 フレームは約 208.3 単位（100ns）。
    for (time, frame) in [
        (0, 0),
        (-104, 0),
        (104, 0),
        (105, 1),
        (10_000_000 - 105, 47_999),
    ] {
        accepts(Position::Time(time), Looping::Off, &info, frame, None, 0);
    }
    for time in [-105, 10_000_000 - 104, 10_000_000, i64::MIN, i64::MAX] {
        rejects(Position::Time(time), Looping::Off, &info);
    }
}

#[test]
fn empty_audio_plays_from_the_top_but_cannot_loop() {
    let info = info(Some(0));
    accepts(Position::Frame(0), Looping::Off, &info, 0, None, 0);
    rejects(Position::Frame(1), Looping::Off, &info);
    rejects(Position::Frame(0), Looping::Whole, &info);
    rejects(Position::Frame(0), Looping::FromTags, &info);
}

#[test]
fn unknown_length_has_no_end_check() {
    let info = info(None);
    let far = u64::MAX - 1;
    accepts(Position::Frame(far), Looping::Off, &info, far, None, 0);
    accepts(
        Position::Frame(0),
        Looping::Whole,
        &info,
        0,
        Some((0, None)),
        0,
    );
    accepts(
        Position::Frame(0),
        range(5, far),
        &info,
        0,
        Some((5, Some(far))),
        0,
    );
    rejects(Position::Frame(0), range(5, 5), &info);
    rejects(Position::Time(-105), Looping::Off, &info);
}

#[test]
fn loop_range() {
    let info = info(Some(LENGTH));
    let whole = Some((0, Some(LENGTH)));
    accepts(Position::Frame(0), Looping::Whole, &info, 0, whole, 0);
    accepts(Position::Frame(0), range(0, LENGTH), &info, 0, whole, 0);
    accepts(
        Position::Frame(3),
        range(LENGTH - 1, LENGTH),
        &info,
        3,
        Some((LENGTH - 1, Some(LENGTH))),
        0,
    );
    for looping in [
        range(0, 0),
        range(5, 5),
        range(6, 5),
        range(0, LENGTH + 1),
        range(LENGTH, LENGTH + 1),
        range(0, u64::MAX),
    ] {
        rejects(Position::Frame(0), looping, &info);
    }
}

#[test]
fn loop_from_tags() {
    for tags in [
        [Some(10), Some(20), None],
        [Some(10), None, Some(30)],
        // 長さと終わりの両方があれば長さ。
        [Some(10), Some(20), Some(999)],
    ] {
        let info = tagged(Some(LENGTH), tags);
        let region = Some((10, Some(30)));
        accepts(Position::Frame(0), Looping::FromTags, &info, 0, region, 0);
    }
    let info = tagged(None, [Some(10), None, Some(u64::MAX)]);
    let region = Some((10, None));
    accepts(Position::Frame(0), Looping::FromTags, &info, 0, region, 0);
}

#[test]
fn unusable_tags_loop_the_whole_file_and_log_once() {
    let whole = Some((0, Some(LENGTH)));
    let fallback = |info: &SourceInfo, region| {
        accepts(Position::Frame(0), Looping::FromTags, info, 0, region, 1);
    };
    fallback(&info(Some(LENGTH)), whole);
    fallback(&info(None), Some((0, None)));
    for tags in [
        [None, Some(20), Some(30)],
        [Some(10), None, None],
        [Some(10), Some(0), None],
        [Some(30), None, Some(30)],
        [Some(31), None, Some(30)],
        [Some(10), None, Some(LENGTH + 1)],
        [Some(10), Some(LENGTH), None],
        [Some(10), Some(u64::MAX), Some(30)],
    ] {
        fallback(&tagged(Some(LENGTH), tags), whole);
    }
}

#[test]
fn tags_are_ignored_unless_asked_for() {
    let info = tagged(Some(LENGTH), [Some(10), Some(20), None]);
    accepts(Position::Frame(0), Looping::Off, &info, 0, None, 0);
    let whole = Some((0, Some(LENGTH)));
    accepts(Position::Frame(0), Looping::Whole, &info, 0, whole, 0);
}

#[test]
fn unseekable_audio_starts_from_the_top_and_logs_once() {
    let info = SourceInfo {
        seekable: false,
        ..info(Some(LENGTH))
    };
    for start in [Position::Frame(500), Position::Time(10_000)] {
        accepts(start, Looping::Off, &info, 0, None, 1);
    }
    for start in [Position::Frame(0), Position::Time(104)] {
        accepts(start, Looping::Off, &info, 0, None, 0);
    }
    rejects(Position::Frame(LENGTH), Looping::Off, &info);
}

#[test]
fn looping_start_must_be_before_the_region_end() {
    let info = tagged(Some(LENGTH), [Some(10), Some(20), None]);
    for looping in [range(10, 30), Looping::FromTags] {
        let region = Some((10, Some(30)));
        accepts(Position::Frame(29), looping, &info, 29, region, 0);
        rejects(Position::Frame(30), looping, &info);
    }
}

#[test]
fn loop_end_is_checked_against_the_start_actually_used() {
    let info = SourceInfo {
        seekable: false,
        ..info(Some(LENGTH))
    };
    let region = Some((10, Some(30)));
    accepts(Position::Frame(500), range(10, 30), &info, 0, region, 1);
}

#[test]
fn max_end_means_end_of_file_only_on_unknown_length() {
    let whole = range(10, u64::MAX);
    let unknown = info(None);
    let far = u64::MAX - 1;
    accepts(
        Position::Frame(far),
        whole,
        &unknown,
        far,
        Some((10, None)),
        0,
    );
    accepts(
        Position::Frame(far),
        Looping::Whole,
        &unknown,
        far,
        Some((0, None)),
        0,
    );
    rejects(Position::Frame(0), range(u64::MAX, u64::MAX), &unknown);
    rejects(Position::Frame(0), whole, &info(Some(LENGTH)));
}
