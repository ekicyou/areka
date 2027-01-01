//! symphonia が渡したタグから、曲のタグを作る。

use std::slice;

use ::symphonia::core::meta::{Metadata, RawValue, StandardTag, StandardVisualKey, Tag, Visual};

use crate::types::{Artwork, Tags};

/// タグの塊は、末尾の ID3v1、頭の側のタグの順に並ぶ。項目ごとに、後の塊を優先する。
/// 画像は、どの塊に在っても表紙を優先する。
pub(super) fn collect(mut metadata: Metadata<'_>) -> Tags {
    let mut tags = Tags::default();
    let mut has_front_cover = false;
    loop {
        if let Some(revision) = metadata.current() {
            overwrite(&mut tags, &revision.media.tags);
            if let Some(picture) = picture(&revision.media.visuals)
                && (is_front_cover(picture) || !has_front_cover)
            {
                has_front_cover = is_front_cover(picture);
                tags.artwork = Some(Artwork {
                    media_type: picture.media_type.clone(),
                    data: picture.data.to_vec(),
                });
            }
        }
        if metadata.pop().is_none() {
            return tags;
        }
    }
}

/// 1 つの塊の表紙。無ければ最初の画像。
fn picture(pictures: &[Visual]) -> Option<&Visual> {
    // 種類が `-->` の画像の中身は、画像でなく URL である。
    let mut usable = pictures
        .iter()
        .filter(|picture| !picture.data.is_empty() && picture.media_type.as_deref() != Some("-->"));
    let first = usable.clone().next();
    usable.find(|picture| is_front_cover(picture)).or(first)
}

fn is_front_cover(picture: &Visual) -> bool {
    picture.usage == Some(StandardVisualKey::FrontCover)
}

/// 1 つの塊に在る項目だけを書き換える。
fn overwrite(tags: &mut Tags, source: &[Tag]) {
    // symphonia は、値が複数在る ID3v2 の枠に、標準の名前を付けない。
    macro_rules! values {
        ($name:ident, $frame:literal) => {
            source
                .iter()
                .flat_map(|tag| match (&tag.std, &tag.raw.value) {
                    (Some(StandardTag::$name(value)), _) => slice::from_ref(&**value),
                    (None, RawValue::StringList(values)) if tag.raw.key == $frame => values,
                    _ => &[],
                })
                .map(|value| value.trim_matches(|c: char| c.is_whitespace() && !is_garbled(c)))
                .filter(|value| !value.is_empty())
        };
    }
    let track = source.iter().find_map(|tag| match tag.std {
        // 番号の無い ID3v1 は 0 になる。
        Some(StandardTag::TrackNumber(number)) => Some(number).filter(|&number| number > 0),
        _ => None,
    });

    tags.title = clean(values!(TrackTitle, "TIT2").take(1)).or(tags.title.take());
    tags.artist = clean(values!(Artist, "TPE1")).or(tags.artist.take());
    tags.album_artist = clean(values!(AlbumArtist, "TPE2")).or(tags.album_artist.take());
    tags.album = clean(values!(Album, "TALB").take(1)).or(tags.album.take());
    tags.genre = clean(values!(Genre, "TCON")).or(tags.genre.take());
    tags.year = source.iter().find_map(tag_year).or(tags.year);
    tags.track = track.or(tags.track);
}

/// 値を全部つなぐ。文字化けした値が 1 つでも在れば「無い」にする。
fn clean<'a>(values: impl Iterator<Item = &'a str>) -> Option<String> {
    let joined = values.collect::<Vec<_>>().join("; ");
    (!joined.is_empty() && !joined.contains(is_garbled)).then_some(joined)
}

/// 文字コードの違うタグを読んだときに現れる文字。
fn is_garbled(c: char) -> bool {
    matches!(c, '\u{80}'..='\u{9f}' | '\u{fffd}')
}

fn tag_year(tag: &Tag) -> Option<u16> {
    // ID3v2.3 までの、日と月だけの 4 桁の枠と、自由な文の枠。symphonia は録音の日付として渡す。
    if matches!(tag.raw.key.as_str(), "TDAT" | "TDA" | "TRDA" | "TRD") {
        return None;
    }
    match tag.std.as_ref()? {
        StandardTag::RecordingYear(value) | StandardTag::ReleaseYear(value) => {
            year(&value.to_string())
        }
        // symphonia は、ID3v2.4 の発売の日付（`TDRL`）を `ReleaseTime` で渡す。
        StandardTag::RecordingDate(value)
        | StandardTag::ReleaseDate(value)
        | StandardTag::ReleaseTime(value) => year(value),
        _ => None,
    }
}

/// 先頭の 4 桁の西暦。
fn year(date: &str) -> Option<u16> {
    if date.contains(is_garbled) {
        return None;
    }
    let year = date.trim().get(..4)?.parse().ok()?;
    (1_000..=9_999).contains(&year).then_some(year)
}

#[cfg(test)]
#[path = "tags_tests.rs"]
mod tests;
