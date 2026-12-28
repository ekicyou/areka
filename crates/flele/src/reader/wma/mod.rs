//! WMA の読み手（Media Foundation）。

mod file_stream;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

use std::ffi::c_void;
use std::fs::File;
use std::ptr::null_mut;
use std::sync::Arc;

use windows_core::{GUID, HRESULT, IUnknown, Interface};

use super::{ChannelLayout, OpenError, ReadError, Reader, SourceInfo, check_format};
use crate::bindings::E_POINTER;
use crate::bindings_wma::{
    IMFMediaBuffer, IMFMediaType, IMFSample, IMFSourceReader, MF_E_INVALID_POSITION,
    MF_E_INVALIDSTREAMNUMBER, MF_E_TOPO_CODEC_NOT_FOUND, MF_E_UNSUPPORTED_BYTESTREAM_TYPE,
    MF_MT_AUDIO_CHANNEL_MASK, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_SOURCE_READER_MEDIASOURCE,
    MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MF_VERSION, MFAudioFormat_Float, MFMediaType_Audio, MFMediaType_Video,
    MFSTARTUP_LITE, PROPVARIANT, VT_I8, VT_UI8,
};
use crate::com::ComGuard;
use crate::dynlib::Library;

const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM as u32;
/// 1 秒（100ns）。
const SECOND: i128 = 10_000_000;

type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type CreateMediaType = unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT;
type CreateByteStream = unsafe extern "system" fn(*mut c_void, *mut Option<IUnknown>) -> HRESULT;
type CreateSourceReader =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *mut Option<IMFSourceReader>) -> HRESULT;

/// Media Foundation の関数。引けたら DLL を手放さないので、いつでも呼べる。
#[derive(Clone, Copy)]
struct Functions {
    startup: Startup,
    shutdown: Shutdown,
    create_media_type: CreateMediaType,
    create_byte_stream: CreateByteStream,
    create_source_reader: CreateSourceReader,
}

impl Functions {
    fn load(platform: &str, read_write: &str) -> windows_core::Result<Self> {
        let platform = Library::open(platform)?;
        let read_write = Library::open(read_write)?;
        // SAFETY: 型は `mfapi.h`・`mfidl.h`・`mfreadwrite.h` の宣言どおり。全部引けたら、下で DLL を
        // プロセスの終わりまで残す。
        let functions = unsafe {
            Self {
                startup: platform.get(c"MFStartup")?,
                shutdown: platform.get(c"MFShutdown")?,
                create_media_type: platform.get(c"MFCreateMediaType")?,
                create_byte_stream: platform.get(c"MFCreateMFByteStreamOnStream")?,
                create_source_reader: read_write.get(c"MFCreateSourceReaderFromByteStream")?,
            }
        };
        // Media Foundation は自分のスレッドを持つので、DLL を外すと、動いているコードが消えるおそれがある。
        std::mem::forget((platform, read_write));
        Ok(functions)
    }
}

/// Media Foundation の起動 1 回分。手放すと停止し、その後で COM から出る。
struct Session {
    shutdown: Shutdown,
    _com: Option<Arc<ComGuard>>,
}

impl Session {
    fn start(functions: &Functions) -> Result<Self, OpenError> {
        let com = ComGuard::enter().map_err(OpenError::unsupported)?;
        // SAFETY: `functions` の DLL は残っている。成功した分は `drop` が 1 回だけ戻す。
        unsafe { (functions.startup)(MF_VERSION as u32, MFSTARTUP_LITE as u32) }
            .ok()
            .map_err(missing_feature)?;
        Ok(Self {
            shutdown: functions.shutdown,
            _com: com,
        })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: `start` で成功した起動の 1 回分を戻す。この音の Media Foundation の物は、持ち主が先に手放している。
        if let Err(error) = unsafe { (self.shutdown)() }.ok() {
            tracing::warn!(hresult = ?error.code(), error = %error, "[reader] failed to shut down Media Foundation");
        }
    }
}

/// ASF の音声 1 本を読む読み手。欄は宣言の順に捨てられるので、`source` を先頭、`_session` を最後に置く。
struct WmaReader {
    source: IMFSourceReader,
    file: Arc<File>,
    functions: Functions,
    info: SourceInfo,
    /// 番号 0 のフレームの時刻（100ns）。
    origin: i64,
    /// ヘッダーに書かれた時間（100ns）。無いか 0 なら `None`。
    header_time: Option<i64>,
    /// 手前へ移って番号を決めてよい種類か。
    fast_seek: bool,
    /// `chunk` の終わりのフレームの番号。
    position: u64,
    /// デコードした塊（チャンネルを交互に並べたサンプル）。`used` より前は渡し終えた。
    chunk: Vec<f32>,
    used: usize,
    ended: bool,
    _session: Session,
}

pub(super) fn open(file: File) -> Result<Box<dyn Reader>, OpenError> {
    Ok(Box::new(open_with(file, "mfplat.dll", "mfreadwrite.dll")?))
}

/// 名前を渡した 2 つの DLL の Media Foundation で開く。
fn open_with(file: File, platform: &str, read_write: &str) -> Result<WmaReader, OpenError> {
    let functions = Functions::load(platform, read_write).map_err(missing_feature)?;
    // 途中で失敗しても読み手を先に手放すように、`source` より前に作る。
    let session = Session::start(&functions)?;
    let file = Arc::new(file);
    let source = open_source(&functions, &file)?;

    // SAFETY: `source` は生きていて、書き込み先は呼び出しの間生きている。
    let output = created(|out| unsafe { source.GetCurrentMediaType(AUDIO, out) })
        .map_err(OpenError::unsupported)?;
    let sample_rate =
        get_u32(&output, &MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(OpenError::unsupported)?;
    let channels = get_u32(&output, &MF_MT_AUDIO_NUM_CHANNELS).map_err(OpenError::unsupported)?;
    check_format(sample_rate, channels as usize)?;
    let count = channels as u16;
    let mask = get_u32(&output, &MF_MT_AUDIO_CHANNEL_MASK)
        .ok()
        .filter(|&mask| mask != 0);

    let header_time = header_time(&source);
    // SAFETY: `source` は生きていて、書き込み先は呼び出しの間生きている。
    let native = created(|out| unsafe { source.GetNativeMediaType(AUDIO, 0, out) })
        .map_err(OpenError::unsupported)?;
    let subtype = get_guid(&native, &MF_MT_SUBTYPE).map_err(OpenError::unsupported)?;
    // Standard の 2 つの版と Professional。時間が 0 のファイルでは、手前へ移ると何も読めないことがある。
    let fast_seek = matches!(subtype.data1, 0x160..=0x162) && header_time.is_some();

    let mut chunk = Vec::new();
    let origin = read_block(&source, count, &mut chunk)
        .map_err(OpenError::unsupported)?
        .unwrap_or(0);
    Ok(WmaReader {
        source,
        file,
        functions,
        info: SourceInfo {
            sample_rate,
            channels: ChannelLayout { count, mask },
            length: None,
            seekable: true,
            loop_tags: None,
        },
        origin,
        header_time,
        fast_seek,
        position: (chunk.len() / usize::from(count)) as u64,
        chunk,
        used: 0,
        ended: false,
        _session: session,
    })
}

impl Reader for WmaReader {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>, max_frames: usize) -> Result<usize, ReadError> {
        let count = self.info.channels.count;
        let channels = usize::from(count);
        let mut added = 0;
        while added < max_frames && !self.ended {
            if self.used == self.chunk.len() {
                self.used = 0;
                if read_block(&self.source, count, &mut self.chunk)?.is_none() {
                    if is_cut_off(
                        self.header_time,
                        self.origin,
                        self.position,
                        self.info.sample_rate,
                    ) {
                        return Err(ReadError(
                            "the file ended before the time in its header".into(),
                        ));
                    }
                    self.ended = true;
                    break;
                }
                self.position += (self.chunk.len() / channels) as u64;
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
        let count = self.info.channels.count;
        let lead = u64::from(self.info.sample_rate);
        let landed = match frame.checked_sub(lead) {
            Some(start @ 1..) if self.fast_seek => self.land(start, frame)?,
            _ => None,
        };
        let (source, mut chunk, mut start) = match landed {
            Some(landed) => landed,
            None => {
                let source = self.reopen()?;
                let mut chunk = Vec::new();
                read_block(&source, count, &mut chunk)?;
                (source, chunk, 0)
            }
        };
        while !chunk.is_empty() {
            let position = start + (chunk.len() / usize::from(count)) as u64;
            if frame < position {
                self.source = source;
                self.position = position;
                self.used = (frame - start) as usize * usize::from(count);
                self.chunk = chunk;
                self.ended = false;
                return Ok(());
            }
            start = position;
            read_block(&source, count, &mut chunk)?;
        }
        Err(past_the_end(frame))
    }
}

impl WmaReader {
    fn reopen(&self) -> Result<IMFSourceReader, ReadError> {
        open_source(&self.functions, &self.file).map_err(|error| ReadError(error.message))
    }

    /// 作り直した読み手を `start` のあたりへ移し、最初の塊と、その始まりの番号を付けて返す。
    /// 番号が確かでないか `frame` より後ろなら `None`、`frame` が終わりより後ろと分かれば誤り。
    fn land(
        &self,
        start: u64,
        frame: u64,
    ) -> Result<Option<(IMFSourceReader, Vec<f32>, u64)>, ReadError> {
        let rate = i128::from(self.info.sample_rate);
        let time = i128::from(self.origin) + i128::from(start) * SECOND / rate;
        let time = i64::try_from(time).map_err(|_| past_the_end(frame))?;
        // 1 度でも読んだ読み手で位置を移すと、次の `ReadSample` が返らなくなることがある。
        // だから `self.source` は移さず、作り直した読み手を、何も読まないうちに移す。
        let source = self.reopen()?;
        let mut position = PROPVARIANT::default();
        // SAFETY: `VT_I8` のときの中身は `hVal` で、後片付けの要る物を持たない。
        unsafe {
            let position = &mut *position.Anonymous.Anonymous;
            position.vt = VT_I8 as _;
            position.Anonymous.hVal.QuadPart = time;
        }
        // SAFETY: `source` は生きていて、2 つの引数は呼び出しの間生きている。空の GUID は 100ns の時刻を示す。
        let moved = unsafe { source.SetCurrentPosition(&GUID::zeroed(), &position) };
        if moved == MF_E_INVALID_POSITION {
            return Err(past_the_end(frame));
        }
        if moved.is_err() {
            return Ok(None);
        }
        let mut chunk = Vec::new();
        let Ok(Some(time)) = read_block(&source, self.info.channels.count, &mut chunk) else {
            return Ok(None);
        };
        Ok(time
            .checked_sub(self.origin)
            .and_then(|time| landed_frame(time, self.info.sample_rate))
            .filter(|&landed| landed <= frame)
            .map(|landed| (source, chunk, landed)))
    }
}

fn past_the_end(frame: u64) -> ReadError {
    ReadError(format!("frame {frame} is past the end"))
}

/// 手前へ移って着いた塊の始まりの番号。番号 0 からの時刻（100ns）で決め、確かでなければ `None`。
fn landed_frame(since_origin: i64, sample_rate: u32) -> Option<u64> {
    // Standard と Professional の塊は 512 の倍数から始まる。時刻はミリ秒の刻みなので、ずれは 1 ミリ秒までである。
    const STEP: i128 = 512;
    let rate = i128::from(sample_rate);
    let near = (i128::from(since_origin) * rate + SECOND / 2).div_euclid(SECOND);
    let frame = (near + STEP / 2).div_euclid(STEP) * STEP;
    ((near - frame).abs() <= rate / 1_000 + 1)
        .then_some(frame)
        .and_then(|frame| u64::try_from(frame).ok())
}

/// 読めた音声の終わり（`position`）が、ヘッダーの時間より 1 秒以上手前か。
/// ヘッダーの時間は音声の始まる前の時間を含むので、`origin` も数える。
fn is_cut_off(header_time: Option<i64>, origin: i64, position: u64, sample_rate: u32) -> bool {
    header_time.is_some_and(|header_time| {
        let rate = i128::from(sample_rate);
        let expected = (i128::from(header_time) - i128::from(origin)) * rate;
        expected - i128::from(position) * SECOND >= SECOND * rate
    })
}

/// 読み手を作る。音声が 1 本で映像が無いことを確かめ、出力を `f32` に決める。
fn open_source(functions: &Functions, file: &Arc<File>) -> Result<IMFSourceReader, OpenError> {
    let stream = file_stream::file_stream(Arc::clone(file));
    // SAFETY: `stream` は生きている `IStream` で、Media Foundation は起動している。
    let bytes = created(|out| unsafe { (functions.create_byte_stream)(stream.as_raw(), out) })
        .map_err(OpenError::unsupported)?;
    // SAFETY: `bytes` は生きている `IMFByteStream`。第 2 引数は空でよい。
    let source =
        created(|out| unsafe { (functions.create_source_reader)(bytes.as_raw(), null_mut(), out) })
            .map_err(source_error)?;

    let (mut audio, mut video) = (0, 0);
    for index in 0.. {
        // SAFETY: `source` は生きていて、書き込み先は呼び出しの間生きている。
        let native = match created(|out| unsafe { source.GetNativeMediaType(index, 0, out) }) {
            Err(error) if error.code() == MF_E_INVALIDSTREAMNUMBER => break,
            native => native.map_err(OpenError::unsupported)?,
        };
        let major = get_guid(&native, &MF_MT_MAJOR_TYPE).map_err(OpenError::unsupported)?;
        audio += u32::from(major == MFMediaType_Audio);
        video += u32::from(major == MFMediaType_Video);
    }
    if (audio, video) != (1, 0) {
        return Err(OpenError::unsupported(format_args!(
            "{audio} audio and {video} video streams"
        )));
    }

    // 選んだまま読まないストリームのサンプルが、Media Foundation の中にたまるのを避ける。
    for (stream, selected) in [(MF_SOURCE_READER_ALL_STREAMS as u32, false), (AUDIO, true)] {
        // SAFETY: `source` は生きている。
        unsafe { source.SetStreamSelection(stream, selected) }
            .ok()
            .map_err(OpenError::unsupported)?;
    }

    // SAFETY: Media Foundation は起動していて、書き込み先は呼び出しの間生きている。
    let output = created(|out| unsafe { (functions.create_media_type)(out) })
        .map_err(OpenError::unsupported)?;
    for (key, value) in [
        (MF_MT_MAJOR_TYPE, MFMediaType_Audio),
        (MF_MT_SUBTYPE, MFAudioFormat_Float),
    ] {
        // SAFETY: `output` は生きていて、`key` と `value` は呼び出しの間生きている。
        unsafe { output.SetGUID(&key, &value) }
            .ok()
            .map_err(OpenError::unsupported)?;
    }
    // SAFETY: `source` と `output` は生きている。
    unsafe { source.SetCurrentMediaType(AUDIO, None, &output) }
        .ok()
        .map_err(source_error)?;
    Ok(source)
}

/// 次のブロックを `chunk` に入れ、その時刻（100ns）を返す。`None` は終わりで、`chunk` は空になる。
fn read_block(
    source: &IMFSourceReader,
    channels: u16,
    chunk: &mut Vec<f32>,
) -> Result<Option<i64>, ReadError> {
    chunk.clear();
    loop {
        let (mut flags, mut time, mut sample) = (0, 0, None);
        // SAFETY: `source` は生きていて、書き込み先は呼び出しの間生きている。
        unsafe {
            source.ReadSample(
                AUDIO,
                0,
                None,
                Some(&mut flags),
                Some(&mut time),
                Some(&mut sample),
            )
        }
        .ok()
        .map_err(read_error)?;
        let flags = flags as i32;
        if flags & (MF_SOURCE_READERF_ERROR | MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED) != 0 {
            return Err(ReadError(format!(
                "Media Foundation stopped reading (flags {flags:#x})"
            )));
        }
        if let Some(sample) = sample {
            copy_samples(&sample, channels, chunk)?;
            if !chunk.is_empty() {
                return Ok(Some(time));
            }
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM != 0 {
            return Ok(None);
        }
    }
}

fn copy_samples(sample: &IMFSample, channels: u16, chunk: &mut Vec<f32>) -> Result<(), ReadError> {
    // SAFETY: `sample` は生きていて、書き込み先は呼び出しの間生きている。
    let buffer: IMFMediaBuffer =
        created(|out| unsafe { sample.ConvertToContiguousBuffer(out) }).map_err(read_error)?;
    let (mut data, mut length) = (null_mut(), 0);
    // SAFETY: `buffer` は生きていて、書き込み先は呼び出しの間生きている。成功した分は下で 1 回だけ戻す。
    unsafe { buffer.Lock(&mut data, None, Some(&mut length)) }
        .ok()
        .map_err(read_error)?;
    let whole = (length as usize).is_multiple_of(size_of::<f32>() * usize::from(channels));
    if whole && length > 0 {
        // SAFETY: 成功した `Lock` は、`Unlock` まで読める `length` バイトの先頭を返す。
        let bytes = unsafe { std::slice::from_raw_parts(data, length as usize) };
        let (samples, _) = bytes.as_chunks();
        chunk.extend(samples.iter().map(|&sample| f32::from_ne_bytes(sample)));
    }
    // SAFETY: 上の `Lock` の 1 回分を戻す。`data` はこの後使わない。
    unsafe { buffer.Unlock() }.ok().map_err(read_error)?;
    if !whole {
        return Err(ReadError(format!(
            "a block of {length} bytes is not whole frames of {channels} channels"
        )));
    }
    Ok(())
}

fn header_time(source: &IMFSourceReader) -> Option<i64> {
    let mut value = PROPVARIANT::default();
    // SAFETY: `source` は生きていて、`value` は空の `PROPVARIANT`。時間は `VT_UI8` で、後片付けの要る物を持たない。
    unsafe {
        source.GetPresentationAttribute(
            MF_SOURCE_READER_MEDIASOURCE as u32,
            &MF_PD_DURATION,
            &mut value,
        )
    }
    .ok()
    .ok()?;
    // SAFETY: `vt` はどの `PROPVARIANT` にも在り、`VT_UI8` のときの中身は `uhVal` である。
    let time = unsafe {
        let value = &value.Anonymous.Anonymous;
        (i32::from(value.vt) == VT_UI8).then(|| value.Anonymous.uhVal.QuadPart)
    }?;
    i64::try_from(time).ok().filter(|&time| time > 0)
}

fn get_u32(format: &IMFMediaType, key: &GUID) -> windows_core::Result<u32> {
    let mut value = 0;
    // SAFETY: `format` は生きていて、`key` と `value` は呼び出しの間生きている。
    unsafe { format.GetUINT32(key, &mut value) }.ok()?;
    Ok(value)
}

fn get_guid(format: &IMFMediaType, key: &GUID) -> windows_core::Result<GUID> {
    let mut value = GUID::zeroed();
    // SAFETY: `format` は生きていて、`key` と `value` は呼び出しの間生きている。
    unsafe { format.GetGUID(key, &mut value) }.ok()?;
    Ok(value)
}

/// COM の物を書き込み先に返す呼び出しの結果。
fn created<T>(call: impl FnOnce(*mut Option<T>) -> HRESULT) -> windows_core::Result<T> {
    let mut value = None;
    call(&mut value).ok()?;
    value.ok_or_else(|| E_POINTER.into())
}

fn read_error(error: windows_core::Error) -> ReadError {
    ReadError(error.to_string())
}

fn missing_feature(error: windows_core::Error) -> OpenError {
    OpenError::unsupported(format_args!(
        "Windows has no feature to read this WMA file (N editions need the Media Feature Pack): {error}"
    ))
}

/// ASF の読み手かデコーダーが無いことを示す誤りだけを、機能が無い文にする。
fn source_error(error: windows_core::Error) -> OpenError {
    if [MF_E_UNSUPPORTED_BYTESTREAM_TYPE, MF_E_TOPO_CODEC_NOT_FOUND].contains(&error.code()) {
        missing_feature(error)
    } else {
        OpenError::unsupported(error)
    }
}
