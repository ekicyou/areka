//! M4A（AAC・ALAC）・ADTS・AIFF を読むテストと、M4A の箱を書き換えるテストの道具。

use std::path::Path;

use temp_path_kit::TempPath;

use super::super::{OpenError, Reader, open};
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

/// `tone.aac` の全部の枠の、チャンネルの数を替える。
fn adts_header(channels: u8) -> Vec<u8> {
    let mut file = specimen("tone.aac");
    let mut at = 0;
    while at < file.len() {
        let size = usize::from(file[at + 3] & 3) << 11
            | usize::from(file[at + 4]) << 3
            | usize::from(file[at + 5] >> 5);
        file[at + 2] = file[at + 2] & !1 | channels >> 2;
        file[at + 3] = file[at + 3] & 0x3f | channels << 6;
        at += size;
    }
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
        assert_opens("AAC", &bytes, rate, 2);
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
