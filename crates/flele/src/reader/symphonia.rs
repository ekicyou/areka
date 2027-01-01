//! symphonia で wav・Ogg Vorbis・FLAC・MP3・AAC・ALAC・AIFF を読む読み手。

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};

use ::symphonia::core::audio::Channels;
use ::symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_ALAC};
use ::symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use ::symphonia::core::errors::Error;
use ::symphonia::core::formats::probe::Hint;
use ::symphonia::core::formats::well_known::{
    FORMAT_ID_ADTS, FORMAT_ID_FLAC, FORMAT_ID_ISOMP4, FORMAT_ID_MP3, FORMAT_ID_OGG, FORMAT_ID_WAVE,
};
use ::symphonia::core::formats::{
    FormatId, FormatOptions, FormatReader, SeekMode, SeekTo, Track, TrackType,
};
use ::symphonia::core::io::{MediaSource, MediaSourceStream};
use ::symphonia::core::meta::MetadataOptions;
use ::symphonia::core::units::{Duration, TimeBase, Timestamp};
use ::symphonia::default::{get_codecs, get_probe};

use super::tags::collect;
use super::{ChannelLayout, LoopTags, OpenError, ReadError, Reader, SourceInfo, check_format};
use crate::types::Tags;

/// 長さの分からない wav では、symphonia がシークの先のバイトの位置を検査せずに掛け算する。
const MAX_SEEK_FRAME: u64 = 1 << 40;
/// MP3 の枠は、前の枠の重なりと、前の枠に置いたビットを使う。
/// 24,000 Hz・2 チャンネル・8 kbps・CRC つきでは、1 枠（576 フレーム）に 1 バイトしか置けず、上限の 255 バイト前は 255 個前の枠になる。
/// 重なりと合成フィルターのために、さらに 2 枠要る。
const MP3_WARM_UP: i64 = 130 * 1_152;
/// Vorbis の最大のブロック。
const OGG_WARM_UP: i64 = 8_192;
/// Ogg の 1 ページの最大の長さ（255 パケット × 4,096 フレーム）より長い。
/// symphonia は、シークした先の最後のページに誤った時刻を付け、前のページから続くパケットを捨て、
/// 末尾の近くのシークを断るので、いつも 1 ページより手前へ移ってから進む。
const OGG_LEAD: i64 = 1 << 20;
/// AAC は、前の枠と重ねて音を作る。
const AAC_WARM_UP: i64 = 1_024;

/// シークの先のどれだけ手前から読むか。
struct SeekRule {
    /// 最初のパケットの時刻。
    first: i64,
    /// symphonia に移らせる位置の、シークの先からの手前の分。
    lead: i64,
    /// デコードだけして捨てる分。
    warm_up: i64,
    /// シークの前に開き直す。
    reopen: bool,
}

struct SymphoniaReader {
    file: File,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    info: SourceInfo,
    seek_rule: SeekRule,
    /// 番号 0 のフレームの時刻。
    origin: i64,
    /// 読み終えたパケットの終わりのフレームの番号。
    position: i64,
    /// 長さが見積もりなので、symphonia がそこで末尾を切るのをやめさせる。
    keep_tail: bool,
    /// 長さまで読んだら、続きを読まずに終わる。MP3 の後ろのタグの中の絵には、枠の頭に見える並びが在る。
    /// つなげた Ogg では後の音が黙って消えるので、MP3 だけにする。
    stop_at_length: bool,
    /// デコードした塊（チャンネルを交互に並べたサンプル）。`used` より前は渡し終えた。
    chunk: Vec<f32>,
    used: usize,
    ended: bool,
}

pub(super) fn open(mut file: File) -> Result<Box<dyn Reader>, OpenError> {
    let seekable = file.is_seekable();
    let fact_frames = read_fact(&mut file);
    let mut format = probe(&file)?;
    let loop_tags = read_loop_tags(&mut *format);
    let itunes_gap_tag = raw_tag(&mut *format, "com.apple.iTunes:iTunSMPB");

    let (track, params) = audio_track(&*format)?;
    let format_id = format.format_info().format;
    let is_mp4 = format_id == FORMAT_ID_ISOMP4;
    let sample_rate = if is_mp4 && params.codec == CODEC_ID_AAC {
        mp4_aac_rate(params)?
    } else {
        params.sample_rate.unwrap_or(0)
    };
    let channels = params.channels.as_ref().unwrap_or(&Channels::None);
    let count = channels.count();
    check_format(sample_rate, count)?;

    let is_wav = format_id == FORMAT_ID_WAVE;
    let is_mp3 = format_id == FORMAT_ID_MP3;
    let block_frames = params.frames_per_block.unwrap_or(1);
    let delay = i64::from(track.delay.unwrap_or(0));

    let mut origin = 0;
    let mut length = track.num_frames;
    if is_wav {
        // data の長さが分からない wav では、symphonia は `fact` の値を確かめずに長さにする。
        length = length
            .filter(|_| track.duration.is_some())
            .map(|frames| without_block_padding(frames, block_frames, fact_frames));
    } else if is_mp3 {
        // 余分の長さを書くエンコーダーの印が無ければ、長さは見積もりか、枠の数の自己申告である。
        length = length.filter(|_| delay > 0);
    } else if format_id == FORMAT_ID_OGG {
        origin = track.start_ts.get().saturating_add(delay).max(0);
        length = length
            .and_then(|end| i64::try_from(end).ok()?.checked_sub(origin))
            .and_then(|frames| u64::try_from(frames).ok());
    } else if format_id == FORMAT_ID_ADTS {
        // 平均の枠の大きさから出した見積もりである。
        length = None;
    } else if is_mp4 {
        if track.time_base != TimeBase::try_from_recip(sample_rate) {
            return Err(OpenError::unsupported(
                "the time scale is not the sample rate",
            ));
        }
        // 断片に分けた MP4 は、ファイルかトラックのヘッダーの長さが 0 である。
        let is_fragmented = format.media_info().duration == Some(Duration::ZERO);
        length = track
            .duration
            .map(Duration::get)
            .filter(|&frames| frames > 0 && !is_fragmented);
        if let Some((before, frames)) = itunes_gap_tag
            .zip(length)
            .and_then(|(value, end)| itunes_gap(&value, end))
        {
            origin = before;
            length = Some(frames);
        }
    }
    let seek_rule = seek_rule(
        track,
        format_id,
        format.tracks().len(),
        block_frames,
        length,
    );

    let info = SourceInfo {
        sample_rate,
        channels: ChannelLayout {
            count: count as u16,
            mask: wave_mask(channels, is_wav),
        },
        length,
        seekable,
        loop_tags,
    };
    let decoder = make_decoder(params)?;
    let track_id = track.id;
    Ok(Box::new(SymphoniaReader {
        file,
        format,
        decoder,
        track_id,
        keep_tail: is_mp3 && info.length.is_none(),
        stop_at_length: is_mp3 && info.length.is_some(),
        info,
        seek_rule,
        origin,
        position: 0,
        chunk: Vec::new(),
        used: 0,
        ended: false,
    }))
}

/// 曲のタグ。鳴らせない形式は断る。
pub(super) fn read_tags(file: File) -> Result<Tags, OpenError> {
    open(file.try_clone().map_err(OpenError::io)?)?;
    let mut format = probe(&file)?;
    // wav では、末尾に ID3v1 が在るときだけタグが渡る。wav のタグは、いつも無いことにする。
    if format.format_info().format == FORMAT_ID_WAVE {
        return Ok(Tags::default());
    }
    Ok(collect(format.metadata()))
}

/// 鳴らす音声のトラック。
fn audio_track(format: &dyn FormatReader) -> Result<(&Track, &AudioCodecParameters), OpenError> {
    let is_mp4 = format.format_info().format == FORMAT_ID_ISOMP4;
    let track = if is_mp4 {
        if format.first_track(TrackType::Video).is_some() {
            return Err(OpenError::unsupported("the file has a video track"));
        }
        let mut tracks = format
            .tracks()
            .iter()
            .filter(|track| track.track_type() == Some(TrackType::Audio));
        let track = tracks.next();
        if tracks.next().is_some() {
            return Err(OpenError::unsupported("more than one audio track"));
        }
        // DRM つきの音声は、symphonia では種類の無いトラックになる。
        track.ok_or_else(|| {
            OpenError::unsupported("no readable audio track (the file may be protected by DRM)")
        })?
    } else {
        // 2 本目のパケットに当たると、symphonia の Ogg のシークが終わらなくなる。
        let streams = format.tracks().len();
        if streams > 1 {
            return Err(OpenError::unsupported(format_args!("{streams} streams")));
        }
        format
            .default_track(TrackType::Audio)
            .ok_or_else(|| OpenError::unsupported("no readable audio track"))?
    };
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| OpenError::unsupported("no audio parameters"))?;

    let (feature, enabled, max_channels) = match params.codec {
        CODEC_ID_AAC => ("aac", cfg!(feature = "aac"), 2),
        // 7 と 8 チャンネルでは、symphonia の並びとマスクが合わない。
        CODEC_ID_ALAC => ("alac", cfg!(feature = "alac"), 6),
        _ if is_mp4 => {
            return Err(OpenError::unsupported(
                "the audio in the MP4 file is neither AAC nor ALAC",
            ));
        }
        _ => return Ok((track, params)),
    };
    if !enabled {
        return Err(OpenError::unsupported(format_args!(
            "the feature `{feature}` is disabled"
        )));
    }
    let channels = params.channels.as_ref().map_or(0, Channels::count);
    if channels > max_channels {
        return Err(OpenError::unsupported(format_args!(
            "{channels} channels of {}",
            feature.to_uppercase()
        )));
    }
    Ok((track, params))
}

fn make_decoder(params: &AudioCodecParameters) -> Result<Box<dyn AudioDecoder>, OpenError> {
    get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|error| match params.codec {
            CODEC_ID_AAC => {
                OpenError::unsupported(format_args!("HE-AAC or another non-LC AAC ({error})"))
            }
            _ => open_error(error),
        })
}

/// M4A の AAC の周波数。トラックの欄は 16 ビットなので、入らない周波数はデコーダーの値を使う。
fn mp4_aac_rate(params: &AudioCodecParameters) -> Result<u32, OpenError> {
    let track = params.sample_rate.unwrap_or(0);
    let decoded = make_decoder(params)?
        .codec_params()
        .sample_rate
        .unwrap_or(0);
    if decoded == track || decoded > u32::from(u16::MAX) {
        Ok(decoded)
    } else if decoded < track {
        // AAC-LC の後ろに SBR を書き足した HE-AAC では、symphonia は SBR を見落とし、半分の周波数の音を返す。
        Err(OpenError::unsupported(format_args!(
            "HE-AAC (the track is {track} Hz but its AAC-LC part is {decoded} Hz)"
        )))
    } else {
        Err(OpenError::unsupported(format_args!(
            "the track is {track} Hz but its AAC is {decoded} Hz"
        )))
    }
}

fn probe(file: &File) -> Result<Box<dyn FormatReader>, OpenError> {
    let mut file = file.try_clone().map_err(OpenError::io)?;
    file.rewind().map_err(OpenError::io)?;
    get_probe()
        .probe(
            &Hint::new(),
            MediaSourceStream::new(Box::new(file), Default::default()),
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(open_error)
}

/// wav の `fact` のフレームの数。symphonia は、data の長さが分かる wav ではこの値を渡さない。
fn read_fact(file: &mut File) -> Option<u64> {
    let mut head = [0; 12];
    file.read_exact(&mut head).ok()?;
    if !head.starts_with(b"RIFF") {
        return None;
    }
    loop {
        let mut chunk = [0; 8];
        file.read_exact(&mut chunk).ok()?;
        let [a, b, c, d, size @ ..] = chunk;
        let size = u32::from_le_bytes(size);
        match &[a, b, c, d] {
            b"fact" => {
                let mut frames = [0; 4];
                file.read_exact(&mut frames).ok()?;
                return Some(u32::from_le_bytes(frames).into());
            }
            b"data" => return None,
            _ => file
                .seek(SeekFrom::Current(i64::from(size) + i64::from(size % 2)))
                .ok()?,
        };
    }
}

/// `fact` が最後のブロックの途中を指すときだけ、その後ろを詰め物とみなして長さから除く。
fn without_block_padding(frames: u64, block_frames: u64, fact: Option<u64>) -> u64 {
    fact.filter(|&fact| fact > 0 && fact < frames && frames - fact < block_frames)
        .unwrap_or(frames)
}

fn raw_tag(format: &mut dyn FormatReader, name: &str) -> Option<String> {
    let mut metadata = format.metadata();
    let tags = &metadata.skip_to_latest()?.media.tags;
    let tag = tags
        .iter()
        .find(|tag| tag.raw.key.eq_ignore_ascii_case(name))?;
    Some(tag.raw.value.to_string())
}

fn read_loop_tags(format: &mut dyn FormatReader) -> Option<LoopTags> {
    let mut value = |name| raw_tag(format, name)?.trim().parse().ok();
    let tags = LoopTags {
        start: value("LOOPSTART"),
        length: value("LOOPLENGTH"),
        end: value("LOOPEND"),
    };
    tags.start.or(tags.length).or(tags.end).map(|_| tags)
}

/// `iTunSMPB` の、前の余分と、余分を除いた長さ。ファイルの長さと合うときだけ返す。
fn itunes_gap(value: &str, end: u64) -> Option<(i64, u64)> {
    let mut fields = value
        .split_whitespace()
        .skip(1)
        .map(|field| u64::from_str_radix(field, 16).ok());
    let mut next = || fields.next().flatten();
    let (before, after, frames) = (next()?, next()?, next()?);
    let rest = end.checked_sub(before.checked_add(frames)?)?;
    // 最後の枠の長さを縮めて書くエンコーダーでは、後ろの余分の一部しかファイルに残らない。
    let fits = frames > 0 && rest <= after;
    fits.then_some((i64::try_from(before).ok()?, frames))
}

fn seek_rule(
    track: &Track,
    format_id: FormatId,
    tracks: usize,
    block_frames: u64,
    length: Option<u64>,
) -> SeekRule {
    let mut rule = SeekRule {
        first: 0,
        lead: 0,
        warm_up: 0,
        reopen: false,
    };
    // symphonia は、確かめていない長さの外へのシークを断る。
    let unsure_length = track.num_frames.is_some() && length.is_none();
    match format_id {
        // symphonia は wav のシークの先を「フレームの番号 × ブロックのバイト数」で出す。
        FORMAT_ID_WAVE if block_frames > 1 || unsure_length => rule.lead = i64::MAX,
        FORMAT_ID_MP3 => {
            rule.first = -i64::from(track.delay.unwrap_or(0));
            rule.warm_up = MP3_WARM_UP;
            rule.lead = if unsure_length { i64::MAX } else { MP3_WARM_UP };
        }
        FORMAT_ID_OGG => {
            rule.first = track.start_ts.get();
            rule.warm_up = OGG_WARM_UP;
            rule.lead = OGG_LEAD;
        }
        // 後ろへ戻ると、symphonia は前に読んだ枠の番号と比べて、続く枠を捨てる。
        FORMAT_ID_FLAC => rule.reopen = true,
        FORMAT_ID_ADTS => {
            rule.warm_up = AAC_WARM_UP;
            rule.lead = AAC_WARM_UP;
        }
        FORMAT_ID_ISOMP4 => {
            rule.warm_up = AAC_WARM_UP;
            // 章のトラックが音声より短いと、symphonia はその終わりより後ろへのシークを断るので、先頭から読む。
            rule.lead = if tracks > 1 { i64::MAX } else { AAC_WARM_UP };
            // 終わりまで読んだ後のシークでは、開き直さないと次の読み取りが誤りになる。
            rule.reopen = true;
        }
        _ => {}
    }
    rule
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

    fn frame_at(&self, ts: Timestamp) -> i64 {
        ts.get().saturating_sub(self.origin)
    }

    fn is_cut_off(&self) -> bool {
        self.info
            .length
            .is_some_and(|length| self.position < length as i64)
    }

    /// 次のパケットを `chunk` にデコードし、その先頭のフレームの番号を返す。`None` は終わり。
    /// 番号が `skip_to` 以前で終わるパケットは、デコードせずに飛ばす。
    fn next_chunk(&mut self, skip_to: i64) -> Result<Option<i64>, ReadError> {
        self.chunk.clear();
        self.used = 0;
        let block_frames = self.decoder.codec_params().frames_per_block.unwrap_or(1);
        while !self.ended && (self.is_cut_off() || !self.stop_at_length) {
            let mut packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) if self.is_cut_off() => {
                    return Err(ReadError("the file ended before its length".into()));
                }
                Ok(None) => break,
                // 長さの分からない wav は、ファイルの終わりをこの誤りで知らせる。
                // ADTS では、枠の途中で切れた印である。
                Err(error)
                    if is_end_of_data(&error)
                        && self.info.length.is_none()
                        && self.format.format_info().format != FORMAT_ID_ADTS =>
                {
                    break;
                }
                Err(error) => return Err(read_error(error)),
            };
            if packet.track_id != self.track_id
                || self.frame_at(packet.pts.saturating_add(packet.dur)) <= skip_to
            {
                continue;
            }
            if self.keep_tail {
                packet.trim_end = Duration::ZERO;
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

            let channels = self.channels();
            let frames = self.chunk.len() / channels;
            let start = self.frame_at(packet.pts.saturating_add(packet.trim_start));
            self.position = start.saturating_add(frames as i64);
            let clip = |frame: i64| usize::try_from(frame).unwrap_or(0).min(frames);
            let end = self
                .info
                .length
                .map_or(frames, |length| clip((length as i64).saturating_sub(start)));
            self.used = clip(0i64.saturating_sub(start)) * channels;
            self.chunk.truncate(end * channels);
            if self.used >= self.chunk.len() {
                self.used = self.chunk.len();
                continue;
            }
            return Ok(Some(start));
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
        self.position = 0;
        self.ended = self.info.length == Some(frame);
        if self.ended {
            return Ok(());
        }
        let past_end = || ReadError(format!("frame {frame} is past the end"));
        if frame > self.info.length.unwrap_or(MAX_SEEK_FRAME) {
            return Err(past_end());
        }

        if self.seek_rule.reopen {
            self.format = probe(&self.file).map_err(|error| ReadError(error.to_string()))?;
        }
        let target = i64::try_from(frame).map_err(|_| past_end())?;
        let rule = &self.seek_rule;
        let ts = target.saturating_add(self.origin);
        let skip_to = target.saturating_sub(rule.warm_up);
        // 開き直すと先頭に居る。中身の無いトラックが在ると、symphonia は先頭へのシークも断る。
        if !(rule.reopen && rule.lead == i64::MAX) {
            self.format
                .seek(
                    SeekMode::Accurate,
                    SeekTo::Timestamp {
                        ts: Timestamp::new(ts.saturating_sub(rule.lead).max(rule.first)),
                        track_id: self.track_id,
                    },
                )
                .map_err(read_error)?;
        }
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

#[cfg(test)]
#[path = "symphonia_music_tests.rs"]
pub(super) mod music_tests;
#[cfg(test)]
#[path = "symphonia_specimen_tests.rs"]
mod specimen_tests;
#[cfg(all(test, feature = "wav"))]
#[path = "symphonia_tests.rs"]
mod tests;
