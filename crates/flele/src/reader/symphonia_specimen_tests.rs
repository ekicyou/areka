//! 検体（`tests/specimens/`）を形式ごとに読むテスト。

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::super::{ChannelLayout, LoopTags, OpenError, Reader, SourceInfo, open};
use crate::types::FailureKind;

const FRONT_PAIR: Option<u32> = Some(0b11);

struct Specimen {
    name: &'static str,
    enabled: bool,
    rate: u32,
    channels: u16,
    mask: Option<u32>,
    length: Option<u64>,
    frames: usize,
}

const SPECIMENS: [Specimen; 7] = [
    stereo("pcm.wav", cfg!(feature = "wav"), 8_000, None),
    stereo("adpcm-ms.wav", cfg!(feature = "wav"), 8_000, None),
    stereo("adpcm-ima.wav", cfg!(feature = "wav"), 8_000, None),
    stereo("loop.flac", cfg!(feature = "flac"), 8_000, FRONT_PAIR),
    stereo("loop.ogg", cfg!(feature = "vorbis"), 44_100, FRONT_PAIR),
    stereo("id3v2.mp3", cfg!(feature = "mp3"), 44_100, FRONT_PAIR),
    Specimen {
        name: "no-length.mp3",
        enabled: cfg!(feature = "mp3"),
        rate: 44_100,
        channels: 1,
        mask: Some(1),
        length: None,
        frames: 40 * 1_152,
    },
];

/// 左 440 Hz・振幅 0.5、右 660 Hz・振幅 0.25 の正弦波が、ちょうど 1 秒。
const fn stereo(name: &'static str, enabled: bool, rate: u32, mask: Option<u32>) -> Specimen {
    Specimen {
        name,
        enabled,
        rate,
        channels: 2,
        mask,
        length: Some(rate as u64),
        frames: rate as usize,
    }
}

fn enabled() -> impl Iterator<Item = &'static Specimen> {
    SPECIMENS.iter().filter(|specimen| specimen.enabled)
}

fn path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/specimens")
        .join(name)
}

fn bytes(name: &str) -> Vec<u8> {
    std::fs::read(path(name)).unwrap()
}

fn open_specimen(name: &str) -> Box<dyn Reader> {
    open(&path(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn open_bytes(bytes: &[u8]) -> (TempPath, Box<dyn Reader>) {
    let dir = TempPath::new("reader-specimen");
    let path = dir.child("sound.bin");
    std::fs::write(&path, bytes).unwrap();
    let reader = open(&path).unwrap_or_else(|error| panic!("{error}"));
    (dir, reader)
}

fn open_err(name: &str) -> OpenError {
    match open(&path(name)) {
        Ok(_) => panic!("opened"),
        Err(error) => error,
    }
}

fn read_all(reader: &mut dyn Reader) -> Vec<f32> {
    let mut out = Vec::new();
    while reader.read(&mut out, 700).unwrap() > 0 {}
    out
}

/// 1 チャンネルの中の `hz` の波の、0 番のフレームで位相 0 の成分と、それと 1/4 周期ずれた成分。
fn tone_levels(samples: &[f32], channel: usize, rate: u32, hz: f32) -> (f32, f32) {
    let one: Vec<f32> = samples.iter().copied().skip(channel).step_by(2).collect();
    let (sine, cosine) = one
        .iter()
        .enumerate()
        .fold((0.0, 0.0), |(sine, cosine), (i, sample)| {
            let phase = TAU * hz * i as f32 / rate as f32;
            (sine + sample * phase.sin(), cosine + sample * phase.cos())
        });
    let scale = 2.0 / one.len() as f32;
    (sine * scale, cosine * scale)
}

fn assert_seeks_match(reader: &mut dyn Reader, whole: &[f32], frames: &[usize], name: &str) {
    let channels = usize::from(reader.info().channels.count);
    for &frame in frames {
        reader
            .seek(frame as u64)
            .unwrap_or_else(|error| panic!("{name}, frame {frame}: {error}"));
        assert!(
            read_all(reader) == whole[frame * channels..],
            "{name}, frame {frame}"
        );
    }
}

#[test]
fn every_format_gives_its_info_and_frame_count() {
    for specimen in enabled() {
        let mut reader = open_specimen(specimen.name);
        let info = SourceInfo {
            loop_tags: None,
            ..reader.info().clone()
        };
        assert_eq!(
            info,
            SourceInfo {
                sample_rate: specimen.rate,
                channels: ChannelLayout {
                    count: specimen.channels,
                    mask: specimen.mask,
                },
                length: specimen.length,
                seekable: true,
                loop_tags: None,
            },
            "{}",
            specimen.name
        );
        let samples = read_all(&mut *reader).len();
        assert_eq!(
            samples,
            specimen.frames * usize::from(specimen.channels),
            "{}",
            specimen.name
        );
    }
}

#[test]
fn every_format_holds_the_synthesised_tones_from_frame_zero() {
    for specimen in enabled().filter(|specimen| specimen.channels == 2) {
        let samples = read_all(&mut *open_specimen(specimen.name));
        for (channel, hz, level) in [(0, 440.0, 0.5), (0, 660.0, 0.0), (1, 660.0, 0.25)] {
            let (sine, cosine) = tone_levels(&samples, channel, specimen.rate, hz);
            // LAME は、低いビットレートでは音を 5% ほど下げる。
            assert!(
                (sine - level).abs() < 0.06 * level + 0.005 && cosine.abs() < 0.005,
                "{}: channel {channel}, {hz} Hz: {sine}, {cosine}",
                specimen.name
            );
        }
    }
}

#[test]
fn lossless_formats_keep_every_sample() {
    let expected: Vec<f32> = bytes("pcm.wav")[44..]
        .as_chunks()
        .0
        .iter()
        .map(|&sample| f32::from(i16::from_le_bytes(sample)) / 32_768.0)
        .collect();
    for specimen in enabled() {
        if ["pcm.wav", "loop.flac"].contains(&specimen.name) {
            assert!(
                read_all(&mut *open_specimen(specimen.name)) == expected,
                "{}",
                specimen.name
            );
        }
    }
}

#[test]
fn seek_gives_the_same_samples_as_reading_through() {
    for specimen in enabled() {
        let mut reader = open_specimen(specimen.name);
        let whole = read_all(&mut *reader);
        let last = specimen.frames - 1;
        let mut frames: Vec<usize> = (0..last).step_by(specimen.frames / 40).collect();
        frames.extend([last, 1, last - 20, 0]);
        assert_seeks_match(&mut *reader, &whole, &frames, specimen.name);
        assert!(reader.seek(specimen.frames as u64 + 1).is_err());
    }
}

#[test]
fn mp3_without_the_padding_length_reads_to_the_real_end() {
    if !cfg!(feature = "mp3") {
        return;
    }
    let whole = read_all(&mut *open_specimen("no-length.mp3"));

    let mut tagged = b"ID3\x03\0\0\0\x10\0\0".to_vec();
    tagged.resize(tagged.len() + (0x10 << 14), 0);
    tagged.extend(bytes("no-length.mp3"));
    let (_dir, mut reader) = open_bytes(&tagged);
    assert_eq!(reader.info().length, None);
    assert!(read_all(&mut *reader) == whole);

    let repeated = bytes("no-length.mp3").repeat(6);
    let (_dir, mut reader) = open_bytes(&repeated);
    let whole = read_all(&mut *reader);
    let last = whole.len() - 1;
    assert_seeks_match(&mut *reader, &whole, &[last, 100_000], "repeated");

    let mut other_encoder = bytes("id3v2.mp3");
    let tag = find(&other_encoder, b"Info");
    let encoder = tag + find(&other_encoder[tag..], b"Lavc");
    other_encoder[encoder..encoder + 4].copy_from_slice(b"Some");
    let (_dir, reader) = open_bytes(&other_encoder);
    assert_eq!(reader.info().length, None);
}

#[test]
fn mp3_ends_at_its_length_even_if_other_frames_follow() {
    if !cfg!(feature = "mp3") {
        return;
    }
    let whole = read_all(&mut *open_specimen("id3v2.mp3"));
    let followed = [bytes("id3v2.mp3"), bytes("no-length.mp3")].concat();
    let (_dir, mut reader) = open_bytes(&followed);
    assert_eq!(reader.info().length, Some(44_100));
    assert!(read_all(&mut *reader) == whole);
    let frames = [0, 20_000, 44_099];
    assert_seeks_match(&mut *reader, &whole, &frames, "followed");
}

#[test]
fn seek_is_exact_in_mp3_frames_that_use_bits_from_far_before() {
    if !cfg!(feature = "mp3") {
        return;
    }
    let mut reader = open_specimen("low-rate.mp3");
    let whole = read_all(&mut *reader);
    let length = whole.len() / 2;
    assert_eq!(reader.info().length, Some(length as u64));
    let frames: Vec<usize> = (0..length).step_by(577).collect();
    assert_seeks_match(&mut *reader, &whole, &frames, "low-rate.mp3");
}

#[test]
fn comment_tags_give_the_loop() {
    for (name, enabled, start, length) in [
        ("loop.ogg", cfg!(feature = "vorbis"), 11_025, 22_050),
        ("loop.flac", cfg!(feature = "flac"), 2_000, 5_000),
    ] {
        if enabled {
            assert_eq!(
                open_specimen(name).info().loop_tags,
                Some(LoopTags {
                    start: Some(start),
                    length: Some(length),
                    end: None,
                }),
                "{name}"
            );
        }
    }
    for name in ["pcm.wav", "id3v2.mp3"] {
        if enabled().any(|specimen| specimen.name == name) {
            assert_eq!(open_specimen(name).info().loop_tags, None, "{name}");
        }
    }
}

#[test]
fn comment_tag_names_ignore_case_and_unreadable_values_are_left_out() {
    if !cfg!(feature = "flac") {
        return;
    }
    let start = Some(2_000);
    for (from, to, expected) in [
        ("LOOPSTART", "LoopStart", (start, Some(5_000), None)),
        (
            "LOOPLENGTH=5000",
            "loopend=0007000",
            (start, None, Some(7_000)),
        ),
        (
            "LOOPSTART=2000",
            "LOOPSTART=-200",
            (None, Some(5_000), None),
        ),
        ("LOOPLENGTH=5000", "LOOPLENGTH=5.0s", (start, None, None)),
    ] {
        let mut file = bytes("loop.flac");
        let at = find(&file, from.as_bytes());
        file[at..at + to.len()].copy_from_slice(to.as_bytes());
        let (_dir, reader) = open_bytes(&file);
        let (start, length, end) = expected;
        assert_eq!(
            reader.info().loop_tags,
            Some(LoopTags { start, length, end }),
            "{to}"
        );
    }
}

#[test]
fn ogg_with_opus_or_more_than_one_stream_is_unsupported() {
    if !cfg!(feature = "vorbis") {
        return;
    }
    assert_eq!(open_err("opus.ogg").kind, FailureKind::Unsupported);
    let error = open_err("two-streams.ogg");
    assert_eq!(error.kind, FailureKind::Unsupported);
    assert!(error.message.contains("2 streams"), "{}", error.message);
}

#[test]
fn adpcm_length_uses_the_fact_chunk_only_inside_the_last_block() {
    if !cfg!(feature = "wav") {
        return;
    }
    let block_frames = 1_017u32;
    let padded = 8 * block_frames;
    for (fact, length) in [
        (padded - 1, padded - 1),
        (padded - block_frames + 1, padded - block_frames + 1),
        (padded - block_frames, padded),
        (padded + 1, padded),
        (0, padded),
    ] {
        let mut file = bytes("adpcm-ima.wav");
        let at = find(&file, b"fact") + 8;
        file[at..at + 4].copy_from_slice(&fact.to_le_bytes());
        let (_dir, mut reader) = open_bytes(&file);
        assert_eq!(reader.info().length, Some(u64::from(length)), "{fact}");
        assert_eq!(read_all(&mut *reader).len(), 2 * length as usize, "{fact}");
    }
}

#[test]
fn file_shorter_than_its_known_length_fails_instead_of_ending() {
    for specimen in enabled().filter(|s| s.length.is_some() && s.name != "loop.ogg") {
        let mut file = bytes(specimen.name);
        file.truncate(file.len() * 2 / 3);
        let (_dir, mut reader) = open_bytes(&file);
        assert_eq!(reader.info().length, specimen.length, "{}", specimen.name);
        let mut out = Vec::new();
        assert!(
            reader.read(&mut out, specimen.frames).is_err(),
            "{}",
            specimen.name
        );
    }
}

fn find(bytes: &[u8], pattern: &[u8]) -> usize {
    bytes
        .windows(pattern.len())
        .position(|window| window == pattern)
        .unwrap()
}

#[cfg(feature = "vorbis")]
mod ogg_pages {
    use super::*;

    const CONTINUED: u8 = 1;
    const LAST: u8 = 4;
    /// 検体の途中のパケット 1 つのフレームの数。
    const PACKET_FRAMES: usize = 1_024;

    #[derive(Clone)]
    struct Page {
        flags: u8,
        granule: i64,
        lacing: Vec<u8>,
        body: Vec<u8>,
    }

    fn pages() -> Vec<Page> {
        let file = bytes("loop.ogg");
        let mut rest = &file[..];
        let mut pages = Vec::new();
        while !rest.is_empty() {
            let lacing = rest[27..27 + usize::from(rest[26])].to_vec();
            let body_at = 27 + lacing.len();
            let end = body_at + lacing.iter().map(|&n| usize::from(n)).sum::<usize>();
            pages.push(Page {
                flags: rest[5],
                granule: i64::from_le_bytes(rest[6..14].try_into().unwrap()),
                lacing,
                body: rest[body_at..end].to_vec(),
            });
            rest = &rest[end..];
        }
        pages
    }

    fn write(pages: &[Page]) -> Vec<u8> {
        let mut file = Vec::new();
        for (sequence, page) in pages.iter().enumerate() {
            let mut bytes = b"OggS\0".to_vec();
            bytes.push(page.flags);
            bytes.extend(page.granule.to_le_bytes());
            bytes.extend(1u32.to_le_bytes());
            bytes.extend((sequence as u32).to_le_bytes());
            bytes.extend([0; 4]);
            bytes.push(page.lacing.len() as u8);
            bytes.extend(&page.lacing);
            bytes.extend(&page.body);
            let crc = bytes.iter().fold(0u32, |crc, &byte| {
                (0..8).fold(crc ^ (u32::from(byte) << 24), |crc, _| {
                    (crc << 1) ^ (0x04c1_1db7 * (crc >> 31))
                })
            });
            bytes[22..26].copy_from_slice(&crc.to_le_bytes());
            file.extend(bytes);
        }
        file
    }

    fn shifted(frames: i64) -> Vec<u8> {
        let mut pages = pages();
        for page in &mut pages[2..] {
            page.granule += frames;
        }
        write(&pages)
    }

    #[test]
    fn frames_before_the_stream_start_are_dropped() {
        let whole = read_all(&mut *open_specimen("loop.ogg"));
        let (_dir, mut reader) = open_bytes(&shifted(-5_000));
        assert_eq!(reader.info().length, Some(39_100));
        assert!(read_all(&mut *reader) == whole[2 * 5_000..]);
        let frames = [0, 1, 20_000, 39_099];
        assert_seeks_match(&mut *reader, &whole[2 * 5_000..], &frames, "cut");
    }

    #[test]
    fn stream_that_starts_late_counts_from_its_first_frame() {
        let whole = read_all(&mut *open_specimen("loop.ogg"));
        let (_dir, mut reader) = open_bytes(&shifted(100_000));
        assert_eq!(reader.info().length, Some(44_100));
        assert!(read_all(&mut *reader) == whole);
        assert_seeks_match(&mut *reader, &whole, &[0, 1, 20_000, 44_099], "late");
    }

    #[test]
    fn stream_without_its_last_page_has_no_length_but_reads_to_the_end() {
        let whole = read_all(&mut *open_specimen("loop.ogg"));
        let mut pages = pages();
        pages.pop();
        let frames = pages.last().unwrap().granule as usize;
        let (_dir, mut reader) = open_bytes(&write(&pages));
        assert_eq!(reader.info().length, None);
        assert!(read_all(&mut *reader) == whole[..2 * frames]);
        let seeks = [0, 20_000, frames - 1];
        assert_seeks_match(&mut *reader, &whole[..2 * frames], &seeks, "no last page");
        assert!(reader.seek(frames as u64 + 1).is_err());
    }

    /// 検体の途中のパケットをくり返し、パケットがページをまたぐように詰め直した長い音声。
    fn long_stream(packets: usize, page_segments: usize) -> Vec<u8> {
        const PACKET_BYTES: usize = 600;
        let source = pages();
        let middle: Vec<Vec<u8>> = source[3..6]
            .iter()
            .flat_map(|page| {
                let mut body = &page.body[..];
                page.lacing.iter().map(move |&size| {
                    let (packet, rest) = body.split_at(usize::from(size));
                    body = rest;
                    let mut packet = packet.to_vec();
                    packet.resize(PACKET_BYTES, 0);
                    packet
                })
            })
            .collect();
        let mut segments = Vec::new();
        for packet in middle.iter().cycle().take(packets) {
            segments.extend(packet.chunks(255));
        }

        let mut out = source[..2].to_vec();
        let mut finished = 0;
        let mut continued = false;
        for page in segments.chunks(page_segments) {
            finished += page.iter().filter(|segment| segment.len() < 255).count();
            out.push(Page {
                flags: if continued { CONTINUED } else { 0 },
                granule: (finished as i64 - 1) * PACKET_FRAMES as i64,
                lacing: page.iter().map(|segment| segment.len() as u8).collect(),
                body: page.concat(),
            });
            continued = page.last().unwrap().len() == 255;
        }
        let last = out.last_mut().unwrap();
        last.flags |= LAST;
        last.granule -= 300;
        write(&out)
    }

    #[test]
    fn seek_is_exact_where_packets_cross_pages() {
        for page_segments in [100, 250] {
            let (_dir, mut reader) = open_bytes(&long_stream(1_500, page_segments));
            let length = 1_499 * PACKET_FRAMES - 300;
            assert_eq!(reader.info().length, Some(length as u64));
            let whole = read_all(&mut *reader);
            assert_eq!(whole.len(), 2 * length);

            for frame in (0..length).step_by(60_013).chain([length - 1]) {
                reader
                    .seek(frame as u64)
                    .unwrap_or_else(|error| panic!("frame {frame}: {error}"));
                let mut out = Vec::new();
                reader.read(&mut out, 300).unwrap();
                assert!(
                    out == whole[2 * frame..(2 * (frame + 300)).min(whole.len())],
                    "frame {frame}"
                );
            }
        }
    }
}
