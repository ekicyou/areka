//! 合成した wav を読むテスト。

use std::path::PathBuf;

use temp_path_kit::TempPath;

use super::super::{ChannelLayout, OpenError, Reader, SourceInfo, open};
use crate::types::FailureKind;

const RATE: u32 = 44_100;
const PCM: u16 = 1;
const MS_ADPCM: u16 = 2;
const FLOAT: u16 = 3;
const IMA_ADPCM: u16 = 0x11;
const EXTENSIBLE: u16 = 0xfffe;
const ADPCM_BLOCK: u16 = 256;

fn fmt(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
    let frame = channels * (bits / 8);
    let mut fmt = Vec::new();
    fmt.extend(tag.to_le_bytes());
    fmt.extend(channels.to_le_bytes());
    fmt.extend(rate.to_le_bytes());
    fmt.extend((rate * u32::from(frame)).to_le_bytes());
    fmt.extend(frame.to_le_bytes());
    fmt.extend(bits.to_le_bytes());
    fmt
}

/// `sizes` は RIFF と data の長さの欄。
fn riff(fmt: &[u8], data: &[u8], sizes: (u32, u32)) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend(sizes.0.to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend((fmt.len() as u32).to_le_bytes());
    file.extend(fmt);
    file.extend(b"data");
    file.extend(sizes.1.to_le_bytes());
    file.extend(data);
    file
}

fn wav(fmt: &[u8], data: &[u8]) -> Vec<u8> {
    let len = data.len() as u32;
    riff(fmt, data, (20 + fmt.len() as u32 + len, len))
}

/// 左がフレームの番号、右がその符号違い。
fn stereo_data(frames: i16) -> Vec<u8> {
    (0..frames)
        .flat_map(|i| [i, -i])
        .flat_map(i16::to_le_bytes)
        .collect()
}

fn stereo_samples(frames: std::ops::Range<i16>) -> Vec<f32> {
    frames
        .flat_map(|i| [i, -i])
        .map(|v| f32::from(v) / 32_768.0)
        .collect()
}

fn adpcm_fmt(tag: u16, channels: u16) -> Vec<u8> {
    let mut fmt = fmt(tag, channels, RATE, 4);
    fmt[12..14].copy_from_slice(&ADPCM_BLOCK.to_le_bytes());
    let extra = if tag == MS_ADPCM { 32u16 } else { 2 };
    fmt.extend(extra.to_le_bytes());
    fmt.resize(fmt.len() + usize::from(extra), 0);
    fmt
}

/// 1 ブロックのフレームの数。
fn adpcm_block_frames(tag: u16, channels: u16) -> usize {
    let (head_bytes, head_frames) = if tag == MS_ADPCM { (7, 2) } else { (4, 1) };
    usize::from((ADPCM_BLOCK - head_bytes * channels) * 2 / channels + head_frames)
}

/// ブロックの最初のフレームの値。
fn adpcm_head(block: usize) -> i16 {
    block as i16 * 100 - 2_000
}

fn adpcm_data(tag: u16, channels: u16, blocks: usize) -> Vec<u8> {
    let mut data = Vec::new();
    for block in 0..blocks {
        let each_channel = usize::from(channels);
        let head = adpcm_head(block).to_le_bytes();
        if tag == MS_ADPCM {
            data.extend([0].repeat(each_channel));
            data.extend(64i16.to_le_bytes().repeat(each_channel));
            data.extend(head.repeat(2 * each_channel));
        } else {
            data.extend([head[0], head[1], 20, 0].repeat(each_channel));
        }
        let end = (block + 1) * usize::from(ADPCM_BLOCK);
        data.extend((data.len()..end).map(|i| [0x01, 0x13, 0x20, 0x32, 0x11][i % 5]));
    }
    data
}

fn write(bytes: &[u8]) -> (TempPath, PathBuf) {
    let dir = TempPath::new("reader-wav");
    let path = dir.child("sound.wav");
    std::fs::write(&path, bytes).unwrap();
    (dir, path)
}

fn open_bytes(bytes: &[u8]) -> (TempPath, Box<dyn Reader>) {
    let (dir, path) = write(bytes);
    let reader = open(&path).unwrap_or_else(|error| panic!("{error}"));
    (dir, reader)
}

fn open_err(bytes: &[u8]) -> OpenError {
    let (_dir, path) = write(bytes);
    match open(&path) {
        Ok(_) => panic!("opened"),
        Err(error) => error,
    }
}

fn read_all(reader: &mut dyn Reader, max_frames: usize) -> Vec<f32> {
    let channels = usize::from(reader.info().channels.count);
    let mut out = Vec::new();
    loop {
        let before = out.len();
        let added = reader.read(&mut out, max_frames).unwrap();
        assert!(added <= max_frames);
        assert_eq!(out.len() - before, added * channels);
        if added == 0 {
            return out;
        }
    }
}

#[test]
fn pcm_wav_gives_its_info_and_every_sample() {
    let (_dir, mut reader) = open_bytes(&wav(&fmt(PCM, 2, RATE, 16), &stereo_data(3_000)));
    assert_eq!(
        *reader.info(),
        SourceInfo {
            sample_rate: RATE,
            channels: ChannelLayout {
                count: 2,
                mask: None
            },
            length: Some(3_000),
            seekable: true,
            loop_tags: None,
        }
    );
    assert_eq!(read_all(&mut *reader, 700), stereo_samples(0..3_000));
}

#[test]
fn read_fills_the_requested_frames_and_appends() {
    let (_dir, mut reader) = open_bytes(&wav(&fmt(PCM, 2, RATE, 16), &stereo_data(3_000)));
    let mut out = vec![9.0];
    assert_eq!(reader.read(&mut out, 2_500).unwrap(), 2_500);
    assert_eq!(out[0], 9.0);
    assert_eq!(out[1..], stereo_samples(0..2_500));
    assert_eq!(reader.read(&mut out, 2_500).unwrap(), 500);
    assert_eq!(reader.read(&mut out, 2_500).unwrap(), 0);
}

#[test]
fn other_sample_types_are_converted() {
    let eight_bit = [0u8, 64, 128, 192];
    let (_dir, mut reader) = open_bytes(&wav(&fmt(PCM, 1, RATE, 8), &eight_bit));
    assert_eq!(read_all(&mut *reader, 64), [-1.0, -0.5, 0.0, 0.5]);

    let floats: Vec<u8> = [0.25f32, -0.75]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let (_dir, mut reader) = open_bytes(&wav(&fmt(FLOAT, 1, 48_000, 32), &floats));
    assert_eq!(reader.info().sample_rate, 48_000);
    assert_eq!(read_all(&mut *reader, 64), [0.25, -0.75]);
}

#[test]
fn seek_starts_at_the_exact_frame() {
    let (_dir, mut reader) = open_bytes(&wav(&fmt(PCM, 2, RATE, 16), &stereo_data(3_000)));
    for frame in [1, 1_151, 1_152, 1_153, 2_999, 700, 0] {
        reader.seek(frame as u64).unwrap();
        assert_eq!(
            read_all(&mut *reader, 700),
            stereo_samples(frame..3_000),
            "{frame}"
        );
    }
}

#[test]
fn seek_to_the_end_reads_nothing_and_past_it_fails() {
    for frames in [3_000, 1_152] {
        let (_dir, mut reader) = open_bytes(&wav(&fmt(PCM, 2, RATE, 16), &stereo_data(frames)));
        reader.seek(frames as u64).unwrap();
        assert_eq!(read_all(&mut *reader, 700), []);
        assert!(reader.seek(frames as u64 + 1).is_err());
        assert!(reader.seek(u64::MAX).is_err());
        reader.seek(1_000).unwrap();
        assert_eq!(read_all(&mut *reader, 700), stereo_samples(1_000..frames));
    }
}

#[test]
fn streamed_wav_has_no_length_but_reads_to_the_end() {
    let file = riff(
        &fmt(PCM, 2, RATE, 16),
        &stereo_data(3_000),
        (u32::MAX, u32::MAX),
    );
    let (_dir, mut reader) = open_bytes(&file);
    assert_eq!(reader.info().length, None);
    assert_eq!(read_all(&mut *reader, 700), stereo_samples(0..3_000));

    reader.seek(2_000).unwrap();
    assert_eq!(read_all(&mut *reader, 700), stereo_samples(2_000..3_000));
    for frame in [3_001, 1 << 50, 1 << 62, u64::MAX] {
        assert!(reader.seek(frame).is_err(), "{frame}");
    }
}

#[test]
fn adpcm_seek_starts_at_the_exact_frame() {
    for (tag, channels) in [(IMA_ADPCM, 1), (IMA_ADPCM, 2), (MS_ADPCM, 1), (MS_ADPCM, 2)] {
        let blocks = 40;
        let bytes = wav(
            &adpcm_fmt(tag, channels),
            &adpcm_data(tag, channels, blocks),
        );
        let (_dir, mut reader) = open_bytes(&bytes);
        let block = adpcm_block_frames(tag, channels);
        let packet = 1_152 / block * block;
        let frames = blocks * block;
        assert_eq!(reader.info().length, Some(frames as u64));

        let whole = read_all(&mut *reader, 700);
        let width = usize::from(channels);
        assert_eq!(whole.len(), frames * width);
        for (index, samples) in whole.chunks(block * width).enumerate() {
            let head = f32::from(adpcm_head(index)) / 32_768.0;
            assert_eq!(samples[..width], vec![head; width]);
        }

        for frame in [
            1,
            block,
            packet - 1,
            packet,
            packet + 1,
            5_000,
            frames - 1,
            700,
            frames,
            0,
        ] {
            reader.seek(frame as u64).unwrap();
            assert!(
                read_all(&mut *reader, 700) == whole[frame * width..],
                "tag {tag}, {channels} channels, frame {frame}"
            );
        }
        assert!(reader.seek(frames as u64 + 1).is_err());
    }
}

#[test]
fn streamed_adpcm_reads_every_whole_block() {
    for tag in [IMA_ADPCM, MS_ADPCM] {
        let fmt = adpcm_fmt(tag, 1);
        let mut data = adpcm_data(tag, 1, 5);
        let (_dir, mut reader) = open_bytes(&wav(&fmt, &data));
        let whole = read_all(&mut *reader, 700);

        for extra_bytes in [0, 100] {
            data.resize(data.len() + extra_bytes, 0);
            let (_dir, mut reader) = open_bytes(&riff(&fmt, &data, (u32::MAX, u32::MAX)));
            assert_eq!(reader.info().length, None);
            assert!(read_all(&mut *reader, 700) == whole, "tag {tag}");
            for frame in [whole.len() - 1, 300] {
                reader.seek(frame as u64).unwrap();
                assert!(read_all(&mut *reader, 700) == whole[frame..], "{frame}");
            }
            assert!(reader.seek(whole.len() as u64 + 1).is_err());
        }
    }
}

#[test]
fn unchecked_frame_count_of_a_streamed_wav_is_not_its_length() {
    let streamed = riff(
        &fmt(PCM, 2, RATE, 16),
        &stereo_data(3_000),
        (u32::MAX, u32::MAX),
    );
    for frames in [0u32, 500, 3_000, 9_000] {
        let mut file = streamed.clone();
        let mut fact = b"fact\x04\0\0\0".to_vec();
        fact.extend(frames.to_le_bytes());
        file.splice(36..36, fact);
        let (_dir, mut reader) = open_bytes(&file);
        assert_eq!(reader.info().length, None);
        assert_eq!(read_all(&mut *reader, 700), stereo_samples(0..3_000));
        for frame in [2_000, 100] {
            reader.seek(frame as u64).unwrap();
            assert_eq!(read_all(&mut *reader, 700), stereo_samples(frame..3_000));
        }
        assert!(reader.seek(3_001).is_err());
    }
}

#[test]
fn cut_off_adpcm_fails_instead_of_ending() {
    let mut file = wav(&adpcm_fmt(IMA_ADPCM, 1), &adpcm_data(IMA_ADPCM, 1, 4));
    file.truncate(file.len() - usize::from(ADPCM_BLOCK));
    let (_dir, mut reader) = open_bytes(&file);
    let mut out = Vec::new();
    assert!(reader.read(&mut out, 5_000).is_err());
}

#[test]
fn cut_off_file_fails_instead_of_ending() {
    let mut file = wav(&fmt(PCM, 2, RATE, 16), &stereo_data(3_000));
    file.truncate(file.len() - 4_000);
    let (_dir, mut reader) = open_bytes(&file);
    let mut out = Vec::new();
    assert_eq!(reader.read(&mut out, 2_000).unwrap(), 2_000);
    assert!(reader.read(&mut out, 1_000).is_err());
}

#[test]
fn channel_positions_come_only_from_the_file() {
    let data = [0u8; 16];
    let (_dir, reader) = open_bytes(&wav(&fmt(PCM, 4, RATE, 16), &data));
    assert_eq!(
        reader.info().channels,
        ChannelLayout {
            count: 4,
            mask: None
        }
    );

    let quad = 0x33u32;
    let mut extensible = fmt(EXTENSIBLE, 4, RATE, 16);
    extensible.extend(22u16.to_le_bytes());
    extensible.extend(16u16.to_le_bytes());
    extensible.extend(quad.to_le_bytes());
    extensible.extend(b"\x01\0\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71");
    let (_dir, reader) = open_bytes(&wav(&extensible, &data));
    assert_eq!(
        reader.info().channels,
        ChannelLayout {
            count: 4,
            mask: Some(quad)
        }
    );
}

#[test]
fn channel_count_and_rate_limits() {
    let data = [0u8; 36];
    for (channels, rate) in [(8, RATE), (1, 1_000), (1, 200_000)] {
        let (_dir, reader) = open_bytes(&wav(&fmt(PCM, channels, rate, 16), &data));
        assert_eq!(reader.info().channels.count, channels);
        assert_eq!(reader.info().sample_rate, rate);
    }
    for (channels, rate, word) in [
        (9, RATE, "channels"),
        (1, 999, "Hz"),
        (1, 200_001, "Hz"),
        (1, 0, "Hz"),
    ] {
        let error = open_err(&wav(&fmt(PCM, channels, rate, 16), &data));
        assert_eq!(error.kind, FailureKind::Unsupported);
        assert!(error.message.contains(word), "{}", error.message);
    }
}

#[test]
fn broken_header_and_unknown_codec_are_unsupported() {
    let whole = wav(&fmt(PCM, 2, RATE, 16), &stereo_data(10));
    for bytes in [
        &whole[..16],
        &whole[..30],
        &wav(&fmt(PCM, 0, RATE, 16), &[0; 8]),
        &wav(&fmt(PCM, 1, RATE, 12), &[0; 8]),
        &wav(&fmt(0x55, 2, RATE, 16), &[0; 8]),
    ] {
        assert_eq!(open_err(bytes).kind, FailureKind::Unsupported);
    }
}

#[test]
fn open_file_can_be_read_and_replaced_by_others() {
    let bytes = wav(&fmt(PCM, 2, RATE, 16), &stereo_data(30_000));
    let (dir, path) = write(&bytes);
    let mut reader = open(&path).unwrap_or_else(|error| panic!("{error}"));

    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let other = dir.child("other.wav");
    std::fs::write(&other, b"other").unwrap();
    std::fs::rename(&other, &path).unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), b"other");
    assert_eq!(read_all(&mut *reader, 2_205), stereo_samples(0..30_000));
}
