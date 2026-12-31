//! 読み手の口と音声の情報（形式の見分け）。

#[cfg(feature = "symphonia")]
mod symphonia;
#[cfg(feature = "symphonia")]
mod tags;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
#[cfg(feature = "wma")]
mod wma;

use std::any::Any;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
#[cfg(any(feature = "symphonia", feature = "wma"))]
use std::ops::RangeInclusive;
use std::path::Path;

use crate::types::{FailureKind, Tags};

/// 形式ごとの入り口。どちらも、頭まで戻したファイルを受け取る。
#[derive(Clone, Copy)]
struct Format {
    open: fn(File) -> Result<Box<dyn Reader>, OpenError>,
    read_tags: fn(File) -> Result<Tags, OpenError>,
}

#[cfg(feature = "symphonia")]
const SYMPHONIA: Option<Format> = Some(Format {
    open: symphonia::open,
    read_tags: symphonia::read_tags,
});
#[cfg(not(feature = "symphonia"))]
const SYMPHONIA: Option<Format> = None;

#[cfg(feature = "wma")]
const WMA: Option<Format> = Some(Format {
    open: wma::open,
    read_tags: |_| Ok(Tags::default()),
});
#[cfg(not(feature = "wma"))]
const WMA: Option<Format> = None;

#[cfg(any(feature = "symphonia", feature = "wma"))]
const MAX_CHANNELS: usize = 8;
/// `xaudio2_9.dll` が受ける周波数。SDK 28000 のヘッダーの上限 384,000 は、DLL が断る。
#[cfg(any(feature = "symphonia", feature = "wma"))]
const SAMPLE_RATES: RangeInclusive<u32> = 1_000..=200_000;

/// ASF（WMA の入れ物）のファイルの頭の GUID。
const ASF_HEADER: &[u8] = b"\x30\x26\xb2\x75\x8e\x66\xcf\x11\xa6\xd9\0\xaa\0\x62\xce\x6c";

/// 形式ごとの読み手の口。
pub(crate) trait Reader {
    fn info(&self) -> &SourceInfo;
    /// out に最大 max_frames フレームを足し、足したフレームの数を返す。0 はファイルの終わり。
    fn read(&mut self, out: &mut Vec<f32>, max_frames: usize) -> Result<usize, ReadError>;
    /// 次の read が frame ちょうどから始まるようにする。
    fn seek(&mut self, frame: u64) -> Result<(), ReadError>;
}

/// 開いた音声の情報。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceInfo {
    pub sample_rate: u32,
    pub channels: ChannelLayout,
    /// 正しく分かるときだけ。
    pub length: Option<u64>,
    pub seekable: bool,
    pub loop_tags: Option<LoopTags>,
}

/// チャンネルの数と並び。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChannelLayout {
    pub count: u16,
    /// WAV の `dwChannelMask` と同じビット。位置が分からなければ `None`。
    pub mask: Option<u32>,
}

/// コメントのタグ `LOOPSTART`・`LOOPLENGTH`・`LOOPEND`（在った物だけ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LoopTags {
    pub start: Option<u64>,
    pub length: Option<u64>,
    pub end: Option<u64>,
}

/// 読み取りの途中の失敗。
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub(crate) struct ReadError(pub String);

/// 開くときの失敗。
#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct OpenError {
    /// 失敗の種類。
    pub kind: FailureKind,
    /// 説明の文。
    pub message: String,
}

impl OpenError {
    fn io(error: io::Error) -> Self {
        Self {
            kind: FailureKind::Open,
            message: format!("could not open the file: {error}"),
        }
    }

    fn unsupported(reason: impl std::fmt::Display) -> Self {
        Self {
            kind: FailureKind::Unsupported,
            message: format!("unsupported audio format: {reason}"),
        }
    }
}

/// ファイルを開き、頭の並びで形式を見分けて、その形式の読み手を返す。
pub(crate) fn open(path: &Path) -> Result<Box<dyn Reader>, OpenError> {
    let (file, format) = find_format(path)?;
    (format.open)(file)
}

/// ファイルを開き、頭の並びで形式を見分けて、曲のタグを読む。鳴らせないファイルは断る。
pub(crate) fn read_tags(path: &Path) -> Result<Tags, OpenError> {
    let (file, format) = find_format(path)?;
    (format.read_tags)(file)
}

/// `catch_unwind` が受け止めた panic の理由。
pub(crate) fn panic_reason(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("unknown panic")
}

/// ファイルを開いて形式を見分け、頭まで戻したファイルと、その形式の入り口を返す。
fn find_format(path: &Path) -> Result<(File, Format), OpenError> {
    let mut file = File::open(path).map_err(OpenError::io)?;
    let head = format_head(&mut file).map_err(OpenError::io)?;
    file.rewind().map_err(OpenError::io)?;

    let (feature, format) =
        detect(&head).ok_or_else(|| OpenError::unsupported("unknown file header"))?;
    let format = format.ok_or_else(|| {
        OpenError::unsupported(format_args!("the feature `{feature}` is disabled"))
    })?;
    Ok((file, format))
}

/// 形式を見分ける並び。ID3v2 のタグの後ろが ADTS のときだけ、タグを飛ばした先を返す。
fn format_head(file: &mut (impl Read + Seek)) -> io::Result<Vec<u8>> {
    let head = read_head(file, 0)?;
    if let Some(end) = id3v2_end(&head) {
        let after_tag = read_head(file, end)?;
        if is_adts_frame(&after_tag) {
            return Ok(after_tag);
        }
    }
    Ok(head)
}

fn read_head(file: &mut (impl Read + Seek), start: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(start))?;
    let mut head = Vec::new();
    file.take(16).read_to_end(&mut head)?;
    Ok(head)
}

/// 先頭の ID3v2 のタグが終わる位置。
fn id3v2_end(head: &[u8]) -> Option<u64> {
    let &[b'I', b'D', b'3', version, _, flags, a, b, c, d, ..] = head else {
        return None;
    };
    let size = [a, b, c, d]
        .iter()
        .fold(0, |size, byte| size << 7 | u64::from(byte & 0x7f));
    let has_footer = version >= 4 && flags & 0x10 != 0;
    Some(10 + size + if has_footer { 10 } else { 0 })
}

/// 読める周波数とチャンネルの数でなければ、知らない形式にする。
#[cfg(any(feature = "symphonia", feature = "wma"))]
fn check_format(sample_rate: u32, channels: usize) -> Result<(), OpenError> {
    if !SAMPLE_RATES.contains(&sample_rate) {
        return Err(OpenError::unsupported(format_args!(
            "sample rate {sample_rate} Hz"
        )));
    }
    if !(1..=MAX_CHANNELS).contains(&channels) {
        return Err(OpenError::unsupported(format_args!("{channels} channels")));
    }
    Ok(())
}

/// 頭の並びから、読む機能の名前と、それが入っていれば入り口を返す。
fn detect(head: &[u8]) -> Option<(&'static str, Option<Format>)> {
    let symphonia = |feature, enabled: bool| Some((feature, SYMPHONIA.filter(|_| enabled)));
    if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WAVE") {
        symphonia("wav", cfg!(feature = "wav"))
    } else if head.starts_with(b"OggS") {
        symphonia("vorbis", cfg!(feature = "vorbis"))
    } else if head.starts_with(b"fLaC") {
        symphonia("flac", cfg!(feature = "flac"))
    } else if head.starts_with(b"ID3") || is_mp3_frame(head) {
        symphonia("mp3", cfg!(feature = "mp3"))
    } else if head.starts_with(ASF_HEADER) {
        Some(("wma", WMA))
    } else if head.get(4..8) == Some(b"ftyp") {
        symphonia("aac, alac", cfg!(any(feature = "aac", feature = "alac")))
    } else if is_adts_frame(head) {
        symphonia("aac", cfg!(feature = "aac"))
    } else if head.starts_with(b"FORM") && matches!(head.get(8..12), Some(b"AIFF" | b"AIFC")) {
        symphonia("aiff", cfg!(feature = "aiff"))
    } else {
        None
    }
}

/// AAC（ADTS）の枠の頭か。
fn is_adts_frame(head: &[u8]) -> bool {
    matches!(head, [0xff, b1, ..] if b1 & 0xf6 == 0xf0)
}

/// MPEG の Layer III の枠の頭か。同じ同期の並びで始まる AAC（ADTS）と Layer I・II を除く。
fn is_mp3_frame(head: &[u8]) -> bool {
    let &[0xff, b1, b2, ..] = head else {
        return false;
    };
    let version = (b1 >> 3) & 0b11;
    let layer = (b1 >> 1) & 0b11;
    let bitrate = b2 >> 4;
    let sample_rate = (b2 >> 2) & 0b11;
    b1 >= 0xe0 && version != 0b01 && layer == 0b01 && bitrate != 0b1111 && sample_rate != 0b11
}
