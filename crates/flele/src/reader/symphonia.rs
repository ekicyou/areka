//! symphonia で wav・Ogg Vorbis・FLAC・MP3 を読む読み手。

use std::fs::File;
use std::io::ErrorKind;
use std::ops::RangeInclusive;

use ::symphonia::core::audio::Channels;
use ::symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use ::symphonia::core::errors::Error;
use ::symphonia::core::formats::probe::Hint;
use ::symphonia::core::formats::well_known::FORMAT_ID_WAVE;
use ::symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use ::symphonia::core::io::{MediaSource, MediaSourceStream};
use ::symphonia::core::meta::MetadataOptions;
use ::symphonia::core::units::{Duration, Timestamp};
use ::symphonia::default::{get_codecs, get_probe};

use super::{ChannelLayout, OpenError, ReadError, Reader, SourceInfo};

const MAX_CHANNELS: usize = 8;
/// `xaudio2_9.dll` が受ける周波数。SDK 28000 のヘッダーの上限 384,000 は、DLL が断る。
const SAMPLE_RATES: RangeInclusive<u32> = 1_000..=200_000;
/// 長さの分からない wav では、symphonia がシークの先のバイトの位置を検査せずに掛け算する。
const MAX_SEEK_FRAME: u64 = 1 << 40;

struct SymphoniaReader {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    info: SourceInfo,
    /// symphonia のシークが先頭のほかでは使えないので、先頭からパケットを飛ばして進む。
    seek_from_start: bool,
    /// デコードした塊（チャンネルを交互に並べたサンプル）。`used` より前は渡し終えた。
    chunk: Vec<f32>,
    used: usize,
    ended: bool,
}

pub(super) fn open(file: File) -> Result<Box<dyn Reader>, OpenError> {
    let seekable = file.is_seekable();
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let format = get_probe()
        .probe(
            &Hint::new(),
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(open_error)?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| OpenError::unsupported("no readable audio track"))?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| OpenError::unsupported("no audio parameters"))?;

    let sample_rate = params.sample_rate.unwrap_or(0);
    if !SAMPLE_RATES.contains(&sample_rate) {
        return Err(OpenError::unsupported(format_args!(
            "sample rate {sample_rate} Hz"
        )));
    }
    let channels = params.channels.as_ref().unwrap_or(&Channels::None);
    let count = channels.count();
    if !(1..=MAX_CHANNELS).contains(&count) {
        return Err(OpenError::unsupported(format_args!("{count} channels")));
    }

    let is_wav = format.format_info().format == FORMAT_ID_WAVE;
    // data の長さが分からない wav では、symphonia は `fact` の値を確かめずに長さにする。
    let length = track
        .num_frames
        .filter(|_| !is_wav || track.duration.is_some());
    // symphonia は wav のシークの先を「フレームの番号 × ブロックのバイト数」で出し、
    // 確かめていない長さの外も断る。
    let seek_from_start =
        params.frames_per_block.is_some_and(|frames| frames > 1) || length != track.num_frames;

    let info = SourceInfo {
        sample_rate,
        channels: ChannelLayout {
            count: count as u16,
            mask: wave_mask(channels, is_wav),
        },
        length,
        seekable,
        loop_tags: None,
    };
    let decoder = get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(open_error)?;
    let track_id = track.id;
    Ok(Box::new(SymphoniaReader {
        format,
        decoder,
        track_id,
        info,
        seek_from_start,
        chunk: Vec::new(),
        used: 0,
        ended: false,
    }))
}

fn open_error(error: Error) -> OpenError {
    match error {
        Error::IoError(error) if error.kind() != ErrorKind::UnexpectedEof => OpenError::io(error),
        error => OpenError::unsupported(error),
    }
}

fn wave_mask(channels: &Channels, is_wav: bool) -> Option<u32> {
    let Channels::Positioned(positions) = channels else {
        return None;
    };
    let mask = u32::try_from(positions.bits()).ok()?;
    // 位置を書かない wav には、symphonia が下のビットから数の分だけ立てた当て推量を入れる
    // （4 チャンネルなら、後ろの左右でなく中央と低音になる）。
    let guessed = is_wav && mask & (mask + 1) == 0;
    let in_wave_range = mask >> 18 == 0;
    (in_wave_range && !guessed).then_some(mask)
}

fn is_end_of_data(error: &Error) -> bool {
    matches!(error, Error::IoError(error) if error.kind() == ErrorKind::UnexpectedEof)
}

fn read_error(error: Error) -> ReadError {
    ReadError(error.to_string())
}

impl SymphoniaReader {
    fn channels(&self) -> usize {
        usize::from(self.info.channels.count)
    }

    /// 次のパケットを `chunk` にデコードし、その先頭のフレームの番号を返す。`None` は終わり。
    /// `skip_to` 以前に終わるパケットは、デコードせずに飛ばす。
    fn next_chunk(&mut self, skip_to: i64) -> Result<Option<i64>, ReadError> {
        self.chunk.clear();
        self.used = 0;
        let block_frames = self.decoder.codec_params().frames_per_block.unwrap_or(1);
        while !self.ended {
            let mut packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => break,
                // 長さの分からない wav は、ファイルの終わりをこの誤りで知らせる。
                Err(error) if is_end_of_data(&error) && self.info.length.is_none() => break,
                Err(error) => return Err(read_error(error)),
            };
            if packet.track_id != self.track_id
                || packet.pts.saturating_add(packet.dur).get() <= skip_to
            {
                continue;
            }
            let audio = loop {
                match self.decoder.decode(&packet) {
                    // 長さの分からない ADPCM では、最後のパケットのブロックが `dur` より少ないことがある。
                    Err(error)
                        if is_end_of_data(&error)
                            && self.info.length.is_none()
                            && block_frames > 1
                            && packet.dur.get() >= block_frames =>
                    {
                        packet.dur = Duration::new(packet.dur.get() - block_frames);
                    }
                    result => break result.map_err(read_error)?,
                }
            };
            if audio.is_empty() {
                continue;
            }
            let spec = audio.spec();
            if spec.rate() != self.info.sample_rate
                || spec.channels().count() != usize::from(self.info.channels.count)
            {
                return Err(ReadError("the audio format changed midway".into()));
            }
            audio.copy_to_vec_interleaved(&mut self.chunk);
            return Ok(Some(packet.pts.saturating_add(packet.trim_start).get()));
        }
        self.ended = true;
        Ok(None)
    }
}

impl Reader for SymphoniaReader {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>, max_frames: usize) -> Result<usize, ReadError> {
        let channels = self.channels();
        let mut added = 0;
        while added < max_frames {
            if self.used == self.chunk.len() && self.next_chunk(i64::MIN)?.is_none() {
                break;
            }
            let rest = &self.chunk[self.used..];
            let frames = (rest.len() / channels).min(max_frames - added);
            out.extend_from_slice(&rest[..frames * channels]);
            self.used += frames * channels;
            added += frames;
        }
        Ok(added)
    }

    fn seek(&mut self, frame: u64) -> Result<(), ReadError> {
        self.chunk.clear();
        self.used = 0;
        self.ended = self.info.length == Some(frame);
        if self.ended {
            return Ok(());
        }
        let past_end = || ReadError(format!("frame {frame} is past the end"));
        if frame > self.info.length.unwrap_or(MAX_SEEK_FRAME) {
            return Err(past_end());
        }

        let target = i64::try_from(frame).map_err(|_| past_end())?;
        let (seek_to, skip_to) = if self.seek_from_start {
            (0, target)
        } else {
            (target, i64::MIN)
        };
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Timestamp {
                    ts: Timestamp::new(seek_to),
                    track_id: self.track_id,
                },
            )
            .map_err(read_error)?;
        self.decoder.reset();

        let channels = self.channels();
        while let Some(start) = self.next_chunk(skip_to)? {
            let skip = target
                .checked_sub(start)
                .and_then(|skip| usize::try_from(skip).ok())
                .ok_or_else(|| ReadError(format!("could not seek to frame {frame}")))?;
            if skip < self.chunk.len() / channels {
                self.used = skip * channels;
                return Ok(());
            }
        }
        Err(past_end())
    }
}

#[cfg(all(test, feature = "wav"))]
#[path = "symphonia_tests.rs"]
mod tests;
