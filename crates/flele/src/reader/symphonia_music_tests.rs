//! M4A（AAC・ALAC）・ADTS・AIFF を読むテストと、M4A の箱を書き換えるテストの道具。

use std::path::Path;

use temp_path_kit::TempPath;

use super::super::tests::tone_levels;
use super::super::{OpenError, Reader, open};
use super::itunes_gap;
use crate::types::FailureKind;

const AAC: bool = cfg!(feature = "aac");
const ALAC: bool = cfg!(feature = "alac");
const AIFF: bool = cfg!(feature = "aiff");

/// `tone.m4a` の AAC の設定。
const LC_CONFIG: &[u8] = b"\x12\x10\x56\xe5\0";

pub(in crate::reader) fn specimen(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/specimens");
    std::fs::read(folder.join(name)).unwrap()
}

/// 検体の MP4 の箱の中身を書き換え、外側の箱の大きさも合わせる。同じ名前の箱は最初の物を使う。
/// 音声の位置（`stco`）は直さないので、大きさを変えられるのは `moov` が音声の後ろに在る検体だけである。
pub(in crate::reader) fn edit_box(
    name: &str,
    path: &[&[u8; 4]],
    edit: impl FnOnce(&mut Vec<u8>),
) -> Vec<u8> {
    let mut file = specimen(name);
    let u32_at =
        |file: &[u8], at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    let mut content = 0..file.len();
    let mut boxes = Vec::new();
    for kind in path {
        let mut at = content.start;
        while file[at + 4..at + 8] != **kind {
            at += u32_at(&file, at);
            assert!(at < content.end, "{name}: no {kind:?}");
        }
        boxes.push(at);
        // `meta` だけは、中の箱の前に版の 4 バイトを持つ。
        let head = if *kind == b"meta" { 12 } else { 8 };
        content = at + head..at + u32_at(&file, at);
    }
    let mut inner = file[content.clone()].to_vec();
    edit(&mut inner);
    for at in boxes {
        let size = u32_at(&file, at) - content.len() + inner.len();
        file[at..at + 4].copy_from_slice(&(size as u32).to_be_bytes());
    }
    file.splice(content, inner);
    file
}

fn mp4_box(kind: &[u8; 4], content: &[&[u8]]) -> Vec<u8> {
    let content = content.concat();
    let size = (content.len() + 8) as u32;
    [size.to_be_bytes().as_slice(), kind, &content].concat()
}

/// `tone.m4a` の曲のタグに、iTunes の自由な名前の項目を足す。
fn with_itunes_tag(name: &str, value: &str) -> Vec<u8> {
    let tag = mp4_box(
        b"----",
        &[
            &mp4_box(b"mean", &[&[0; 4], b"com.apple.iTunes"]),
            &mp4_box(b"name", &[&[0; 4], name.as_bytes()]),
            &mp4_box(b"data", &[b"\0\0\0\x01\0\0\0\0", value.as_bytes()]),
        ],
    );
    let path = [b"moov", b"udta", b"meta", b"ilst"];
    edit_box("tone.m4a", &path, |ilst| ilst.extend(tag))
}

/// 1 か所だけに在る並びを、同じ長さの並びに替える。
pub(in crate::reader) fn replace_once(bytes: &mut [u8], from: &[u8], to: &[u8]) {
    let places: Vec<usize> = (0..bytes.len())
        .filter(|&at| bytes[at..].starts_with(from))
        .collect();
    let &[at] = places.as_slice() else {
        panic!("{from:x?} is at {places:?}");
    };
    assert_eq!(from.len(), to.len());
    bytes[at..at + to.len()].copy_from_slice(to);
}

/// 最後に在る名前の `offset` バイト後ろを書き換える。
fn put(bytes: &mut [u8], name: &[u8; 4], offset: usize, value: &[u8]) {
    let at = bytes.windows(4).rposition(|kind| kind == name).unwrap() + 4 + offset;
    bytes[at..at + value.len()].copy_from_slice(value);
}

fn with_moov_text(name: &str, from: &[u8], to: &[u8]) -> Vec<u8> {
    edit_box(name, &[b"moov"], |moov| replace_once(moov, from, to))
}

fn with_mdhd_time_scale(name: &str, time_scale: u32) -> Vec<u8> {
    edit_box(name, &[b"moov"], |moov| {
        put(moov, b"mdhd", 12, &time_scale.to_be_bytes());
    })
}

/// `tone.m4a` のヘッダーを、`index` 番の周波数 `rate` とチャンネルの数に替える。
fn aac_header(index: u16, rate: u32, channels: u16) -> Vec<u8> {
    aac_header_with_field(index, rate, rate, channels)
}

/// `mp4a` の周波数の欄だけを `rate_field` にする。欄は 16 ビットなので、65,535 Hz を超える値は入らない。
fn aac_header_with_field(index: u16, rate: u32, rate_field: u32, channels: u16) -> Vec<u8> {
    edit_box("tone.m4a", &[b"moov"], |moov| {
        put(moov, b"mdhd", 12, &rate.to_be_bytes());
        put(moov, b"mp4a", 24, &(rate_field << 16).to_be_bytes());
        let config = 2 << 11 | index << 7 | channels << 3;
        replace_once(moov, &LC_CONFIG[..2], &config.to_be_bytes());
    })
}

/// `alac.m4a` のヘッダーの周波数とチャンネルの数を替える。
fn alac_header(rate: u32, channels: u8) -> Vec<u8> {
    edit_box("alac.m4a", &[b"moov"], |moov| {
        put(moov, b"mdhd", 12, &rate.to_be_bytes());
        put(moov, b"alac", 4 + 9, &[channels]);
        put(moov, b"alac", 4 + 20, &rate.to_be_bytes());
    })
}

/// `tone.aac` を枠に分ける。
fn adts_frames() -> Vec<Vec<u8>> {
    let mut file = specimen("tone.aac");
    let mut frames = Vec::new();
    while !file.is_empty() {
        let size =
            usize::from(file[3] & 3) << 11 | usize::from(file[4]) << 3 | usize::from(file[5] >> 5);
        let rest = file.split_off(size);
        frames.push(std::mem::replace(&mut file, rest));
    }
    frames
}

/// `tone.aac` の全部の枠の、チャンネルの数を替える。
fn adts_header(channels: u8) -> Vec<u8> {
    let mut frames = adts_frames();
    for frame in &mut frames {
        frame[2] = frame[2] & !1 | channels >> 2;
        frame[3] = frame[3] & 0x3f | channels << 6;
    }
    frames.concat()
}

/// 検体の M4A の `moov` を音声の前へ移し、音声の位置（`stco`）を合わせる。
fn moov_first(name: &str) -> Vec<u8> {
    let path = [b"moov", b"trak", b"mdia", b"minf", b"stbl", b"stco"];
    let mut file = specimen(name);
    let mdat = file.windows(4).position(|kind| kind == b"mdat").unwrap() - 4;
    let size = u32::from_be_bytes(file[mdat..mdat + 4].try_into().unwrap()) as usize;
    let moov_size = file.len() - (mdat + size);
    file = edit_box(name, &path, |stco| {
        assert_eq!(stco[4..8], [0, 0, 0, 1]);
        let at = u32::from_be_bytes(stco[8..].try_into().unwrap()) + moov_size as u32;
        stco[8..].copy_from_slice(&at.to_be_bytes());
    });
    assert_eq!(file[mdat + size + 4..][..4], *b"moov");
    file[mdat..].rotate_right(moov_size);
    file
}

/// 16 ビット・100 フレームの、値が全部 0.5 の AIFF。
fn aiff(rate: u32, channels: u16) -> Vec<u8> {
    let shift = u64::from(rate).leading_zeros();
    let exponent = (16_383 + 63 - shift) as u16;
    let mantissa = u64::from(rate) << shift;
    let samples = [0x40, 0].repeat(100 * usize::from(channels));
    let size = samples.len() as u32;
    [
        b"FORM".as_slice(),
        &(4 + 26 + 16 + size).to_be_bytes(),
        b"AIFFCOMM\0\0\0\x12",
        &channels.to_be_bytes(),
        b"\0\0\0\x64\0\x10",
        &exponent.to_be_bytes(),
        &mantissa.to_be_bytes(),
        b"SSND",
        &(8 + size).to_be_bytes(),
        &[0; 8],
        &samples,
    ]
    .concat()
}

fn open_bytes(bytes: &[u8]) -> (TempPath, Result<Box<dyn Reader>, OpenError>) {
    let dir = TempPath::new("reader-music");
    let path = dir.child("sound.bin");
    std::fs::write(&path, bytes).unwrap();
    let reader = open(&path);
    (dir, reader)
}

fn assert_refused(name: &str, bytes: &[u8], reason: &str) {
    match open_bytes(bytes).1 {
        Ok(_) => panic!("{name}: opened"),
        Err(error) => {
            assert_eq!(error.kind, FailureKind::Unsupported, "{name}: {error}");
            assert!(error.message.contains(reason), "{name}: {error}");
        }
    }
}

/// 開いて、周波数とチャンネルの数を確かめる。
fn assert_opens(name: &str, bytes: &[u8], rate: u32, channels: u16) -> (TempPath, Box<dyn Reader>) {
    let (dir, reader) = open_bytes(bytes);
    let reader = reader.unwrap_or_else(|error| panic!("{name}: {error}"));
    let info = reader.info();
    assert_eq!(
        (info.sample_rate, info.channels.count),
        (rate, channels),
        "{name}"
    );
    (dir, reader)
}

/// 開いて、最初の 500 フレームを返す。
fn first_frames(name: &str, bytes: &[u8], rate: u32, channels: u16) -> Vec<f32> {
    let (_dir, mut reader) = assert_opens(name, bytes, rate, channels);
    let mut out = Vec::new();
    let frames = reader
        .read(&mut out, 500)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(frames > 0, "{name}");
    assert_eq!(out.len(), frames * usize::from(channels), "{name}");
    out
}

/// 終わりまで読む。長さが分かるなら、読めたフレームの数と同じである。
fn read_whole(name: &str, reader: &mut dyn Reader) -> Vec<f32> {
    let mut out = Vec::new();
    while reader
        .read(&mut out, 700)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        > 0
    {}
    let frames = (out.len() / usize::from(reader.info().channels.count)) as u64;
    assert_eq!(reader.info().length.unwrap_or(frames), frames, "{name}");
    out
}

/// 左 440 Hz・振幅 0.5、右 660 Hz・振幅 0.25 の正弦波が、位相 0 から始まる。
fn assert_tones(name: &str, samples: &[f32], rate: u32) {
    for (channel, hz, level) in [
        (0, 440.0, 0.5),
        (0, 660.0, 0.0),
        (1, 660.0, 0.25),
        (1, 440.0, 0.0),
    ] {
        let (sine, cosine) = tone_levels(samples, channel, rate, hz);
        // ffmpeg の AAC は、音を 4% ほど下げる。
        assert!(
            (sine - level).abs() < 0.06 * level + 0.005 && cosine.abs() < 0.01,
            "{name}: channel {channel}, {hz} Hz: {sine}, {cosine}"
        );
    }
}

#[test]
fn unreadable_content_is_refused_with_its_reason() {
    // 22,050 Hz の AAC-LC に、44,100 Hz の SBR が付く。
    let sbr_first = with_moov_text("tone.m4a", LC_CONFIG, b"\x2b\x92\x08\0\0");
    let sbr_after = with_moov_text("tone.m4a", LC_CONFIG, b"\x13\x90\x56\xe5\xa0");
    let mp4 = AAC || ALAC;
    for (enabled, name, bytes, reason) in [
        (
            mp4,
            "protected",
            with_moov_text("tone.m4a", b"mp4a", b"drms"),
            "no readable audio track (the file may be protected by DRM)",
        ),
        (mp4, "opus", specimen("opus.mp4"), "neither AAC nor ALAC"),
        (mp4, "video", specimen("video.mp4"), "video track"),
        (
            mp4,
            "two audio tracks",
            specimen("two-audio.m4a"),
            "more than one audio track",
        ),
        (AAC, "HE-AAC", sbr_first, "HE-AAC or another non-LC AAC"),
        (
            AAC,
            "HE-AAC after AAC-LC",
            sbr_after,
            "HE-AAC (the track is 44100 Hz but its AAC-LC part is 22050 Hz)",
        ),
        (
            AAC,
            "AAC rate mismatch",
            aac_header_with_field(3, 48_000, 44_100, 2),
            "the track is 44100 Hz but its AAC is 48000 Hz",
        ),
        (
            AAC,
            "AAC time scale",
            with_mdhd_time_scale("tone.m4a", 88_200),
            "the time scale is not the sample rate",
        ),
        (
            ALAC,
            "ALAC time scale",
            with_mdhd_time_scale("alac.m4a", 600),
            "the time scale is not the sample rate",
        ),
        (AAC, "AAC 5.1", specimen("six.m4a"), "6 channels"),
        (AAC, "AAC 3.0", aac_header(4, 44_100, 3), "3 channels"),
        (AAC, "ADTS 3.0", adts_header(3), "3 channels"),
        (ALAC, "ALAC 7.1", specimen("eight-alac.m4a"), "8 channels"),
        (ALAC, "ALAC 6.1", alac_header(8_000, 7), "7 channels"),
        (ALAC, "ALAC 999 Hz", alac_header(999, 2), "999 Hz"),
        (
            ALAC,
            "ALAC 200,001 Hz",
            alac_header(200_001, 2),
            "200001 Hz",
        ),
        (AIFF, "IMA ADPCM", specimen("ima4.aifc"), "compression type"),
        (AIFF, "AIFF 9 channels", aiff(8_000, 9), "9 channels"),
        (AIFF, "AIFF 999 Hz", aiff(999, 2), "999 Hz"),
        (AIFF, "AIFF 200,001 Hz", aiff(200_001, 2), "200001 Hz"),
    ] {
        if enabled {
            assert_refused(name, &bytes, reason);
        }
    }
}

#[test]
fn m4a_of_a_disabled_codec_names_its_feature() {
    for (enabled, other, name, reason) in [
        (AAC, ALAC, "tone.m4a", "`aac` is disabled"),
        (ALAC, AAC, "alac.m4a", "`alac` is disabled"),
    ] {
        if other && !enabled {
            assert_refused(name, &specimen(name), reason);
        }
    }
}

#[test]
fn tracks_and_tags_beside_the_audio_do_not_stop_it() {
    let jpeg_track = with_moov_text("video.mp4", b"mp4v", b"jpeg");
    for (enabled, name, bytes, rate) in [
        (
            AAC,
            "chapter-full.m4a",
            specimen("chapter-full.m4a"),
            44_100,
        ),
        (
            AAC,
            "chapter-short.m4a",
            specimen("chapter-short.m4a"),
            44_100,
        ),
        (AAC, "jpeg track", jpeg_track, 44_100),
        (AAC, "tags.m4a", specimen("tags.m4a"), 44_100),
        (AIFF, "tags.aiff", specimen("tags.aiff"), 8_000),
    ] {
        if enabled {
            first_frames(name, &bytes, rate, 2);
        }
    }
}

#[test]
fn readable_channels_and_rates_are_accepted() {
    if AAC {
        first_frames("tone.m4a", &specimen("tone.m4a"), 44_100, 2);
        first_frames("tone.aac", &specimen("tone.aac"), 44_100, 2);
        assert_opens("AAC mono", &aac_header(4, 44_100, 1), 44_100, 1);
        assert_opens("ADTS mono", &adts_header(1), 44_100, 1);
        for (index, rate) in [(11, 8_000), (3, 48_000)] {
            assert_opens("AAC", &aac_header(index, rate, 2), rate, 2);
        }
    }
    if ALAC {
        first_frames("alac.m4a", &specimen("alac.m4a"), 8_000, 2);
        first_frames("six-alac.m4a", &specimen("six-alac.m4a"), 8_000, 6);
        for channels in 1..=6 {
            assert_opens(
                "ALAC",
                &alac_header(8_000, channels),
                8_000,
                channels.into(),
            );
        }
        for rate in [1_000, 96_000, 200_000] {
            first_frames("ALAC", &alac_header(rate, 2), rate, 2);
        }
    }
    if AIFF {
        for channels in 1..=8 {
            for rate in [1_000, 8_000, 200_000] {
                let samples = first_frames("AIFF", &aiff(rate, channels), rate, channels);
                assert_eq!(samples, vec![0.5; 100 * usize::from(channels)]);
            }
        }
    }
}

#[test]
fn aac_rate_over_the_header_field_comes_from_the_audio() {
    if !AAC {
        return;
    }
    // ffmpeg は半分の値を書く。残りは、0 と、上の桁の切れた値。
    for (index, rate, rate_field) in [
        (1, 88_200, 44_100),
        (0, 96_000, 48_000),
        (0, 96_000, 0),
        (0, 96_000, 96_000 & 0xffff),
    ] {
        let bytes = aac_header_with_field(index, rate, rate_field, 2);
        let (_dir, reader) = assert_opens("AAC", &bytes, rate, 2);
        assert_eq!(reader.info().length, Some(46_080));
    }
}

#[test]
fn a_box_added_to_the_tags_leaves_the_audio_as_it_was() {
    if !AAC {
        return;
    }
    let path = [b"moov", b"udta", b"meta", b"ilst"];
    let grown = edit_box("tone.m4a", &path, |ilst| {
        ilst.extend(b"\0\0\0\x0cfree\0\0\0\0");
    });
    let plain = specimen("tone.m4a");
    assert_eq!(grown.len(), plain.len() + 12);
    assert!(first_frames("grown", &grown, 44_100, 2) == first_frames("plain", &plain, 44_100, 2));
}

#[test]
fn fragments_with_a_length_only_in_the_movie_header_have_an_unknown_length() {
    if !AAC {
        return;
    }
    let plain = specimen("fragments.m4a");
    let mut file = plain.clone();
    let duration = file.windows(4).position(|kind| kind == b"mvhd").unwrap() + 20;
    assert_eq!(file[duration..duration + 4], [0; 4]);
    file[duration..duration + 4].copy_from_slice(&23_552_u32.to_be_bytes());
    let (_dir, reader) = open_bytes(&file);
    assert_eq!(reader.unwrap().info().length, None);
    assert!(first_frames("edited", &file, 44_100, 2) == first_frames("plain", &plain, 44_100, 2));
}

#[test]
fn every_format_gives_its_length_and_the_synthesised_tones() {
    // `skip` は、エンコーダーが前に足した余分。
    for (enabled, name, rate, length, frames, skip, tone) in [
        (AAC, "tone.m4a", 44_100, Some(46_080), 46_080, 1_024, 44_100),
        (AAC, "tone.aac", 44_100, None, 46_080, 1_024, 44_100),
        (AAC, "fragments.m4a", 44_100, None, 23_552, 1_024, 22_050),
        (
            AAC,
            "chapter-short.m4a",
            44_100,
            Some(23_552),
            23_552,
            1_024,
            22_050,
        ),
        (
            AAC,
            "chapter-full.m4a",
            44_100,
            Some(23_552),
            23_552,
            1_024,
            22_050,
        ),
        (AAC, "tags.m4a", 44_100, Some(6_144), 6_144, 1_024, 4_410),
        (ALAC, "alac.m4a", 8_000, Some(2_000), 2_000, 0, 2_000),
        (AIFF, "pcm.aiff", 8_000, Some(2_000), 2_000, 0, 2_000),
        (AIFF, "mulaw.aifc", 8_000, Some(800), 800, 0, 800),
        (AIFF, "alaw.aifc", 8_000, Some(800), 800, 0, 800),
        (AIFF, "tags.aiff", 8_000, Some(800), 800, 0, 800),
    ] {
        if !enabled {
            continue;
        }
        let (_dir, mut reader) = assert_opens(name, &specimen(name), rate, 2);
        assert_eq!(reader.info().length, length, "{name}");
        assert_eq!(reader.info().loop_tags, None, "{name}");
        let samples = read_whole(name, &mut *reader);
        assert_eq!(samples.len(), frames * 2, "{name}");
        assert_tones(name, &samples[skip * 2..(skip + tone) * 2], rate);
        if skip > 0 {
            let (sine, cosine) = tone_levels(&samples[..tone * 2], 0, rate, 440.0);
            assert!(sine < 0.2 && cosine < -0.3, "{name}: {sine}, {cosine}");
        }
    }
    if ALAC {
        let (_dir, mut reader) = assert_opens("six", &specimen("six-alac.m4a"), 8_000, 6);
        assert_eq!(reader.info().length, Some(400));
        read_whole("six-alac.m4a", &mut *reader);
    }
}

#[test]
fn m4a_ends_inside_its_last_frame_when_the_header_says_so() {
    if !AAC {
        return;
    }
    let path = [b"moov", b"trak", b"mdia", b"minf", b"stbl", b"stts"];
    let bytes = edit_box("tone.m4a", &path, |stts| {
        let runs = [0, 2, 44, 1_024, 1, 68u32];
        *stts = runs.into_iter().flat_map(u32::to_be_bytes).collect();
    });
    let (_dir, mut reader) = assert_opens("short end", &bytes, 44_100, 2);
    assert_eq!(reader.info().length, Some(45_124));
    let samples = read_whole("short end", &mut *reader);
    let (_dir, mut plain) = assert_opens("plain", &specimen("tone.m4a"), 44_100, 2);
    assert!(samples == read_whole("plain", &mut *plain)[..45_124 * 2]);
}

#[test]
fn itunes_gap_is_removed_only_when_it_fits_the_file() {
    if !AAC {
        return;
    }
    let (_dir, mut plain) = assert_opens("plain", &specimen("tone.m4a"), 44_100, 2);
    let plain = read_whole("plain", &mut *plain);
    let whole = 0..46_080;
    for (value, range) in [
        (
            " 00000000 00000400 000003BC 000000000000AC44 00000000",
            1_024..45_124,
        ),
        (
            " 00000000 00000400 000003BC 000000000000C350",
            whole.clone(),
        ),
        (
            " 00000000 00000400 000003BC 0000000000004E20",
            whole.clone(),
        ),
        (
            " 00000000 00000400 000003BC 00000000000xAC44",
            whole.clone(),
        ),
    ] {
        let bytes = with_itunes_tag("iTunSMPB", value);
        let (_dir, mut reader) = assert_opens(value, &bytes, 44_100, 2);
        assert_eq!(reader.info().length, Some(range.len() as u64), "{value}");
        let samples = read_whole(value, &mut *reader);
        assert!(
            samples == plain[range.start * 2..range.end * 2],
            "{value}: the samples"
        );
        if range != whole {
            assert_tones(value, &samples, 44_100);
        }
    }
}

#[test]
fn itunes_gap_fits_up_to_the_padding_at_the_end() {
    const GAP: Option<(i64, u64)> = Some((1_024, 44_100));
    for (value, end, gap) in [
        ("0 400 0 AC44", 45_124, GAP),
        ("0 400 0 AC44", 45_123, None),
        ("0 400 0 AC44", 45_125, None),
        ("0 400 3BC ac44", 45_124, GAP),
        ("0 400 3BC AC44", 46_080, GAP),
        ("0 400 3BC AC44", 46_081, None),
        (
            "00000000 00000840 000001CA 00000000003F31F6",
            4_144_128,
            Some((2_112, 4_141_558)),
        ),
        ("0 400 0 0", 1_024, None),
        ("0 400 0", 1_024, None),
        ("", 0, None),
        ("0 400 FFFFFFFFFFFFFFFF AC44", 46_080, GAP),
        ("0 FFFFFFFFFFFFFFFF 0 1", 46_080, None),
        ("0 1 0 FFFFFFFFFFFFFFFF", 46_080, None),
        ("0 8000000000000000 0 1", u64::MAX, None),
        ("0 10000000000000000 0 1", 46_080, None),
    ] {
        assert_eq!(itunes_gap(value, end), gap, "{value:?}, {end}");
    }
}

#[test]
fn loop_tags_of_m4a_are_not_read() {
    if AAC {
        let bytes = with_itunes_tag("LOOPSTART", "1000");
        let (_dir, reader) = assert_opens("loop", &bytes, 44_100, 2);
        assert_eq!(reader.info().loop_tags, None);
    }
}

/// 約 41 か所へシークして終わりまで読み、続けて読んだときと比べる。どのシークも、終わりまで読んだ後になる。
/// `sine` は、基準の音の前の余分。位相も見る。エンコーダーは音の大きさを変えるので、位相の角度だけを比べる。
fn assert_seeks(name: &str, bytes: &[u8], tolerance: f32, sine: Option<usize>) {
    /// 440 Hz と 660 Hz の周期が、44,100 Hz でちょうど入る。
    const WINDOW: usize = 4_410;
    let (_dir, reader) = open_bytes(bytes);
    let mut reader = reader.unwrap_or_else(|error| panic!("{name}: {error}"));
    let rate = reader.info().sample_rate;
    let whole = read_whole(name, &mut *reader);
    let length = whole.len() / 2;
    let last = length - 1;
    let mut frames: Vec<usize> = (0..last).step_by(length / 40).collect();
    frames.extend([last, 1, last - 20, 0]);
    for frame in frames {
        reader
            .seek(frame as u64)
            .unwrap_or_else(|error| panic!("{name}, frame {frame}: {error}"));
        let mut out = Vec::new();
        while reader
            .read(&mut out, 700)
            .unwrap_or_else(|error| panic!("{name}, frame {frame}: {error}"))
            > 0
        {}
        let rest = &whole[frame * 2..];
        assert_eq!(out.len(), rest.len(), "{name}, frame {frame}");
        let difference = out
            .iter()
            .zip(rest)
            .fold(0.0f32, |worst, (a, b)| worst.max((a - b).abs()));
        assert!(
            difference <= tolerance,
            "{name}, frame {frame}: differs by {difference}"
        );
        let Some(at) = sine.and_then(|skip| frame.checked_sub(skip)) else {
            continue;
        };
        if at + WINDOW > rate as usize || out.len() < WINDOW * 2 {
            continue;
        }
        for (channel, hz) in [(0, 440.0), (1, 660.0)] {
            let turns = f64::from(hz) * at as f64 / f64::from(rate);
            let (sine, cosine) = tone_levels(&out[..WINDOW * 2], channel, rate, hz);
            let off = f64::from(cosine.atan2(sine)) / std::f64::consts::TAU - turns;
            assert!(
                (off - off.round()).abs() < 0.1,
                "{name}, frame {frame}, {hz} Hz: {sine}, {cosine}"
            );
        }
    }
}

/// AAC のシークの後の値は、続けて読んだ値と少し違ってよい。
const AAC_TOLERANCE: f32 = 0.01;

#[test]
fn seek_in_adts_is_at_the_frame() {
    if AAC {
        assert_seeks(
            "tone.aac",
            &specimen("tone.aac"),
            AAC_TOLERANCE,
            Some(1_024),
        );
    }
}

#[test]
fn seek_in_m4a_aac_is_at_the_frame_even_after_the_end() {
    if !AAC {
        return;
    }
    assert_seeks(
        "tone.m4a",
        &specimen("tone.m4a"),
        AAC_TOLERANCE,
        Some(1_024),
    );
    let gap = " 00000000 00000400 000003BC 000000000000AC44 00000000";
    let bytes = with_itunes_tag("iTunSMPB", gap);
    assert_seeks("iTunSMPB", &bytes, AAC_TOLERANCE, Some(0));
}

#[test]
fn seek_in_fragmented_m4a_is_at_the_frame() {
    if AAC {
        let bytes = specimen("fragments.m4a");
        assert_seeks("fragments.m4a", &bytes, AAC_TOLERANCE, Some(1_024));
    }
}

#[test]
fn seek_succeeds_beside_a_chapter_track_as_long_as_the_audio_or_shorter() {
    if !AAC {
        return;
    }
    for name in ["chapter-full.m4a", "chapter-short.m4a"] {
        assert_seeks(name, &specimen(name), AAC_TOLERANCE, Some(1_024));
    }
}

#[test]
fn seek_in_m4a_with_an_empty_track_is_at_the_frame() {
    if !AAC {
        return;
    }
    let mut bytes = specimen("chapter-full.m4a");
    let last = |name: &[u8; 4]| bytes.windows(4).rposition(|kind| kind == name).unwrap();
    assert!(
        last(b"text") > last(b"soun"),
        "the last track is the chapters"
    );
    for (table, count) in [(b"stts", 4), (b"stsc", 4), (b"stsz", 8), (b"stco", 4)] {
        put(&mut bytes, table, count, &[0; 4]);
    }
    assert_seeks("empty track", &bytes, AAC_TOLERANCE, Some(1_024));
}

#[test]
fn seek_in_alac_and_aiff_gives_the_same_samples() {
    for (enabled, name) in [(ALAC, "alac.m4a"), (AIFF, "pcm.aiff")] {
        if enabled {
            assert_seeks(name, &specimen(name), 0.0, None);
        }
    }
}

/// 開いて終わりまで読む。読めたフレームの数と、終わりの誤りを返す。
fn read_to_end(name: &str, bytes: &[u8]) -> (usize, Option<String>) {
    let (_dir, reader) = open_bytes(bytes);
    let mut reader = reader.unwrap_or_else(|error| panic!("{name}: {error}"));
    let channels = usize::from(reader.info().channels.count);
    let mut out = Vec::new();
    let error = loop {
        match reader.read(&mut out, 700) {
            Ok(0) => break None,
            Ok(_) => assert!(out.len() < 200_000, "{name}: never ends"),
            Err(error) => break Some(error.0),
        }
    };
    (out.len() / channels, error)
}

fn assert_reads_to_end(name: &str, bytes: &[u8], frames: usize, error: Option<&str>) {
    let (read, ended) = read_to_end(name, bytes);
    assert_eq!((read, ended.as_deref()), (frames, error), "{name}");
}

const END_OF_FILE: Option<&str> = Some("unexpected end of file");

#[test]
fn adts_cut_inside_a_frame_fails_after_the_whole_frames() {
    if !AAC {
        return;
    }
    let file = specimen("tone.aac");
    let whole: usize = adts_frames()[..20].iter().map(Vec::len).sum();
    let header = 7;
    for (name, size, frames, error) in [
        ("whole", file.len(), 46_080, None),
        ("between frames", whole, 20_480, None),
        // symphonia は、頭の途中で終わるファイルを、切れ目で終わる物と同じに返す。
        ("inside a header", whole + header - 1, 20_480, None),
        ("after a header", whole + header, 20_480, END_OF_FILE),
        ("inside a frame", whole + 100, 20_480, END_OF_FILE),
        ("without the last byte", file.len() - 1, 45_056, END_OF_FILE),
    ] {
        assert_reads_to_end(name, &file[..size], frames, error);
    }
}

#[test]
fn seek_in_cut_adts_fails_from_the_cut_on() {
    if !AAC {
        return;
    }
    let whole: usize = adts_frames()[..20].iter().map(Vec::len).sum();
    let (_dir, reader) = open_bytes(&specimen("tone.aac")[..whole + 100]);
    let mut reader = reader.unwrap_or_else(|error| panic!("{error}"));
    for frame in [20_480, 21_504, 22_528, 100_000] {
        assert!(reader.seek(frame).is_err(), "frame {frame}");
    }
    let mut out = Vec::new();
    reader.seek(20_479).unwrap();
    assert_eq!(reader.read(&mut out, 1).unwrap(), 1);
    let error = reader.read(&mut out, 1).unwrap_err().0;
    assert_eq!(Some(error.as_str()), END_OF_FILE);
}

#[test]
fn cut_m4a_and_aiff_fail_at_opening_or_at_the_first_read() {
    for (enabled, name, frames) in [(AAC, "tone.m4a", 46_080), (ALAC, "alac.m4a", 2_000)] {
        if !enabled {
            continue;
        }
        let file = specimen(name);
        for size in [file.len() / 2, file.len() - 1] {
            assert_refused(name, &file[..size], "missing moov atom");
        }
        let file = moov_first(name);
        assert_reads_to_end(name, &file, frames, None);
        for size in [file.len() / 2, file.len() - 1] {
            let error = "malformed stream: isomp4: no atom pending read";
            assert_reads_to_end(name, &file[..size], 0, Some(error));
        }
    }
    if AIFF {
        for name in ["pcm.aiff", "mulaw.aifc"] {
            let file = specimen(name);
            for size in [file.len() / 2, file.len() - 1] {
                assert_refused(name, &file[..size], "unexpected end of file");
            }
        }
    }
}

#[test]
fn damaged_audio_is_read_to_the_end_or_fails() {
    fn flip(bytes: &mut [u8], step: usize) {
        for byte in bytes.iter_mut().skip(step / 2).step_by(step) {
            *byte ^= 0x55;
        }
    }
    fn fill_half(bytes: &mut [u8], value: u8) {
        let half = bytes.len() / 2;
        bytes[half..].fill(value);
    }
    let adts = |edit: &dyn Fn(&mut [u8])| {
        let mut frames = adts_frames();
        edit(&mut frames[20]);
        frames.concat()
    };
    let mdat = |name, edit: &dyn Fn(&mut [u8])| edit_box(name, &[b"mdat"], |mdat| edit(mdat));
    let chunk_place = |name| {
        let path = [b"moov", b"trak", b"mdia", b"minf", b"stbl", b"stco"];
        edit_box(name, &path, |stco| stco[8..12].fill(0xff))
    };
    let invalid = Some("malformed stream: aac: invalid data");
    if AAC {
        for (name, bytes, frames, error) in [
            (
                "ADTS flipped",
                adts(&|frame| flip(&mut frame[7..], 7)),
                20_480,
                invalid,
            ),
            (
                "ADTS zeros",
                adts(&|frame| frame[7..].fill(0)),
                20_480,
                invalid,
            ),
            (
                "ADTS ones",
                adts(&|frame| frame[7..].fill(0xff)),
                46_080,
                None,
            ),
            (
                "ADTS header",
                adts(&|frame| frame[..7].fill(0)),
                20_480,
                invalid,
            ),
            (
                "ADTS frame size",
                adts(&|frame| frame[4] ^= 0x10),
                20_480,
                Some("unexpected end of bitstream"),
            ),
            (
                "M4A flipped",
                mdat("tone.m4a", &|mdat| flip(mdat, 7)),
                0,
                invalid,
            ),
            (
                "M4A zeros",
                mdat("tone.m4a", &|mdat| fill_half(mdat, 0)),
                21_504,
                invalid,
            ),
            ("M4A chunk place", chunk_place("tone.m4a"), 0, END_OF_FILE),
        ] {
            assert_reads_to_end(name, &bytes, frames, error);
        }
    }
    if ALAC {
        for (name, bytes, frames, error) in [
            (
                "ALAC flipped",
                mdat("alac.m4a", &|mdat| flip(mdat, 3)),
                0,
                Some("malformed stream: alac: unused header bits not 0"),
            ),
            (
                "ALAC flipped thinly",
                mdat("alac.m4a", &|mdat| flip(mdat, 50)),
                2_000,
                None,
            ),
            (
                "ALAC zeros",
                mdat("alac.m4a", &|mdat| fill_half(mdat, 0)),
                2_000,
                None,
            ),
            ("ALAC chunk place", chunk_place("alac.m4a"), 0, END_OF_FILE),
        ] {
            assert_reads_to_end(name, &bytes, frames, error);
        }
    }
    if AIFF {
        let chunk = |name, offset, value: u32| {
            let mut file = specimen("pcm.aiff");
            put(&mut file, name, offset, &value.to_be_bytes());
            file
        };
        for (name, bytes, reason) in [
            ("FORM size", chunk(b"FORM", 0, 0), "invalid riff length"),
            (
                "COMM size",
                chunk(b"COMM", 0, u32::MAX),
                "chunk length exceeds parent",
            ),
            (
                "SSND size",
                chunk(b"SSND", 0, u32::MAX),
                "chunk length exceeds parent",
            ),
            (
                "small SSND size",
                chunk(b"SSND", 0, 4),
                "invalid chunk size for sound chunk",
            ),
            (
                "SSND offset",
                chunk(b"SSND", 4, u32::MAX),
                "sound data offset too large",
            ),
        ] {
            assert_refused(name, &bytes, reason);
        }
    }
}
