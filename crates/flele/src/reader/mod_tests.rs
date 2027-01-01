//! 形式の見分けのテスト。

use std::io::Cursor;

use temp_path_kit::TempPath;

use super::*;

const WAV: &[u8] = b"RIFF\x24\0\0\0WAVEfmt ";
const OGG: &[u8] = b"OggS\0\x02\0\0\0\0\0\0\0\0\0\0";
const FLAC: &[u8] = b"fLaC\0\0\0\x22\x10\0\x10\0\0\0\0\0";
const MP3_WITH_TAG: &[u8] = b"ID3\x04\0\0\0\0\0\0\0\0\0\0\0\0";
const MP3_FRAME: &[u8] = b"\xff\xfb\x90\x64\0\0\0\0\0\0\0\0\0\0\0\0";
/// ASF（WMA の入れ物）の頭の GUID。
const WMA: &[u8] = b"\x30\x26\xb2\x75\x8e\x66\xcf\x11\xa6\xd9\0\xaa\0\x62\xce\x6c";
const M4A: &[u8] = b"\0\0\0\x20ftypM4A \0\0\0\0";
const ADTS: &[u8] = b"\xff\xf1\x50\x80\0\x1f\xfc\0\0\0\0\0\0\0\0\0";
const AIFF: &[u8] = b"FORM\0\0\x1f\x6eAIFFCOMM";
const AIFC: &[u8] = b"FORM\0\0\x06\x80AIFCFVER";

fn open_bytes(bytes: &[u8]) -> Result<SourceInfo, OpenError> {
    let dir = TempPath::new("reader-head");
    let path = dir.child("sound.bin");
    std::fs::write(&path, bytes).unwrap();
    open(&path).map(|reader| reader.info().clone())
}

fn specimen(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/specimens");
    std::fs::read(folder.join(name)).unwrap()
}

/// 中身が 200 バイトの詰め物だけの ID3v2 のタグを、前に付ける。
fn with_id3v2(version: u8, flags: u8, footer: &[u8], sound: &[u8]) -> Vec<u8> {
    let header = [b'I', b'D', b'3', version, 0, flags, 0, 0, 1, 72];
    [&header, &[0; 200][..], footer, sound].concat()
}

fn feature_of(bytes: &[u8]) -> Option<&'static str> {
    let head = format_head(&mut Cursor::new(bytes)).unwrap();
    detect(&head).map(|(feature, _)| feature)
}

fn open_err(path: &Path) -> OpenError {
    match open(path) {
        Ok(_) => panic!("opened"),
        Err(error) => error,
    }
}

/// 1 チャンネルの中の `hz` の波の、0 番のフレームで位相 0 の成分と、それと 1/4 周期ずれた成分。
#[cfg(any(feature = "symphonia", feature = "wma"))]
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
        (M4A, "aac, alac"),
        (b"\0\0\0\x1cftypisom\0\0\x02\0", "aac, alac"),
        (ADTS, "aac"),
        (b"\xff\xf0\x50\x80", "aac"),
        (b"\xff\xf8\x50\x80", "aac"),
        (b"\xff\xf9\x50\x80", "aac"),
        (AIFF, "aiff"),
        (AIFC, "aiff"),
    ] {
        assert_eq!(feature_of(head), Some(feature), "{head:x?}");
    }
}

#[test]
fn adts_behind_an_id3v2_tag_is_aac_and_anything_else_is_mp3() {
    let footer = b"3DI\x04\0\x10\0\0\x01\x48";
    for (tagged, feature) in [
        (with_id3v2(4, 0, b"", ADTS), "aac"),
        (with_id3v2(3, 0, b"", ADTS), "aac"),
        (with_id3v2(4, 0x10, footer, ADTS), "aac"),
        // フッターの印は 2.4 にだけ在る。
        (with_id3v2(3, 0x10, b"", ADTS), "aac"),
        (with_id3v2(4, 0, b"", MP3_FRAME), "mp3"),
        (with_id3v2(4, 0, b"\0\0", ADTS), "mp3"),
        (with_id3v2(4, 0, b"", FLAC), "mp3"),
        (with_id3v2(4, 0, b"", b"\xff"), "mp3"),
        (with_id3v2(4, 0, b"", b""), "mp3"),
        (b"ID3".to_vec(), "mp3"),
        (b"ID3\x04\0\0\0\0\0".to_vec(), "mp3"),
        (b"ID3\x04\0\x10\x7f\x7f\x7f\x7f\xff\xf1".to_vec(), "mp3"),
        (b"ID3\x04\0\x10\xff\xff\xff\xff\xff\xf1".to_vec(), "mp3"),
    ] {
        assert_eq!(feature_of(&tagged), Some(feature), "{tagged:x?}");
    }
}

#[test]
fn added_formats_open_by_content() {
    let adts = specimen("tone.aac");
    for (enabled, bytes, rate) in [
        (cfg!(feature = "aac"), specimen("tone.m4a"), 44_100),
        (cfg!(feature = "aac"), with_id3v2(4, 0, b"", &adts), 44_100),
        (cfg!(feature = "aac"), adts, 44_100),
        (cfg!(feature = "alac"), specimen("alac.m4a"), 8_000),
        (cfg!(feature = "aiff"), specimen("pcm.aiff"), 8_000),
        (cfg!(feature = "aiff"), specimen("mulaw.aifc"), 8_000),
        (cfg!(feature = "aiff"), specimen("alaw.aifc"), 8_000),
    ] {
        if enabled {
            assert_eq!(open_bytes(&bytes).unwrap().sample_rate, rate);
        }
    }
}

#[test]
fn unknown_heads_are_unsupported() {
    let unknown: [&[u8]; 12] = [
        b"MThd\0\0\0\x06\0\x01\0\x02\x01\xe0MT",
        b"caff\0\x01\0\0desc\0\0\0\0",
        b"\x1a\x45\xdf\xa3\x01\0\0\0\0\0\0\x1f\x42\x86\x81\x01",
        b"FORM\0\0\x10\08SVXVHDR",
        b"RIFF\x24\0\0\0AVI LIST",
        // MPEG の Layer II・使えないビットレート・周波数・版。
        b"\xff\xfd\x90\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"\xff\xfb\xf0\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"\xff\xfb\x9c\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"\xff\xeb\x90\x64\0\0\0\0\0\0\0\0\0\0\0\0",
        b"RIFF",
        b"\xff",
        b"",
    ];
    for head in unknown {
        let error = open_bytes(head).unwrap_err();
        assert_eq!(error.kind, FailureKind::Unsupported, "{head:x?}");
        assert!(error.message.contains("unknown"), "{}", error.message);
    }
}

#[test]
fn opus_is_unsupported() {
    let error = open_bytes(&specimen("opus.ogg")).unwrap_err();
    assert_eq!(error.kind, FailureKind::Unsupported);
}

#[test]
fn missing_file_and_folder_fail_to_open() {
    let dir = TempPath::new("reader-missing");
    for name in ["none.wav", "none.m4a", "none.aac", "none.aiff"] {
        assert_eq!(open_err(&dir.child(name)).kind, FailureKind::Open);
    }
    assert_eq!(open_err(dir.path()).kind, FailureKind::Open);
}

#[cfg(not(all(
    feature = "wav",
    feature = "vorbis",
    feature = "flac",
    feature = "mp3",
    feature = "wma",
    feature = "aac",
    feature = "alac",
    feature = "aiff"
)))]
#[test]
fn disabled_format_names_its_feature() {
    let tagged_adts = with_id3v2(4, 0, b"", ADTS);
    for (enabled, head, feature) in [
        (cfg!(feature = "wav"), WAV, "`wav`"),
        (cfg!(feature = "vorbis"), OGG, "`vorbis`"),
        (cfg!(feature = "flac"), FLAC, "`flac`"),
        (cfg!(feature = "mp3"), MP3_FRAME, "`mp3`"),
        (cfg!(feature = "mp3"), MP3_WITH_TAG, "`mp3`"),
        (cfg!(feature = "wma"), WMA, "`wma`"),
        (
            cfg!(any(feature = "aac", feature = "alac")),
            M4A,
            "`aac, alac`",
        ),
        (cfg!(feature = "aac"), ADTS, "`aac`"),
        (cfg!(feature = "aac"), &tagged_adts, "`aac`"),
        (cfg!(feature = "aiff"), AIFF, "`aiff`"),
        (cfg!(feature = "aiff"), AIFC, "`aiff`"),
    ] {
        if enabled {
            continue;
        }
        let error = open_bytes(head).unwrap_err();
        assert_eq!(error.kind, FailureKind::Unsupported);
        assert!(
            error.message.contains(feature) && error.message.contains("disabled"),
            "{}",
            error.message
        );
    }
}
