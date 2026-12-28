//! WMA の読み手のテスト。

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::Arc;

use temp_path_kit::TempPath;
use windows_core::HRESULT;

use super::file_stream::{IStream, file_stream};
use super::{WmaReader, open_with};
use crate::bindings::E_POINTER;
use crate::bindings_wma::{
    E_NOTIMPL, STATSTG, STG_E_INVALIDFUNCTION, STG_E_READFAULT, STGTY_STREAM, STREAM_SEEK,
    STREAM_SEEK_CUR, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use crate::reader::{ChannelLayout, OpenError, SourceInfo};
use crate::types::FailureKind;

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
    let reader = open_bytes(&bytes[..header + 50]).unwrap();
    assert_eq!((reader.origin, reader.position), (0, 0));
    assert!(reader.chunk.is_empty() && !reader.ended);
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
