//! 公開の `read_tags` のテスト。

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use log_capture_kit::capture;
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::types::FailureKind;

const M4A: bool = cfg!(any(feature = "aac", feature = "alac"));

fn specimen(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/specimens");
    fs::read(folder.join(name)).unwrap()
}

/// 写したファイルのタグを読む。成功でも失敗でも、戻った時点でファイルを閉じていることを確かめる。
#[track_caller]
fn read_copy(bytes: &[u8]) -> Result<Tags, OpenError> {
    let dir = TempPath::new("read-tags");
    let path = dir.child("sound.bin");
    fs::write(&path, bytes).unwrap();
    let result = read_tags(&path);
    OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .expect("nobody keeps the file open");
    fs::remove_file(&path).unwrap();
    result
}

#[test]
fn files_without_tags_have_no_items_and_disabled_formats_name_their_feature() {
    for (enabled, name, feature) in [
        (cfg!(feature = "wav"), "pcm.wav", "wav"),
        (cfg!(feature = "vorbis"), "loop.ogg", "vorbis"),
        (cfg!(feature = "flac"), "loop.flac", "flac"),
        (cfg!(feature = "mp3"), "low-rate.mp3", "mp3"),
        (cfg!(feature = "wma"), "tone.wma", "wma"),
        (cfg!(feature = "aac"), "fragments.m4a", "aac"),
        (cfg!(feature = "aac"), "tone.aac", "aac"),
        (cfg!(feature = "alac"), "alac.m4a", "alac"),
        (cfg!(feature = "aiff"), "pcm.aiff", "aiff"),
    ] {
        let result = read_copy(&specimen(name));
        if enabled {
            assert_eq!(result.unwrap(), Tags::default(), "{name}");
            continue;
        }
        let error = result.expect_err(name);
        assert_eq!(error.kind, FailureKind::Unsupported, "{name}");
        assert!(
            error.message.contains(feature) && error.message.contains("disabled"),
            "{name}: {error}"
        );
    }
}

#[test]
fn missing_file_fails_to_open_without_a_log() {
    let dir = TempPath::new("read-tags-missing");
    let (result, logs) = capture(|| read_tags(dir.child("none.m4a")));
    assert_eq!(result.unwrap_err().kind, FailureKind::Open);
    assert!(logs.is_empty(), "{logs:?}");
}

#[test]
fn unplayable_files_are_refused() {
    let mut drm = specimen("tone.m4a");
    let codec = drm.windows(4).rposition(|kind| kind == b"mp4a").unwrap();
    drm[codec..codec + 4].copy_from_slice(b"drms");
    for (enabled, bytes, reason) in [
        (M4A, &drm[..], "DRM"),
        (cfg!(feature = "wav"), b"RIFF\x24\0\0\0WAVEfmt ", ""),
        (true, b"MThd\0\0\0\x06", "unknown"),
    ] {
        if !enabled {
            continue;
        }
        let error = read_copy(bytes).expect_err(reason);
        assert_eq!(error.kind, FailureKind::Unsupported, "{error}");
        assert!(error.message.contains(reason), "{error}");
    }
}

#[cfg(feature = "wma")]
#[test]
fn wma_is_decided_by_its_head_alone() {
    let head = &specimen("tone.wma")[..16];
    assert_eq!(read_copy(head).unwrap(), Tags::default());
}

#[test]
fn panic_becomes_one_failure_and_one_log_line() {
    let (result, logs) = capture(|| {
        read_with(Path::new("broken.m4a"), |_| {
            panic!("broken {}", "header");
        })
    });
    let error = result.unwrap_err();
    assert_eq!(error.kind, FailureKind::Read);
    assert!(error.message.contains("broken header"), "{error}");
    let [log] = &logs[..] else {
        panic!("{logs:?}");
    };
    assert_eq!(log.level, Level::ERROR);
    assert_eq!(log.field_str("error"), Some("broken header"));
    assert!(log.field("path").unwrap().contains("broken.m4a"));
}
