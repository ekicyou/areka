//! 形式ごとの曲のタグの値のテストと、ID3 のタグを組み立てるテストの道具。

use temp_path_kit::TempPath;

use super::super::symphonia::music_tests::{edit_box, replace_once, specimen};
use super::super::{OpenError, read_tags};
use super::year;
use crate::types::{Artwork, Tags};

const MP3: bool = cfg!(feature = "mp3");
const AAC: bool = cfg!(feature = "aac");

/// ID3v1 のジャンルの番号。
const ROCK: u8 = 17;
const NO_GENRE: u8 = 255;

/// Shift_JIS の「表示のうた」。
const SHIFT_JIS: &[u8] = b"\x95\x5c\x8e\xa6\x82\xcc\x82\xa4\x82\xbd";

/// `tags.*` の検体に入れた、16×16 の PNG。
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\
    \0\0\0\rIHDR\0\0\0\x10\0\0\0\x10\x08\x02\0\0\0\x90\x91h6\
    \0\0\0\x09pHYs\0\0\0\x01\0\0\0\x01\0O%\xc4\xd6\
    \0\0\0\x14IDATx\x9ccd\x20\x11\xb0\x8cj\x18\xd50|5\0\0b\0\0>}z\xd7\x1b\
    \0\0\0\0IEND\xaeB`\x82";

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

/// 文字の枠だけの ID3v2.2 のタグ。中身は ASCII。
fn id3v2_2_text(frames: &[(&[u8; 3], &str)]) -> Vec<u8> {
    let frames: Vec<u8> = frames
        .iter()
        .flat_map(|(name, value)| {
            let size = [0, 0, value.len() as u8 + 1];
            [&name[..], &size, b"\0", value.as_bytes()].concat()
        })
        .collect();
    [&b"ID3\x02\0\0\0\0\0"[..], &[frames.len() as u8], &frames].concat()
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

/// ID3v2 のタグを、MP3 と ADTS では音声の前に、AIFF では `ID3 ` の塊として後ろに付ける。
fn sounds_with(tag: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let mut sounds: Vec<_> = sounds_for_id3v2()
        .map(|(name, sound)| (name, [tag, &sound].concat()))
        .collect();
    if cfg!(feature = "aiff") {
        let mut aiff = specimen("pcm.aiff");
        aiff.extend(b"ID3 ");
        aiff.extend((tag.len() as u32).to_be_bytes());
        aiff.extend(tag);
        aiff.resize(aiff.len().next_multiple_of(2), 0);
        let size = aiff.len() as u32 - 8;
        aiff[4..8].copy_from_slice(&size.to_be_bytes());
        sounds.push(("pcm.aiff", aiff));
    }
    sounds
}

/// 画像の枠（`APIC`）の中身。
fn apic(media_type: &str, usage: u8, data: &[u8]) -> Vec<u8> {
    [b"\0", media_type.as_bytes(), &[0, usage, 0], data].concat()
}

/// `tags.flac` の画像の種類を `usage` に替え、その前に、表紙でない画像 `added` を足す。
fn flac_with_two_pictures(usage: u8) -> Vec<u8> {
    let mut bytes = specimen("tags.flac");
    let picture = |usage| [&[0, 0, 0, usage, 0, 0, 0, 9][..], b"image/png"].concat();
    replace_once(&mut bytes, &picture(0), &picture(usage));
    let added = [&picture(4)[..], &[0; 20], b"\0\0\0\x05added"].concat();
    let block = [&[6, 0, 0, added.len() as u8][..], &added].concat();
    // `fLaC` と `STREAMINFO` の塊の長さ。
    bytes.splice(42..42, block);
    bytes
}

fn artwork(media_type: &str, data: &[u8]) -> Option<Artwork> {
    Some(Artwork {
        media_type: some(media_type),
        data: data.to_vec(),
    })
}

/// 公開の口で読む。壊れたファイルで panic しても、誤りとして返る。
fn read_damaged(bytes: &[u8]) -> Result<Tags, OpenError> {
    let dir = TempPath::new("reader-tags-damaged");
    let path = dir.child("sound.bin");
    std::fs::write(&path, bytes).unwrap();
    crate::read_tags(&path)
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
fn day_and_month_and_free_text_frames_of_id3v2_3_are_not_the_year() {
    let day = (b"TDAT", "3112");
    let dates = (b"TRDA", "1004-1007 June");
    let year = (b"TYER", "2004");
    for (frames, expected) in [
        (&[day, dates, year][..], Some(2004)),
        (&[year, day, dates], Some(2004)),
        (&[day], None),
        (&[dates], None),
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
fn day_and_month_and_free_text_frames_of_id3v2_2_are_not_the_year() {
    let day = (b"TDA", "3112");
    let dates = (b"TRD", "1004-1007 June");
    let year = (b"TYE", "2004");
    for (frames, expected) in [
        (&[day, dates, year][..], Some(2004)),
        (&[day], None),
        (&[dates], None),
    ] {
        for (name, sound) in sounds_for_id3v2() {
            let tags = read(name, &[&id3v2_2_text(frames)[..], &sound].concat());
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
        ("2004\u{fffd}N", None),
    ] {
        assert_eq!(year(date), expected, "{date:?}");
    }
}

#[test]
fn values_in_one_id3v2_4_frame_are_joined_but_title_and_album_take_the_first() {
    let tag = id3v2_text(&[
        (b"TIT2", "曲名\0別名"),
        (b"TPE1", "甲\0 乙 \0\0"),
        (b"TPE1", "丙"),
        (b"TPE2", "組\0団"),
        (b"TALB", "\0盤\0別盤"),
        (b"TCON", "Rock\0J-Pop"),
    ]);
    let expected = Tags {
        title: some("曲名"),
        artist: some("甲; 乙; 丙"),
        album_artist: some("組; 団"),
        album: some("盤"),
        genre: some("Rock; J-Pop"),
        ..Tags::default()
    };
    for (name, sound) in sounds_for_id3v2() {
        assert_eq!(read(name, &[&tag[..], &sound].concat()), expected, "{name}");
    }
}

#[test]
fn two_lines_of_flac_are_joined() {
    if !cfg!(feature = "flac") {
        return;
    }
    let mut bytes = specimen("tags.flac");
    replace_once(&mut bytes, b"genre=Rock", "artist=乙".as_bytes());
    let expected = Tags {
        artist: some("歌手; 乙"),
        genre: None,
        ..seven_items()
    };
    assert_eq!(read_items("two artists", &bytes), expected);
}

#[test]
fn two_values_of_m4a_are_joined_but_title_and_album_take_the_first() {
    if !AAC {
        return;
    }
    let second = "\0\0\0\x13data\0\0\0\x01\0\0\0\0乙".as_bytes();
    for (item, expected) in [
        (b"\xa9nam", seven_items()),
        (b"\xa9alb", seven_items()),
        (
            b"\xa9ART",
            Tags {
                artist: some("歌手; 乙"),
                ..seven_items()
            },
        ),
        (
            b"aART",
            Tags {
                album_artist: some("組; 乙"),
                ..seven_items()
            },
        ),
        (
            b"\xa9gen",
            Tags {
                genre: some("Rock; 乙"),
                ..seven_items()
            },
        ),
    ] {
        let path = [b"moov", b"udta", b"meta", b"ilst", item];
        let bytes = edit_box("tags.m4a", &path, |values| values.extend(second));
        assert_eq!(read_items("two values", &bytes), expected, "{item:x?}");
    }
}

#[test]
fn only_the_garbled_items_of_shift_jis_tags_are_absent() {
    let tag = id3v2(&[
        (b"TIT2", &[b"\0", SHIFT_JIS].concat()),
        (b"TPE1", b"\0Singer"),
        (b"TPE2", &[b"\0Band\0", SHIFT_JIS].concat()),
        (b"TALB", b"\0Disc"),
    ]);
    let expected = Tags {
        artist: some("Singer"),
        album: some("Disc"),
        ..Tags::default()
    };
    for (name, sound) in sounds_for_id3v2() {
        assert_eq!(read(name, &[&tag[..], &sound].concat()), expected, "{name}");
    }
    if MP3 {
        let tag = id3v1([SHIFT_JIS, b"Singer", b"Disc", b""], 0, NO_GENRE);
        let bytes = [specimen("low-rate.mp3"), tag].concat();
        assert_eq!(read("ID3v1", &bytes), expected);
    }
}

#[test]
fn replacement_and_c1_characters_make_an_item_absent() {
    for (value, expected) in [
        ("a\u{fffd}", None),
        ("a\u{80}b", None),
        ("a\u{9f}b", None),
        ("a\u{85}", None),
        ("a\u{a0}b", some("a\u{a0}b")),
        ("±²³", some("±²³")),
    ] {
        let tag = id3v2_text(&[(b"TIT2", value), (b"TPE1", value)]);
        for (name, sound) in sounds_for_id3v2() {
            let tags = read(name, &[&tag[..], &sound].concat());
            assert_eq!(tags.title, expected, "{name}: {value:?}");
            assert_eq!(tags.artist, expected, "{name}: {value:?}");
        }
    }
}

#[test]
fn garbled_item_of_one_block_leaves_the_clean_one_of_the_other() {
    if MP3 {
        let head = id3v2(&[
            (b"TIT2", &[b"\0", SHIFT_JIS].concat()),
            (b"TPE1", "\x03歌手".as_bytes()),
        ]);
        let tail = id3v1([b"Song", SHIFT_JIS, SHIFT_JIS, b""], 0, NO_GENRE);
        let bytes = [head, specimen("low-rate.mp3"), tail].concat();
        let expected = Tags {
            title: some("Song"),
            artist: some("歌手"),
            ..Tags::default()
        };
        assert_eq!(read("ID3v2 and ID3v1", &bytes), expected);
    }
    if cfg!(feature = "aiff") {
        // symphonia は `NAME` の塊を ISO-8859-1 で読むので、検体のままでは `NAME` の側が化ける。
        let mut bytes = specimen("tags.aiff");
        for (head, title) in [
            (&b"NAME\0\0\0\x06"[..], &b"Song  "[..]),
            (b"TIT2\0\0\0\x08\0\0\x03", &SHIFT_JIS[..6]),
        ] {
            let from = [head, "曲名".as_bytes()].concat();
            replace_once(&mut bytes, &from, &[head, title].concat());
        }
        let expected = Tags {
            title: some("Song"),
            ..seven_items()
        };
        assert_eq!(read_items("tags.aiff", &bytes), expected);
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

#[test]
fn every_specimen_with_a_picture_gives_its_bytes_and_media_type() {
    for (enabled, name) in [
        (cfg!(feature = "flac"), "tags.flac"),
        (cfg!(feature = "vorbis"), "tags.ogg"),
        (AAC, "tags.m4a"),
    ] {
        if enabled {
            let tags = read(name, &specimen(name));
            assert_eq!(tags.artwork, artwork("image/png", PNG), "{name}");
        }
    }
}

#[test]
fn picture_of_id3v2_is_read_in_mp3_adts_and_aiff() {
    for (content, expected) in [
        (apic("image/png", 3, PNG), artwork("image/png", PNG)),
        (
            apic("image/webp", 3, b"webp"),
            artwork("image/webp", b"webp"),
        ),
        (
            apic("", 3, b"unknown"),
            Some(Artwork {
                media_type: None,
                data: b"unknown".to_vec(),
            }),
        ),
        (apic("image/png", 3, b""), None),
        (apic("-->", 3, b"http://example.com/cover.png"), None),
    ] {
        let tag = id3v2(&[(b"TIT2", "\x03曲名".as_bytes()), (b"APIC", &content)]);
        for (name, bytes) in sounds_with(&tag) {
            let tags = read(name, &bytes);
            assert_eq!(tags.title, some("曲名"), "{name}");
            assert_eq!(tags.artwork, expected, "{name}");
        }
    }
}

#[test]
fn front_cover_is_chosen_and_otherwise_the_first_picture() {
    for (usages, expected) in [
        ([4, 3, 0], b"1"),
        ([3, 4, 0], b"0"),
        ([4, 0, 6], b"0"),
        ([4, 3, 3], b"1"),
    ] {
        let pictures: Vec<_> = usages
            .iter()
            .zip([b"0", b"1", b"2"])
            .map(|(&usage, data)| apic("image/webp", usage, data))
            .collect();
        let frames: Vec<_> = pictures.iter().map(|data| (b"APIC", &data[..])).collect();
        for (name, bytes) in sounds_with(&id3v2(&frames)) {
            let tags = read(name, &bytes);
            let expected = artwork("image/webp", expected);
            assert_eq!(tags.artwork, expected, "{name}: {usages:?}");
        }
    }
    if cfg!(feature = "flac") {
        for (usage, expected) in [(3, PNG), (0, &b"added"[..])] {
            let tags = read("FLAC", &flac_with_two_pictures(usage));
            assert_eq!(tags.artwork, artwork("image/png", expected), "{usage}");
        }
    }
    if AAC {
        let second = b"\0\0\0\x15data\0\0\0\x0e\0\0\0\0added";
        let path = [b"moov", b"udta", b"meta", b"ilst", b"covr"];
        let bytes = edit_box("tags.m4a", &path, |values| values.extend(second));
        assert_eq!(read("M4A", &bytes).artwork, artwork("image/png", PNG));
    }
}

#[test]
fn front_cover_of_any_block_wins_and_the_later_block_wins_among_equals() {
    if !MP3 {
        return;
    }
    for (first, second, expected) in [(3, 4, b"0"), (4, 3, b"1"), (3, 3, b"1"), (4, 0, b"1")] {
        let block = |usage, data| id3v2(&[(b"APIC", &apic("image/webp", usage, data))]);
        let bytes = [
            block(first, b"0"),
            block(second, b"1"),
            specimen("low-rate.mp3"),
        ]
        .concat();
        let tags = read("two blocks", &bytes);
        let expected = artwork("image/webp", expected);
        assert_eq!(tags.artwork, expected, "{first}, {second}");
    }
}

#[test]
fn file_cut_inside_its_tag_is_an_error() {
    let tag = id3v2(&[
        (b"TIT2", "\x03曲名".as_bytes()),
        (b"APIC", &apic("image/png", 3, PNG)),
    ]);
    // どの検体も、画像の途中で切る。
    let mut files: Vec<_> = sounds_with(&tag)
        .into_iter()
        .map(|(name, bytes)| (true, name, bytes))
        .collect();
    files.extend([
        (cfg!(feature = "flac"), "tags.flac", specimen("tags.flac")),
        (AAC, "tags.m4a", specimen("tags.m4a")),
    ]);
    for (enabled, name, bytes) in files {
        let end = bytes.windows(4).position(|part| part == b"IDAT").unwrap();
        if enabled {
            assert!(read_damaged(&bytes[..end]).is_err(), "{name}");
        }
    }
    if cfg!(feature = "vorbis") {
        assert!(read_damaged(&specimen("tags.ogg")[..0x180]).is_err());
    }
}

#[test]
fn frame_with_a_broken_length_leaves_the_items_before_it() {
    let tag = id3v2_text(&[(b"TIT2", "曲名"), (b"TPE1", "歌手"), (b"TALB", "盤")]);
    let title = Tags {
        title: some("曲名"),
        ..Tags::default()
    };
    // 短い長さ・枠の残りを超える長さ・書ける最大の長さ。
    for size in [[0, 0, 0, 3], [0, 0, 0, 0x7f], [0x7f; 4]] {
        let mut tag = tag.clone();
        let from = [b"TPE1\0\0\0\x07\0\0", "\x03歌手".as_bytes()].concat();
        let to = [b"TPE1", &size[..], b"\0\0", "\x03歌手".as_bytes()].concat();
        replace_once(&mut tag, &from, &to);
        for (name, bytes) in sounds_with(&tag) {
            assert_eq!(read_damaged(&bytes).unwrap(), title, "{name}: {size:?}");
        }
    }
    if AAC {
        let mut bytes = specimen("tags.m4a");
        replace_once(&mut bytes, b"\0\0\0\x1e\xa9ART", b"\x7f\0\0\x1e\xa9ART");
        assert_eq!(read_damaged(&bytes).unwrap(), title);

        let mut bytes = specimen("tags.m4a");
        replace_once(&mut bytes, b"\0\0\0\x72data", b"\x7f\0\0\x72data");
        assert_eq!(read_damaged(&bytes).unwrap(), seven_items());
    }
}

#[test]
fn flac_with_a_broken_length_in_its_tags_is_an_error() {
    if !cfg!(feature = "flac") {
        return;
    }
    for (from, to) in [
        (&b"\x0d\0\0\0artist="[..], &b"\xff\xff\xff\x7fartist="[..]),
        (b"\0\0\0\x62\x89PNG", b"\x7f\xff\xff\xff\x89PNG"),
    ] {
        let mut bytes = specimen("tags.flac");
        replace_once(&mut bytes, from, to);
        assert!(read_damaged(&bytes).is_err(), "{to:x?}");
    }
}
