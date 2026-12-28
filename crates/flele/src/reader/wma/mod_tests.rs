//! WMA の読み手のテスト。

use std::cell::Cell;
use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use temp_path_kit::TempPath;
use windows_core::HRESULT;

use super::file_stream::{IStream, file_stream};
use super::{CreateSourceReader, WmaReader, is_cut_off, landed_frame, open, open_with};
use crate::bindings::E_POINTER;
use crate::bindings_wma::{
    E_NOTIMPL, IMFSourceReader, STATSTG, STG_E_INVALIDFUNCTION, STG_E_READFAULT, STGTY_STREAM,
    STREAM_SEEK, STREAM_SEEK_CUR, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use crate::reader::tests::tone_levels;
use crate::reader::{ChannelLayout, OpenError, ReadError, Reader, SourceInfo};
use crate::stream::{OpenRequest, ReaderEvent, ReaderLink, ReaderSpawner, ThreadSpawner};
use crate::types::{FailureKind, Looping, Position, SoundId};

const S_OK: HRESULT = HRESULT(0);
const S_FALSE: HRESULT = HRESULT(1);

fn file_of(bytes: &[u8]) -> (TempPath, Arc<File>) {
    let dir = TempPath::new("flele-wma-stream");
    let path = dir.child("bytes.bin");
    std::fs::write(&path, bytes).unwrap();
    let file = Arc::new(File::open(path).unwrap());
    (dir, file)
}

fn read(stream: &IStream, count: u32) -> (HRESULT, Vec<u8>) {
    let mut bytes = vec![0xaa; count as usize];
    let mut done = u32::MAX;
    // SAFETY: `bytes` は `count` バイトを受けられ、`done` もこの関数の間生きている。
    let result = unsafe { stream.Read(bytes.as_mut_ptr().cast(), count, &mut done) };
    bytes.truncate(done as usize);
    (result, bytes)
}

fn seek(stream: &IStream, offset: i64, origin: STREAM_SEEK) -> (HRESULT, u64) {
    let mut position = u64::MAX;
    // SAFETY: `position` はこの関数の間生きている。
    let result = unsafe { stream.Seek(offset, origin as u32, &mut position) };
    (result, position)
}

#[test]
fn reading_across_the_end_returns_the_rest_and_s_false() {
    let (_dir, file) = file_of(b"0123456789");
    let stream = file_stream(file);
    assert_eq!(read(&stream, 0), (S_OK, vec![]));
    assert_eq!(read(&stream, 4), (S_OK, b"0123".to_vec()));
    assert_eq!(read(&stream, 10), (S_FALSE, b"456789".to_vec()));
    assert_eq!(read(&stream, 1), (S_FALSE, vec![]));
}

#[test]
fn streams_on_one_file_keep_their_own_positions() {
    let (_dir, file) = file_of(b"0123456789");
    let first = file_stream(Arc::clone(&file));
    let second = file_stream(file);
    assert_eq!(read(&first, 3), (S_OK, b"012".to_vec()));
    assert_eq!(seek(&second, 5, STREAM_SEEK_SET), (S_OK, 5));
    assert_eq!(read(&first, 3), (S_OK, b"345".to_vec()));
    assert_eq!(read(&second, 3), (S_OK, b"567".to_vec()));
    assert_eq!(read(&first, 3), (S_OK, b"678".to_vec()));
}

#[test]
fn seek_moves_from_each_origin_and_refuses_impossible_positions() {
    let (_dir, file) = file_of(b"0123456789");
    let stream = file_stream(file);
    assert_eq!(seek(&stream, 4, STREAM_SEEK_SET), (S_OK, 4));
    assert_eq!(seek(&stream, -1, STREAM_SEEK_CUR), (S_OK, 3));
    assert_eq!(seek(&stream, -3, STREAM_SEEK_END), (S_OK, 7));
    for (offset, origin) in [
        (-1, STREAM_SEEK_SET),
        (-8, STREAM_SEEK_CUR),
        (-11, STREAM_SEEK_END),
        (i64::MIN, STREAM_SEEK_CUR),
        (i64::MAX, STREAM_SEEK_CUR),
        (0, 3),
    ] {
        let refused = (STG_E_INVALIDFUNCTION, u64::MAX);
        assert_eq!(seek(&stream, offset, origin), refused, "{offset} {origin}");
    }
    assert_eq!(read(&stream, 1), (S_OK, b"7".to_vec()));
    assert_eq!(seek(&stream, 20, STREAM_SEEK_SET), (S_OK, 20));
    assert_eq!(read(&stream, 1), (S_FALSE, vec![]));
}

#[test]
fn null_pointers_get_a_fixed_answer() {
    let (_dir, file) = file_of(b"0123456789");
    let stream = file_stream(file);
    let mut bytes = [0; 2];
    let mut done = u32::MAX;
    // SAFETY: 空でないポインターは、どれもこのテストの間生きている値を指す。
    unsafe {
        let buffer = bytes.as_mut_ptr().cast();
        assert_eq!(stream.Read(buffer, 2, null_mut()), S_OK);
        assert_eq!(stream.Read(null_mut(), 2, &mut done), E_POINTER);
        assert_eq!(stream.Read(null_mut(), 2, null_mut()), E_POINTER);
        assert_eq!(stream.Seek(1, STREAM_SEEK_CUR as u32, null_mut()), S_OK);
        assert_eq!(stream.Stat(null_mut(), 0), E_POINTER);
    }
    assert_eq!(&bytes, b"01");
    assert_eq!(done, 0);
    assert_eq!(read(&stream, 1), (S_OK, b"3".to_vec()));
}

#[test]
fn stat_answers_the_kind_and_the_size() {
    let (_dir, file) = file_of(b"0123456789");
    let mut stat = STATSTG::default();
    // SAFETY: `stat` はこのテストの間生きていて、`cbSize` はどのビットの並びでも整数として読める。
    let (result, size) = unsafe {
        let result = file_stream(file).Stat(&mut stat, 0);
        (result, stat.cbSize.QuadPart)
    };
    assert_eq!((result, size), (S_OK, 10));
    assert_eq!(stat.r#type, STGTY_STREAM as u32);
    assert!(stat.pwcsName.is_null());
}

#[test]
fn the_other_methods_are_not_implemented() {
    let (_dir, file) = file_of(b"0123456789");
    let stream = file_stream(file);
    // SAFETY: どれも引数を見ずに断る。
    let results = unsafe {
        [
            stream.Write(null_mut(), 0, null_mut()),
            stream.SetSize(0),
            stream.CopyTo(null_mut(), 0, null_mut(), null_mut()),
            stream.Commit(0),
            stream.Revert(),
            stream.LockRegion(0, 0, 0),
            stream.UnlockRegion(0, 0, 0),
            stream.Clone(null_mut()),
        ]
    };
    assert_eq!(results, [E_NOTIMPL; 8]);
}

#[test]
fn unreadable_file_is_a_read_fault() {
    let dir = TempPath::new("flele-wma-stream");
    let file = File::create(dir.child("write-only.bin")).unwrap();
    let stream = file_stream(Arc::new(file));
    assert_eq!(read(&stream, 1), (STG_E_READFAULT, vec![]));
}

#[test]
fn threads_sharing_a_stream_read_every_byte_once() {
    struct Shared(IStream);
    // SAFETY: 中身の `FileStream` は `Sync` で、参照の数も原子的に数える。
    unsafe impl Sync for Shared {}

    let bytes: Vec<u8> = (0..2_000_u32).flat_map(u32::to_le_bytes).collect();
    let (_dir, file) = file_of(&bytes);
    let shared = Shared(file_stream(file));
    let take_all = || {
        let shared = &shared;
        std::iter::from_fn(|| {
            let (_, word) = read(&shared.0, 4);
            word.try_into().ok().map(u32::from_le_bytes)
        })
        .collect::<Vec<_>>()
    };
    let mut words = std::thread::scope(|scope| {
        let readers = [(); 4].map(|()| scope.spawn(take_all));
        readers.map(|reader| reader.join().unwrap()).concat()
    });
    words.sort_unstable();
    assert!(words.into_iter().eq(0..2_000));
}

/// `start` から 8 バイトの整数を替える。
fn with_u64(bytes: &[u8], start: usize, value: u64) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes[start..start + 8].copy_from_slice(&value.to_le_bytes());
    bytes
}

#[test]
fn data_that_says_more_than_the_file_has_shows_what_it_has() {
    // 頭 30 バイトと、その次の、大きさ 34 バイトの物。
    let whole: Vec<u8> = (0..64).collect();
    let whole = with_u64(&with_u64(&whole, 16, 30), 46, 34);
    let cut = with_u64(&whole, 46, 35);
    for (name, bytes, shown) in [
        ("whole", &whole, &whole),
        ("one byte short", &cut, &whole),
        ("absurd size", &with_u64(&whole, 46, u64::MAX), &whole),
        (
            "more bytes follow",
            &with_u64(&whole, 46, 33),
            &with_u64(&whole, 46, 33),
        ),
        (
            "absurd head",
            &with_u64(&cut, 16, u64::MAX),
            &with_u64(&cut, 16, u64::MAX),
        ),
        ("no size", &cut[..53].to_vec(), &cut[..53].to_vec()),
    ] {
        let (_dir, file) = file_of(bytes);
        for count in [1, 7, 50, 100] {
            let stream = file_stream(Arc::clone(&file));
            let read =
                std::iter::from_fn(|| Some(read(&stream, count).1).filter(|b| !b.is_empty()));
            assert_eq!(&read.collect::<Vec<_>>().concat(), shown, "{name}, {count}");
        }
    }
}

fn specimen(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/specimens");
    std::fs::read(folder.join(name)).unwrap()
}

/// 検体を読むのに要る DLL が Windows に無ければ、飛ばすことを書いて真を返す。
fn missing_dll() -> bool {
    let system32 = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32");
    let missing = [
        "mfplat.dll",
        "mfreadwrite.dll",
        "mfasfsrcsnk.dll",
        "WMADMOD.DLL",
    ]
    .into_iter()
    .find(|name| !system32.join(name).exists());
    if let Some(name) = missing {
        // `println!` は、成功したテストでは表示されない。
        writeln!(std::io::stderr(), "skipped a WMA test: no {name}").unwrap();
    }
    missing.is_some()
}

fn open_bytes(bytes: &[u8]) -> Result<WmaReader, OpenError> {
    let (_dir, file) = file_of(bytes);
    let file = Arc::into_inner(file).unwrap();
    open_with(file, "mfplat.dll", "mfreadwrite.dll")
}

#[test]
fn opening_reads_the_format_and_the_first_block() {
    if missing_dll() {
        return;
    }
    let reader = open_bytes(&specimen("tone.wma")).unwrap();
    assert_eq!(
        reader.info,
        SourceInfo {
            sample_rate: 22_050,
            channels: ChannelLayout {
                count: 2,
                mask: None,
            },
            length: None,
            seekable: true,
            loop_tags: None,
        }
    );
    assert!(reader.fast_seek);
    let seconds = reader.header_time.unwrap() as f64 / 1e7;
    assert!((2.9..3.2).contains(&seconds), "{seconds}");
    let origin = reader.origin as f64 / 1e7;
    assert!((0.0..0.1).contains(&origin), "{origin}");
    assert_eq!(reader.position, reader.chunk.len() as u64 / 2);
    assert!(reader.chunk.iter().any(|sample| sample.abs() > 0.1));
}

#[test]
fn file_without_blocks_opens_and_leaves_the_end_to_reading() {
    if missing_dll() {
        return;
    }
    let bytes = specimen("tone.wma");
    let header = u64::from_le_bytes(bytes[16..24].try_into().unwrap()) as usize;
    // データの塊の頭は 50 バイト。
    let mut reader = open_bytes(&bytes[..header + 50]).unwrap();
    assert_eq!((reader.origin, reader.position), (0, 0));
    assert!(reader.chunk.is_empty() && !reader.ended);
    assert!(read_all(&mut reader).is_err());
}

#[test]
fn unreadable_contents_are_unsupported() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let garbage = [&tone[..16], &[0xa5; 4_096]].concat();
    for (name, bytes, reason) in [
        ("cut in the header", tone[..100].to_vec(), ""),
        ("garbage after the head", garbage, ""),
        ("two-audio.wma", specimen("two-audio.wma"), "2 audio"),
        ("video.wma", specimen("video.wma"), "1 video"),
    ] {
        let error = open_bytes(&bytes).err().expect(name);
        assert_eq!(error.kind, FailureKind::Unsupported, "{name}");
        assert!(error.message.contains(reason), "{name}: {error}");
        assert!(!error.message.contains("no feature"), "{name}: {error}");
    }
    open_bytes(&tone).unwrap();
}

#[test]
fn missing_dll_or_function_is_a_missing_windows_feature() {
    let missing = "no-such-library-for-test.dll";
    for (platform, read_write) in [
        (missing, "mfreadwrite.dll"),
        ("mfplat.dll", missing),
        ("kernel32.dll", "mfreadwrite.dll"),
    ] {
        let (_dir, file) = file_of(b"");
        let file = Arc::into_inner(file).unwrap();
        let error = open_with(file, platform, read_write).err().unwrap();
        assert_eq!(error.kind, FailureKind::Unsupported, "{platform}");
        let reason = "Windows has no feature to read this WMA file \
            (N editions need the Media Feature Pack): ";
        assert!(error.message.contains(reason), "{error}");
    }
}

fn read_all(reader: &mut dyn Reader) -> Result<Vec<f32>, ReadError> {
    let mut out = Vec::new();
    while reader.read(&mut out, 700)? > 0 {}
    Ok(out)
}

#[test]
fn the_reader_selection_opens_wma_by_its_head_not_its_extension() {
    if missing_dll() {
        return;
    }
    let dir = TempPath::new("flele-wma-extension");
    let path = dir.child("sound.wav");
    std::fs::write(&path, specimen("tone.wma")).unwrap();
    let mut reader = crate::reader::open(&path).unwrap();
    assert_eq!(reader.info().sample_rate, 22_050);
    assert_eq!(read_all(reader.as_mut()).unwrap().len(), 65_536 * 2);
}

/// ファイルの性質の塊が始まる所。
fn file_properties(bytes: &[u8]) -> usize {
    let id = b"\xa1\xdc\xab\x8c\x47\xa9\xcf\x11\x8e\xe4\x00\xc0\x0c\x20\x53\x65";
    bytes.windows(16).position(|window| window == id).unwrap()
}

/// ヘッダーに書かれた時間を 0 にする。
fn without_header_time(bytes: &[u8]) -> Vec<u8> {
    with_u64(bytes, file_properties(bytes) + 64, 0)
}

#[test]
fn reading_gives_the_synthesised_tones_from_frame_zero() {
    if missing_dll() {
        return;
    }
    let samples = read_all(&mut open_bytes(&specimen("tone.wma")).unwrap()).unwrap();
    let seconds = samples.len() as f32 / 2.0 / 22_050.0;
    assert!((2.9..3.1).contains(&seconds), "{seconds}");
    let tone = &samples[..2 * 22_050 * 2];
    for (channel, hz, level) in [
        (0, 440.0, 0.5),
        (0, 660.0, 0.0),
        (1, 660.0, 0.25),
        (1, 440.0, 0.0),
    ] {
        let (sine, cosine) = tone_levels(tone, channel, 22_050, hz);
        assert!(
            (sine - level).abs() < 0.06 * level + 0.005 && cosine.abs() < 0.005,
            "channel {channel}, {hz} Hz: {sine}, {cosine}"
        );
    }
}

#[test]
fn read_fills_the_requested_frames_and_appends() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    let mut reader = open_bytes(&tone).unwrap();
    let mut out = vec![9.0];
    assert_eq!(reader.read(&mut out, 30_000).unwrap(), 30_000);
    assert_eq!(out[0], 9.0);
    assert!(out[1..] == whole[..60_000]);
    let rest = whole.len() / 2 - 30_000;
    assert_eq!(reader.read(&mut out, usize::MAX).unwrap(), rest);
    assert!(out[1..] == whole);
    assert_eq!(reader.read(&mut out, 1).unwrap(), 0);
}

#[test]
fn seek_lands_on_the_exact_frame_and_refuses_the_end() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    let frames = whole.len() / 2;
    for fast_seek in [true, false] {
        let mut reader = open_bytes(&tone).unwrap();
        reader.fast_seek = fast_seek;
        for frame in [
            frames - 1,
            40_960,
            40_959,
            40_001,
            22_051,
            22_050,
            2_048,
            2_047,
            1,
            0,
        ] {
            reader.seek(frame as u64).unwrap();
            assert!(
                read_all(&mut reader).unwrap() == whole[frame * 2..],
                "{fast_seek} {frame}"
            );
        }

        reader.seek(30_000).unwrap();
        reader.read(&mut Vec::new(), 100).unwrap();
        let end = frames as u64;
        for frame in [end, end + 1, end + 22_050, u64::MAX] {
            assert!(reader.seek(frame).is_err(), "{fast_seek} {frame}");
        }
        assert!(read_all(&mut reader).unwrap() == whole[2 * 30_100..]);
    }
}

thread_local! {
    /// 本物の関数と、このスレッドが読み手を作った回数。
    static OPENS: Cell<(Option<CreateSourceReader>, u32)> = const { Cell::new((None, 0)) };
}

unsafe extern "system" fn counted_open(
    bytes: *mut c_void,
    attributes: *mut c_void,
    out: *mut Option<IMFSourceReader>,
) -> HRESULT {
    let (create, opens) = OPENS.get();
    OPENS.set((create, opens + 1));
    // SAFETY: 引数を、同じ約束の本物の関数へそのまま渡す。
    unsafe { create.unwrap()(bytes, attributes, out) }
}

/// シークの結果と、その間に読み手を作った回数。
fn seek_counting_opens(reader: &mut WmaReader, frame: u64) -> (Result<(), ReadError>, u32) {
    let create = reader.functions.create_source_reader;
    OPENS.set((Some(create), 0));
    reader.functions.create_source_reader = counted_open;
    let result = reader.seek(frame);
    reader.functions.create_source_reader = create;
    (result, OPENS.get().1)
}

#[test]
fn seek_trusts_block_times_only_when_they_give_a_sure_frame() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    // `origin` を早めると、時刻から決めた番号だけがその分ずれる。先頭から数えた番号はずれない。
    for (name, fast_seek, early, frame, opens, shift) in [
        ("moved", true, 512, 40_001, 1, 512),
        ("just over a second", true, 512, 22_051, 1, 512),
        ("a second", true, 512, 22_050, 1, 0),
        ("another kind", false, 512, 40_001, 1, 0),
        ("between two blocks", true, 256, 40_001, 2, 0),
    ] {
        let mut reader = open_bytes(&tone).unwrap();
        reader.fast_seek = fast_seek;
        reader.origin -= early * 10_000_000 / 22_050;
        let (result, opened) = seek_counting_opens(&mut reader, frame);
        result.unwrap();
        assert_eq!(opened, opens, "{name}");
        let start = 2 * (frame as usize - shift);
        assert!(read_all(&mut reader).unwrap() == whole[start..], "{name}");
    }
}

#[test]
fn seek_starts_over_when_it_lands_after_the_frame() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    // Media Foundation は、ヘッダーの時間とデータの大きさの割合から移る先を決める。
    // 欄の時間は、始まる前にためる時間（ミリ秒）を含む。
    let properties = file_properties(&tone);
    let lead = u64::from_le_bytes(tone[properties + 80..][..8].try_into().unwrap());
    let short_time = with_u64(&tone, properties + 64, lead * 10_000 + 5_000_000);
    let mut reader = open_bytes(&short_time).unwrap();
    assert!(reader.fast_seek);
    let (result, opens) = seek_counting_opens(&mut reader, 27_000);
    result.unwrap();
    assert_eq!(opens, 2);
    assert!(read_all(&mut reader).unwrap() == whole[2 * 27_000..]);
}

#[test]
fn seek_starts_over_when_moving_fails_or_gives_no_block() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    for (name, bytes, early) in [
        ("no header time", &without_header_time(&tone), 0),
        ("negative time", &tone, 100_000_000),
    ] {
        let mut reader = open_bytes(bytes).unwrap();
        reader.fast_seek = true;
        reader.origin -= early;
        let (result, opens) = seek_counting_opens(&mut reader, 40_001);
        result.unwrap();
        assert_eq!(opens, 2, "{name}");
        let mut out = Vec::new();
        reader.read(&mut out, 1_000).unwrap();
        assert!(out == whole[2 * 40_001..2 * 41_001], "{name}");
    }
}

#[test]
fn seek_far_past_the_end_is_refused_without_starting_over() {
    if missing_dll() {
        return;
    }
    let mut reader = open_bytes(&specimen("tone.wma")).unwrap();
    for (frame, opens) in [(200_000, 1), (u64::MAX, 0)] {
        let (result, opened) = seek_counting_opens(&mut reader, frame);
        assert!(result.unwrap_err().0.contains("past the end"), "{frame}");
        assert_eq!(opened, opens, "{frame}");
    }

    // 移る先の時刻は `origin` を含む。
    reader.origin += 1_000_000_000;
    let (result, opened) = seek_counting_opens(&mut reader, 40_001);
    assert!(result.unwrap_err().0.contains("past the end"));
    assert_eq!(opened, 1);
}

#[test]
fn landed_frame_rounds_a_millisecond_and_refuses_the_rest() {
    let time = |frames: f64, rate: u32| (frames * 1e7 / f64::from(rate)).round() as i64;
    for rate in [8_000, 22_050, 44_100, 48_000] {
        for frame in [0, 512, 1_536, 44_032, 512 * 1_000_000] {
            for error in [-10_000, 0, 10_000] {
                let landed = landed_frame(time(frame as f64, rate) + error, rate);
                assert_eq!(landed, Some(frame), "{rate} {frame} {error}");
            }
        }
    }
    for (frames, expected) in [
        (512.0 + 23.4, Some(512)),
        (512.0 + 23.6, None),
        (512.0 - 23.4, Some(512)),
        (512.0 - 23.6, None),
        (768.0, None),
        (-23.4, Some(0)),
        (-23.6, None),
        (-512.0, None),
    ] {
        assert_eq!(landed_frame(time(frames, 22_050), 22_050), expected);
    }
    assert_eq!(landed_frame(i64::MIN, 22_050), None);
}

#[test]
fn cut_off_file_fails_only_when_the_header_has_its_time() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    let half = &tone[..tone.len() / 2];

    let mut reader = open_bytes(half).unwrap();
    let error = read_all(&mut reader).unwrap_err();
    assert!(error.0.contains("header"), "{error}");
    assert!(read_all(&mut reader).is_err());
    reader.seek(26_000).unwrap();
    let mut out = Vec::new();
    reader.read(&mut out, 1_000).unwrap();
    assert!(out == whole[2 * 26_000..2 * 27_000]);

    let mut reader = open_bytes(&without_header_time(half)).unwrap();
    assert_eq!((reader.header_time, reader.fast_seek), (None, false));
    let short = read_all(&mut reader).unwrap();
    assert!((22_050..whole.len() - 2 * 22_050).contains(&short.len()));
    let frames = short.len() / 2;
    reader.seek(9_999).unwrap();
    assert!(read_all(&mut reader).unwrap() == short[2 * 9_999..]);
    assert!(reader.seek(frames as u64).is_err());
}

#[test]
fn cut_off_file_reads_the_same_beside_other_readers() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let half = &tone[..tone.len() / 2];
    let read_half = || {
        let mut reader = open_bytes(half).unwrap();
        let mut out = Vec::new();
        let error = reader.read(&mut out, usize::MAX).unwrap_err();
        assert!(error.0.contains("header"), "{error}");
        out.len()
    };
    let alone = read_half();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| (0..10).for_each(|_| assert_eq!(read_half(), alone)));
        }
    });
}

#[test]
fn absurd_sizes_in_the_header_end_at_the_real_end() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let data = u64::from_le_bytes(tone[16..24].try_into().unwrap()) as usize;
    let absurd = |bytes: &[u8]| {
        let properties = file_properties(bytes);
        [
            (properties + 40, 1 << 62),
            (properties + 56, 1 << 50),
            (data + 16, 1 << 62),
            (data + 40, 1 << 50),
        ]
        .into_iter()
        .fold(bytes.to_vec(), |bytes, (start, value)| {
            with_u64(&bytes, start, value)
        })
    };
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    let mut reader = open_bytes(&absurd(&tone)).unwrap();
    assert!(read_all(&mut reader).unwrap() == whole);
    assert!(reader.seek(whole.len() as u64).is_err());

    let mut reader = open_bytes(&absurd(&tone[..tone.len() / 2])).unwrap();
    let error = read_all(&mut reader).unwrap_err();
    assert!(error.0.contains("header"), "{error}");
    assert!(reader.seek(whole.len() as u64).is_err());
}

#[test]
fn open_file_can_be_written_renamed_and_deleted_by_others() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    let dir = TempPath::new("flele-wma-shared");
    let path = dir.child("tone.wma");
    std::fs::write(&path, &tone).unwrap();
    let mut reader = open(File::open(&path).unwrap()).unwrap_or_else(|error| panic!("{error}"));
    let mut out = Vec::new();
    reader.read(&mut out, 5_000).unwrap();

    let mut writer = File::options().write(true).open(&path).unwrap();
    writer.write_all(&tone).unwrap();
    drop(writer);
    let renamed = dir.child("renamed.wma");
    std::fs::rename(&path, &renamed).unwrap();
    std::fs::remove_file(&renamed).unwrap();

    out.extend(read_all(&mut *reader).unwrap());
    assert!(out == whole);
    reader.seek(12_345).unwrap();
    assert!(read_all(&mut *reader).unwrap() == whole[2 * 12_345..]);
}

#[test]
fn dropping_one_reader_leaves_the_other_reading() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    let [mut first, mut second] = [(); 2].map(|()| open_bytes(&tone).unwrap());
    let mut out = Vec::new();
    first.read(&mut Vec::new(), 5_000).unwrap();
    second.read(&mut out, 5_000).unwrap();
    drop(first);
    out.extend(read_all(&mut second).unwrap());
    assert!(out == whole);
}

#[test]
fn cut_off_means_a_second_or_more_before_the_header_time() {
    const SECOND: i64 = 10_000_000;
    let rate = 22_050;
    let frames = |seconds: u64| seconds * u64::from(rate);
    for (header_time, origin, position, expected) in [
        (Some(3 * SECOND), 0, frames(3), false),
        (Some(3 * SECOND), 0, frames(4), false),
        (Some(3 * SECOND), 0, frames(2) + 1, false),
        (Some(3 * SECOND), 0, frames(2), true),
        (Some(3 * SECOND), 0, 0, true),
        // 音声が 2 秒遅れて始まり、最後まで読めた。
        (Some(5 * SECOND), 2 * SECOND, frames(3), false),
        (Some(5 * SECOND), 2 * SECOND, frames(2), true),
        (Some(SECOND - 1), 0, 0, false),
        (None, 0, 0, false),
        (Some(i64::MAX), i64::MIN, 0, true),
        (Some(i64::MAX), 0, u64::MAX, false),
    ] {
        assert_eq!(
            is_cut_off(header_time, origin, position, rate),
            expected,
            "{header_time:?} {origin} {position}"
        );
    }
}

/// 本物の読み手を、音を流すスレッドで開く。
fn stream(
    bytes: &[u8],
    start: u64,
    looping: Looping,
) -> (TempPath, Box<dyn ReaderLink>, Receiver<ReaderEvent>) {
    let dir = TempPath::new("flele-wma-loop");
    let path = dir.child("sound.wma");
    std::fs::write(&path, bytes).unwrap();
    let request = OpenRequest {
        path,
        start: Position::Frame(start),
        looping,
    };
    let (sender, events) = channel();
    let link = ThreadSpawner
        .spawn(
            SoundId(1),
            request,
            Arc::new(move |event| drop(sender.send(event))),
        )
        .unwrap();
    (dir, link, events)
}

/// 次の知らせ。上限は、壊れたときに止まらないためだけに在る。
fn next_event(events: &Receiver<ReaderEvent>) -> ReaderEvent {
    events
        .recv_timeout(Duration::from_secs(60))
        .expect("an event")
}

#[test]
fn looping_through_the_stream_thread_joins_the_end_to_the_start() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let whole = read_all(&mut open_bytes(&tone).unwrap()).unwrap();
    let frames = whole.len() / 2;
    let range = Looping::Range {
        start: 30_000,
        end: 50_001,
    };
    for (looping, start, end) in [(range, 30_000, 50_001), (Looping::Whole, 0, frames)] {
        let (_dir, link, events) = stream(&tone, 0, looping);
        assert!(matches!(next_event(&events), ReaderEvent::Opened { .. }));
        let mut played = Vec::new();
        let mut wraps = 0;
        while wraps < 2 {
            link.credit(1);
            match next_event(&events) {
                ReaderEvent::Block { block, .. } => {
                    played.extend_from_slice(&block.pcm);
                    wraps += u32::from(block.wraps);
                }
                other => panic!("{other:?}"),
            }
        }
        let again = &whole[2 * start..2 * end];
        assert!(
            played == [&whole[..2 * end], again].concat(),
            "{looping:?}: {} frames",
            played.len() / 2
        );
    }
}

#[test]
fn starting_at_or_after_the_end_fails_as_outside_the_audio() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let end = read_all(&mut open_bytes(&tone).unwrap()).unwrap().len() as u64 / 2;
    for start in [end, end + 1, u64::MAX] {
        for looping in [Looping::Off, Looping::Whole] {
            let (_dir, _link, events) = stream(&tone, start, looping);
            match next_event(&events) {
                ReaderEvent::Failed { kind, .. } => {
                    assert_eq!(kind, FailureKind::OutOfRange, "{start} {looping:?}");
                }
                other => panic!("{start} {looping:?}: {other:?}"),
            }
        }
    }
}

#[test]
fn looping_a_cut_off_file_whole_fails_midway_instead_of_wrapping() {
    if missing_dll() {
        return;
    }
    let tone = specimen("tone.wma");
    let (_dir, link, events) = stream(&tone[..tone.len() / 2], 0, Looping::Whole);
    assert!(matches!(next_event(&events), ReaderEvent::Opened { .. }));
    link.credit(u32::MAX);
    let mut blocks = 0;
    loop {
        match next_event(&events) {
            ReaderEvent::Block { block, .. } => {
                assert!(!block.wraps && !block.last);
                blocks += 1;
                // 失敗が来ないときに、ループを回し続けない。
                assert!(blocks < 200);
            }
            ReaderEvent::Failed { kind, message, .. } => {
                assert_eq!(kind, FailureKind::Read);
                assert!(message.contains("header"), "{message}");
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(blocks > 0);
}
