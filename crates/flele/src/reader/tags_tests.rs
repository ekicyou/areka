//! 形式ごとの曲のタグの値のテストと、ID3 のタグを組み立てるテストの道具。

use temp_path_kit::TempPath;

use super::super::read_tags;
use super::super::symphonia::music_tests::specimen;
use super::year;
use crate::types::Tags;

const MP3: bool = cfg!(feature = "mp3");
const AAC: bool = cfg!(feature = "aac");

/// ID3v1 のジャンルの番号。
const ROCK: u8 = 17;
const NO_GENRE: u8 = 255;

/// 1 つの ID3v2.4 のタグ。`frames` は、枠の名前と中身。
fn id3v2(frames: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    fn size(content: &[u8]) -> [u8; 4] {
        [21, 14, 7, 0].map(|shift| (content.len() >> shift) as u8 & 0x7f)
    }
    let frames: Vec<u8> = frames
        .iter()
        .flat_map(|(name, content)| [&name[..], &size(content), &[0; 2], content].concat())
        .collect();
    [&b"ID3\x04\0\0"[..], &size(&frames), &frames].concat()
}

/// 文字の枠だけの ID3v2.4 のタグ。文字コードは UTF-8。
fn id3v2_text(frames: &[(&[u8; 4], &str)]) -> Vec<u8> {
    let frames: Vec<_> = frames
        .iter()
        .map(|(name, value)| (*name, [b"\x03", value.as_bytes()].concat()))
        .collect();
    let frames: Vec<_> = frames
        .iter()
        .map(|(name, content)| (*name, &content[..]))
        .collect();
    id3v2(&frames)
}

/// ファイルの末尾に付ける ID3v1 のタグ。`texts` は、題名・歌手・アルバム・年。
fn id3v1(texts: [&[u8]; 4], track: u8, genre: u8) -> Vec<u8> {
    let mut tag = b"TAG".to_vec();
    for (text, end) in texts.into_iter().zip([33, 63, 93, 97]) {
        tag.extend(text);
        assert!(tag.len() <= end);
        tag.resize(end, 0);
    }
    tag.resize(126, 0);
    tag.extend([track, genre]);
    tag
}

fn read(name: &str, bytes: &[u8]) -> Tags {
    let dir = TempPath::new("reader-tags");
    let path = dir.child("sound.bin");
    std::fs::write(&path, bytes).unwrap();
    read_tags(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// 画像を除いた 7 項目。
fn read_items(name: &str, bytes: &[u8]) -> Tags {
    Tags {
        artwork: None,
        ..read(name, bytes)
    }
}

/// 前に ID3v2 のタグを付けられる、タグの無い音声。
fn sounds_for_id3v2() -> impl Iterator<Item = (&'static str, Vec<u8>)> {
    [(MP3, "low-rate.mp3"), (AAC, "tone.aac")]
        .into_iter()
        .filter(|(enabled, _)| *enabled)
        .map(|(_, name)| (name, specimen(name)))
}

fn some(text: &str) -> Option<String> {
    Some(text.into())
}

/// `tags.*` の検体に書いた 7 項目。
fn seven_items() -> Tags {
    Tags {
        title: some("曲名"),
        artist: some("歌手"),
        album_artist: some("組"),
        album: some("盤"),
        genre: some("Rock"),
        year: Some(2004),
        track: Some(3),
        artwork: None,
    }
}

#[test]
fn every_tagged_specimen_gives_the_seven_items() {
    for (enabled, name) in [
        (cfg!(feature = "flac"), "tags.flac"),
        (cfg!(feature = "vorbis"), "tags.ogg"),
        (AAC, "tags.m4a"),
        (cfg!(feature = "aiff"), "tags.aiff"),
    ] {
        if enabled {
            assert_eq!(read_items(name, &specimen(name)), seven_items(), "{name}");
        }
    }
}

#[test]
fn id3v2_before_mp3_and_adts_gives_the_seven_items() {
    let tag = id3v2_text(&[
        (b"TIT2", "曲名"),
        (b"TPE1", "歌手"),
        (b"TPE2", "組"),
        (b"TALB", "盤"),
        (b"TCON", "Rock"),
        (b"TDRC", "2004-05-06"),
        (b"TRCK", "3/12"),
    ]);
    for (name, sound) in sounds_for_id3v2() {
        assert_eq!(
            read_items(name, &[&tag[..], &sound].concat()),
            seven_items(),
            "{name}"
        );
    }
}

#[test]
fn id3v1_alone_gives_everything_but_the_album_artist() {
    if !MP3 {
        return;
    }
    let texts: [&[u8]; 4] = [b"Song", b"Singer", b"Disc", b"2004"];
    for (number, track) in [(3, Some(3)), (0, None)] {
        let bytes = [specimen("low-rate.mp3"), id3v1(texts, number, ROCK)].concat();
        let expected = Tags {
            title: some("Song"),
            artist: some("Singer"),
            album: some("Disc"),
            genre: some("Rock"),
            year: Some(2004),
            track,
            ..Tags::default()
        };
        assert_eq!(read("ID3v1", &bytes), expected);
    }
}

#[test]
fn id3v2_wins_over_id3v1_item_by_item() {
    if !MP3 {
        return;
    }
    let head = id3v2_text(&[
        (b"TIT2", "曲名"),
        (b"TPE1", " "),
        (b"TDRC", "unknown"),
        (b"TRCK", "5"),
    ]);
    let tail = id3v1([b"Song", b"Singer", b"Disc", b"2004"], 3, NO_GENRE);
    let bytes = [head, specimen("low-rate.mp3"), tail].concat();
    let expected = Tags {
        title: some("曲名"),
        artist: some("Singer"),
        album: some("Disc"),
        year: Some(2004),
        track: Some(5),
        ..Tags::default()
    };
    assert_eq!(read("ID3v2 and ID3v1", &bytes), expected);
}

#[test]
fn values_are_trimmed_and_unusable_ones_are_absent() {
    let tag = id3v2_text(&[
        (b"TIT2", " 曲名\t"),
        (b"TPE1", ""),
        (b"TPE2", "  "),
        (b"TDRC", "平成16年"),
        (b"TRCK", "0/12"),
    ]);
    let expected = Tags {
        title: some("曲名"),
        ..Tags::default()
    };
    for (name, sound) in sounds_for_id3v2() {
        assert_eq!(read(name, &[&tag[..], &sound].concat()), expected, "{name}");
    }
}

#[test]
fn day_and_month_frame_of_id3v2_3_is_not_the_year() {
    let day = (b"TDAT", "3112");
    let year = (b"TYER", "2004");
    for (frames, expected) in [
        (&[day, year][..], Some(2004)),
        (&[year, day], Some(2004)),
        (&[day], None),
    ] {
        // 127 バイト以下の枠の長さの書き方は、2.3 と 2.4 で同じである。
        let mut tag = id3v2_text(frames);
        tag[3] = 3;
        for (name, sound) in sounds_for_id3v2() {
            let tags = read(name, &[&tag[..], &sound].concat());
            assert_eq!(tags.year, expected, "{name}: {frames:?}");
        }
    }
}

#[test]
fn release_time_of_id3v2_4_gives_the_year() {
    let tag = id3v2_text(&[(b"TDRL", "2004-05-06")]);
    for (name, sound) in sounds_for_id3v2() {
        let tags = read(name, &[&tag[..], &sound].concat());
        assert_eq!(tags.year, Some(2004), "{name}");
    }
}

#[test]
fn year_is_the_first_four_digits() {
    for (date, expected) in [
        ("2004", Some(2004)),
        ("2004-05-06", Some(2004)),
        ("20040506", Some(2004)),
        ("1000", Some(1000)),
        ("9999", Some(9999)),
        ("0999", None),
        ("+200", None),
        ("+2004", None),
        ("204", None),
        ("", None),
        ("May 2004", None),
        ("２００４", None),
        ("200年", None),
    ] {
        assert_eq!(year(date), expected, "{date:?}");
    }
}

#[test]
fn untagged_files_and_wav_and_wma_have_no_items() {
    let id3v1 = id3v1([b"Song", b"Singer", b"Disc", b"2004"], 3, ROCK);
    let wav_with_id3v1 = [specimen("pcm.wav"), id3v1].concat();
    for (enabled, name, bytes) in [
        (cfg!(feature = "wav"), "pcm.wav", specimen("pcm.wav")),
        (cfg!(feature = "wav"), "pcm.wav + ID3v1", wav_with_id3v1),
        (cfg!(feature = "wma"), "tone.wma", specimen("tone.wma")),
        (AAC, "tone.aac", specimen("tone.aac")),
        (MP3, "low-rate.mp3", specimen("low-rate.mp3")),
        (cfg!(feature = "aiff"), "pcm.aiff", specimen("pcm.aiff")),
    ] {
        if enabled {
            assert_eq!(read(name, &bytes), Tags::default(), "{name}");
        }
    }
}
