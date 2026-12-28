//! 形式の見分けのテスト。

use temp_path_kit::TempPath;

use super::*;

const WAV: &[u8] = b"RIFF\x24\0\0\0WAVEfmt ";
const OGG: &[u8] = b"OggS\0\x02\0\0\0\0\0\0\0\0\0\0";
const FLAC: &[u8] = b"fLaC\0\0\0\x22\x10\0\x10\0\0\0\0\0";
const MP3_WITH_TAG: &[u8] = b"ID3\x04\0\0\0\0\0\0\0\0\0\0\0\0";
const MP3_FRAME: &[u8] = b"\xff\xfb\x90\x64\0\0\0\0\0\0\0\0\0\0\0\0";
/// ASF（WMA の入れ物）の頭の GUID。
const WMA: &[u8] = b"\x30\x26\xb2\x75\x8e\x66\xcf\x11\xa6\xd9\0\xaa\0\x62\xce\x6c";

fn open_bytes(bytes: &[u8]) -> OpenError {
    let dir = TempPath::new("reader-head");
    let path = dir.child("sound.bin");
    std::fs::write(&path, bytes).unwrap();
    open_err(&path)
}

fn open_err(path: &Path) -> OpenError {
    match open(path) {
        Ok(_) => panic!("opened"),
        Err(error) => error,
    }
}

/// 1 チャンネルの中の `hz` の波の、0 番のフレームで位相 0 の成分と、それと 1/4 周期ずれた成分。
#[cfg(any(
    feature = "wav",
    feature = "vorbis",
    feature = "flac",
    feature = "mp3",
    feature = "wma"
))]
pub(super) fn tone_levels(samples: &[f32], channel: usize, rate: u32, hz: f32) -> (f32, f32) {
    use std::f32::consts::TAU;

    let one: Vec<f32> = samples.iter().copied().skip(channel).step_by(2).collect();
    let (sine, cosine) = one
        .iter()
        .enumerate()
        .fold((0.0, 0.0), |(sine, cosine), (i, sample)| {
            let phase = TAU * hz * i as f32 / rate as f32;
            (sine + sample * phase.sin(), cosine + sample * phase.cos())
        });
    let scale = 2.0 / one.len() as f32;
    (sine * scale, cosine * scale)
}

#[test]
fn heads_select_the_format() {
    for (head, feature) in [
        (WAV, "wav"),
        (OGG, "vorbis"),
        (FLAC, "flac"),
        (MP3_WITH_TAG, "mp3"),
        (MP3_FRAME, "mp3"),
        (b"\xff\xf3\x40\xc0", "mp3"),
        (b"\xff\xe3\x40\xc0", "mp3"),
        (WMA, "wma"),
    ] {
        assert_eq!(
            detect(head).map(|(name, _)| name),
            Some(feature),
            "{head:x?}"
        );
    }
}

#[test]
fn unknown_heads_are_unsupported() {
    let unknown: [&[u8]; 11] = [
        b"MThd\0\0\0\x06\0\x01\0\x02\x01\xe0MT",
        b"\0\0\0\x20ftypM4A \0\0\0\0",
        b"RIFF\x24\0\0\0AVI LIST",
        // AAC（ADTS）と MPEG の Layer II・使えないビットレート・周波数・版。
        b"\xff\xf1\x50\x80\0\x1f\xfc\0\0\0\0\0\0\0\0\0",
        b"\xff\xfd\x90\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"\xff\xfb\xf0\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"\xff\xfb\x9c\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"\xff\xeb\x90\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"RIFF",
        b"\xff",
        b"",
    ];
    for head in unknown {
        let error = open_bytes(head);
        assert_eq!(error.kind, FailureKind::Unsupported, "{head:x?}");
        assert!(error.message.contains("unknown"), "{}", error.message);
    }
}

#[test]
fn missing_file_and_folder_fail_to_open() {
    let dir = TempPath::new("reader-missing");
    assert_eq!(open_err(&dir.child("none.wav")).kind, FailureKind::Open);
    assert_eq!(open_err(dir.path()).kind, FailureKind::Open);
}

#[cfg(not(all(
    feature = "wav",
    feature = "vorbis",
    feature = "flac",
    feature = "mp3",
    feature = "wma"
)))]
#[test]
fn disabled_format_names_its_feature() {
    for (enabled, head, feature) in [
        (cfg!(feature = "wav"), WAV, "`wav`"),
        (cfg!(feature = "vorbis"), OGG, "`vorbis`"),
        (cfg!(feature = "flac"), FLAC, "`flac`"),
        (cfg!(feature = "mp3"), MP3_FRAME, "`mp3`"),
        (cfg!(feature = "wma"), WMA, "`wma`"),
    ] {
        if enabled {
            continue;
        }
        let error = open_bytes(head);
        assert_eq!(error.kind, FailureKind::Unsupported);
        assert!(
            error.message.contains(feature) && error.message.contains("disabled"),
            "{}",
            error.message
        );
    }
}
