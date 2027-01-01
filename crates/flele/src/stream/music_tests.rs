//! M4A（AAC・ALAC）・ADTS・AIFF の検体を、読み手のスレッドを通して鳴らすテスト。

use temp_path_kit::TempPath;

use super::*;

const AAC: bool = cfg!(feature = "aac");
const ALAC: bool = cfg!(feature = "alac");
const AIFF: bool = cfg!(feature = "aiff");

/// AAC のシークの後の値は、続けて読んだ値と少し違ってよい。440 Hz の検体では、1 フレームのずれは 0.03 の差になる。
const AAC_TOLERANCE: f32 = 0.01;

fn specimen(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/specimens");
    folder.join(name)
}

fn request_of(name: &str, start: u64, looping: Looping) -> OpenRequest {
    OpenRequest {
        path: specimen(name),
        ..request(start, looping)
    }
}

/// 読み手から直に、続けて終わりまで読む。
fn read_whole(name: &str) -> Vec<f32> {
    let mut reader = crate::reader::open(&specimen(name)).unwrap();
    assert_eq!(reader.info().channels.count, 2, "{name}");
    let mut out = Vec::new();
    while reader.read(&mut out, 700).unwrap() > 0 {}
    out
}

fn spawn(request: OpenRequest) -> (Box<dyn ReaderLink>, Receiver<ReaderEvent>) {
    let (sender, events) = channel();
    let events_sender: ReaderEventSender = Arc::new(move |event| drop(sender.send(event)));
    let link = ThreadSpawner.spawn(ID, request, events_sender).unwrap();
    (link, events)
}

#[track_caller]
fn next(events: &Receiver<ReaderEvent>) -> ReaderEvent {
    events.recv_timeout(TIMEOUT).expect("an event")
}

/// ブロックを 1 つ頼んで受け取る。シークは 1 度も成功していない。
#[track_caller]
fn next_block(link: &dyn ReaderLink, events: &Receiver<ReaderEvent>) -> Arc<Block> {
    link.credit(1);
    match next(events) {
        ReaderEvent::Block {
            generation: 0,
            block,
            ..
        } => block,
        other => panic!("{other:?}"),
    }
}

#[track_caller]
fn assert_close(name: &str, played: &[f32], expected: &[f32], tolerance: f32) {
    assert_eq!(played.len(), expected.len(), "{name}");
    let far = |(a, b): (&f32, &f32)| (a - b).abs() > tolerance;
    let differs = played.iter().zip(expected).position(far);
    assert_eq!(differs, None, "{name}: the first different sample");
}

/// 開く前に断られ、知らせも記録も 1 つだけである。
fn assert_starts_outside(request: &OpenRequest) {
    let name = format!("{request:?}");
    let (events, logs) = run_request(request, None, crate::reader::open);
    assert!(
        matches!(
            events[..],
            [ReaderEvent::Failed {
                kind: FailureKind::OutOfRange,
                ..
            }]
        ),
        "{name}: {events:?}"
    );
    let levels: Vec<_> = logs.iter().map(|log| log.level).collect();
    assert_eq!(levels, [Level::WARN], "{name}: {logs:?}");

    let (_link, events) = spawn(request.clone());
    match next(&events) {
        ReaderEvent::Failed { id: ID, kind, .. } => {
            assert_eq!(kind, FailureKind::OutOfRange, "{name}")
        }
        other => panic!("{name}: {other:?}"),
    }
    assert_eq!(events.iter().count(), 0, "{name}");
}

#[test]
fn loops_join_the_region_end_to_the_region_start() {
    // `chapter-short.m4a` の章は 4,410 で終わる。
    let range = Looping::Range {
        start: 10_000,
        end: 20_001,
    };
    let short_range = Looping::Range {
        start: 500,
        end: 1_501,
    };
    for (enabled, name, frames, range, tolerance) in [
        (AAC, "tone.m4a", 46_080, range, AAC_TOLERANCE),
        (AAC, "tone.aac", 46_080, range, AAC_TOLERANCE),
        (AAC, "fragments.m4a", 23_552, range, AAC_TOLERANCE),
        (AAC, "chapter-full.m4a", 23_552, range, AAC_TOLERANCE),
        (AAC, "chapter-short.m4a", 23_552, range, AAC_TOLERANCE),
        (ALAC, "alac.m4a", 2_000, short_range, 0.0),
        (AIFF, "pcm.aiff", 2_000, short_range, 0.0),
    ] {
        if !enabled {
            continue;
        }
        let whole = read_whole(name);
        for looping in [range, Looping::Whole, Looping::FromTags] {
            let case = format!("{name}, {looping:?}");
            let (start, end) = match looping {
                Looping::Range { start, end } => (start as usize, end as usize),
                _ => (0, frames),
            };
            let (link, events) = spawn(request_of(name, 0, looping));
            assert!(
                matches!(next(&events), ReaderEvent::Opened { .. }),
                "{case}"
            );
            let mut played = Vec::new();
            let mut wraps = 0;
            while wraps < 3 {
                let block = next_block(&*link, &events);
                assert!(!block.last, "{case}");
                played.extend_from_slice(&block.pcm);
                wraps += u32::from(block.wraps);
            }
            let again = &whole[start * 2..end * 2];
            let expected = [&whole[..end * 2], again, again].concat();
            assert_close(&case, &played, &expected, tolerance);
        }
    }
}

#[test]
fn seek_beyond_an_unknown_length_is_out_of_range_and_keeps_the_position() {
    if !AAC {
        return;
    }
    for (name, frames) in [("tone.aac", 46_080), ("fragments.m4a", 23_552)] {
        let whole = read_whole(name);
        let (link, events) = spawn(request_of(name, 0, Looping::Off));
        assert!(matches!(
            next(&events),
            ReaderEvent::Opened { info, .. } if info.length.is_none()
        ));
        let mut played = Vec::new();
        for _ in 0..3 {
            played.extend_from_slice(&next_block(&*link, &events).pcm);
        }
        for (asked, frame) in (1..).zip([frames, frames + 1, u64::MAX]) {
            link.seek(frame, asked);
            match next(&events) {
                ReaderEvent::SeekDone {
                    generation, result, ..
                } => assert_eq!(
                    (generation, result),
                    (asked, Err(Error::OutOfRange)),
                    "{name}, {frame}"
                ),
                other => panic!("{name}, {frame}: {other:?}"),
            }
        }
        loop {
            let block = next_block(&*link, &events);
            played.extend_from_slice(&block.pcm);
            if block.last {
                break;
            }
        }
        assert_close(name, &played, &whole, AAC_TOLERANCE);

        let request = request_of(name, 0, Looping::Off);
        let (events, logs) = run_request(&request, Some(frames), crate::reader::open);
        assert!(matches!(
            events[1],
            ReaderEvent::SeekDone {
                result: Err(Error::OutOfRange),
                ..
            }
        ));
        let lines: Vec<_> = logs.iter().map(|log| (log.level, log.message())).collect();
        assert_eq!(
            lines,
            [(Level::WARN, "[reader] could not seek")],
            "{name}: {logs:?}"
        );
    }
}

#[test]
fn start_at_or_after_the_end_is_outside_the_audio() {
    for (enabled, name, frames, is_length_known) in [
        (AAC, "tone.m4a", 46_080, true),
        (AAC, "tone.aac", 46_080, false),
        (AAC, "fragments.m4a", 23_552, false),
        (ALAC, "alac.m4a", 2_000, true),
        (AIFF, "pcm.aiff", 2_000, true),
    ] {
        if !enabled {
            continue;
        }
        let length = crate::reader::open(&specimen(name)).unwrap().info().length;
        assert_eq!(length, is_length_known.then_some(frames), "{name}");
        for start in [frames, frames + 1, u64::MAX] {
            for looping in [Looping::Off, Looping::Whole] {
                assert_starts_outside(&request_of(name, start, looping));
            }
        }
        let (_link, events) = spawn(request_of(name, frames - 1, Looping::Off));
        assert!(
            matches!(next(&events), ReaderEvent::Opened { start, .. } if start == frames - 1),
            "{name}"
        );
    }
}

#[test]
fn loop_from_tags_is_the_whole_file_with_one_log_line() {
    for (enabled, name, end) in [
        (AAC, "tone.m4a", 46_080),
        (AAC, "tone.aac", u64::MAX),
        (ALAC, "alac.m4a", 2_000),
        (AIFF, "pcm.aiff", 2_000),
    ] {
        if !enabled {
            continue;
        }
        let request = request_of(name, 0, Looping::FromTags);
        let (events, logs) = run_request(&request, None, crate::reader::open);
        assert!(
            matches!(events[0], ReaderEvent::Opened { looping, .. } if looping == Some((0, end))),
            "{name}: {:?}",
            events[0]
        );
        let lines: Vec<_> = logs.iter().map(|log| (log.level, log.message())).collect();
        assert_eq!(
            lines,
            [(
                Level::WARN,
                "[reader] no usable loop tags; looping the whole file"
            )],
            "{name}"
        );
    }
}

/// 最初の断片の `trun` で、大きさの表を消し、大きさは最初のサンプルだけに在ると書く。
fn fragments_without_sizes() -> Vec<u8> {
    let mut file = std::fs::read(specimen("fragments.m4a")).unwrap();
    let at = file.windows(4).position(|kind| kind == b"trun").unwrap() + 4;
    assert_eq!(file[at..at + 4], [0, 0, 2, 1]);
    file[at..at + 4].copy_from_slice(&[0, 0, 0, 5]);
    file[at + 12..at + 16].copy_from_slice(&[0, 0, 2, 0]);
    file
}

#[test]
fn a_damaged_file_that_panics_symphonia_is_one_failure_and_one_log_line() {
    if !AAC {
        return;
    }
    let dir = TempPath::new("reader-damaged");
    let path = dir.child("damaged.m4a");
    std::fs::write(&path, fragments_without_sizes()).unwrap();
    let request = OpenRequest {
        path,
        ..request(0, Looping::Off)
    };
    let (events, logs) = run_request(&request, None, crate::reader::open);
    assert!(
        matches!(
            events[..],
            [
                ReaderEvent::Opened { .. },
                ReaderEvent::Failed {
                    kind: FailureKind::Read,
                    ..
                }
            ]
        ),
        "{events:?}"
    );
    let lines: Vec<_> = logs.iter().map(|log| (log.level, log.message())).collect();
    assert_eq!(
        lines,
        [(Level::ERROR, "[reader] the audio reader panicked")]
    );

    let (link, events) = spawn(request);
    assert!(matches!(next(&events), ReaderEvent::Opened { .. }));
    link.credit(1);
    assert!(matches!(
        next(&events),
        ReaderEvent::Failed {
            kind: FailureKind::Read,
            ..
        }
    ));
    assert_eq!(events.iter().count(), 0);
}
