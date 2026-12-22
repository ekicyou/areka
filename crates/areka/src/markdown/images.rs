//! 説明書の画像を、フォルダの中の PNG と JPEG だけに絞って読む。

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::Path;
use std::sync::Arc;

use areka_nar::is_valid_one_level_name;

use super::{MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_TAB_IMAGE_BYTES, MAX_TAB_IMAGE_PIXELS};

/// 確かめた画像。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LoadedImage {
    pub bytes: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

/// 画像を出さない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    /// `%` の符号化を戻すと UTF-8 にならない。
    Encoding,
    /// 説明書のフォルダの中を指す綴りでない。
    Spelling,
    /// シンボリックリンクかジャンクションを通る。
    Link,
    Unreadable(io::ErrorKind),
    NotFile,
    TooLarge,
    NotImage,
    TooManyPixels,
    /// タブの合計を超えた。
    TabTotal,
}

/// タブ 1 つ分の画像の読み手。読んだ大きさと画素数の合計を持つ。
pub(super) struct TabImages<'a> {
    folder: &'a Path,
    /// 読んだ結果。鍵は、分けた部分を小文字にして `/` でつないだもの。
    seen: HashMap<String, Result<LoadedImage, Refused>>,
    /// 記録した指し先。
    logged: HashSet<String>,
    bytes: u64,
    pixels: u64,
    /// 合計を超えたか。超えた後は全部断る。
    full: bool,
}

impl<'a> TabImages<'a> {
    pub(super) fn new(folder: &'a Path) -> Self {
        Self {
            folder,
            seen: HashMap::new(),
            logged: HashSet::new(),
            bytes: 0,
            pixels: 0,
            full: false,
        }
    }

    /// 指し先の画像を読む。出せなければ理由を返す。
    pub(super) fn load(&mut self, written: &str) -> Result<LoadedImage, Refused> {
        let found = self.find(written);
        if let Err(reason) = found {
            self.full |= reason == Refused::TabTotal;
            if self.logged.insert(written.to_owned()) {
                tracing::warn!(
                    event = "readme_image_refused",
                    source = head(written),
                    reason = ?reason,
                    folder = %self.folder.display(),
                    "[readme] 説明書の画像を出さない: 代わりの文字を出す"
                );
            }
        }
        found
    }

    fn find(&mut self, written: &str) -> Result<LoadedImage, Refused> {
        let path = percent_decoded(written).ok_or(Refused::Encoding)?;
        let parts = parts_inside(&path).ok_or(Refused::Spelling)?;
        if self.full {
            return Err(Refused::TabTotal);
        }
        let key = parts.join("/").to_lowercase();
        let image = match self.seen.get(&key) {
            Some(known) => known.clone(),
            None => {
                let read = self.read(&parts);
                self.seen.insert(key, read.clone());
                read
            }
        }?;
        // Shown again means counted again: the renderer copies the bytes for every picture it draws.
        let bytes = self.bytes + image.bytes.len() as u64;
        let pixels = self.pixels + pixel_count(image.width, image.height);
        if bytes > MAX_TAB_IMAGE_BYTES || pixels > MAX_TAB_IMAGE_PIXELS {
            return Err(Refused::TabTotal);
        }
        (self.bytes, self.pixels) = (bytes, pixels);
        Ok(image)
    }

    fn read(&mut self, parts: &[&str]) -> Result<LoadedImage, Refused> {
        let unreadable = |error: io::Error| Refused::Unreadable(error.kind());
        let mut path = self.folder.to_path_buf();
        let mut last = None;
        for part in parts {
            path.push(part);
            let meta = fs::symlink_metadata(&path).map_err(unreadable)?;
            // True for junctions too. Following a link, even an inner one, can reach the network.
            if meta.file_type().is_symlink() {
                return Err(Refused::Link);
            }
            last = Some(meta);
        }
        let meta = last.filter(Metadata::is_file).ok_or(Refused::NotFile)?;
        if meta.len() > MAX_IMAGE_BYTES {
            return Err(Refused::TooLarge);
        }
        if self.bytes + meta.len() > MAX_TAB_IMAGE_BYTES {
            return Err(Refused::TabTotal);
        }
        // The file may have grown since its size was checked.
        let file = File::open(&path).map_err(unreadable)?.take(meta.len());
        let image = checked_image(file);
        if image.is_err() {
            // Refused files are never shown, so `find` does not count what was read of them.
            self.bytes += meta.len();
        }
        image
    }
}

/// 中身を読み、PNG か JPEG で、1 枚の画素数の上限に収まることを確かめる。
fn checked_image(mut file: impl Read) -> Result<LoadedImage, Refused> {
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|error| Refused::Unreadable(error.kind()))?;
    let (width, height) = pixel_size(&bytes)
        .filter(|&(width, height)| width > 0 && height > 0)
        .ok_or(Refused::NotImage)?;
    if pixel_count(width, height) > MAX_IMAGE_PIXELS {
        return Err(Refused::TooManyPixels);
    }
    Ok(LoadedImage {
        bytes: bytes.into(),
        width,
        height,
    })
}

fn pixel_count(width: u32, height: u32) -> u64 {
    u64::from(width) * u64::from(height)
}

/// 記録と代わりの文に載せる、先頭の 100 字。
pub(super) fn head(written: &str) -> &str {
    let end = written.char_indices().nth(100);
    &written[..end.map_or(written.len(), |(at, _)| at)]
}

/// `%XX` を 1 度だけ戻す。形の崩れた `%` は字のまま残す。UTF-8 にならなければ None。
fn percent_decoded(written: &str) -> Option<String> {
    let bytes = written.as_bytes();
    let hex = |at: usize| char::from(*bytes.get(at)?).to_digit(16);
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        match (byte, hex(at + 1), hex(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                decoded.push((high * 16 + low) as u8);
                at += 3;
            }
            _ => {
                decoded.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

/// フォルダの中を指すパスを 1 段ずつに分ける。中を指すと言い切れない綴りは None。
fn parts_inside(path: &str) -> Option<Vec<&str>> {
    if path.starts_with(['/', '\\']) {
        return None;
    }
    let parts = path.split(['/', '\\']);
    let parts: Vec<_> = parts.filter(|part| !matches!(*part, "" | ".")).collect();
    (!parts.is_empty() && parts.iter().all(|part| is_plain_name(part))).then_some(parts)
}

fn is_plain_name(name: &str) -> bool {
    // Windows drops the spaces before the extension when it looks for devices: `NUL .png` is NUL.
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    is_valid_one_level_name(name) && (stem.is_empty() || is_valid_one_level_name(stem))
}

/// PNG か JPEG の見出しから幅と高さを読む。どちらでもない・見出しが壊れているときは None。
fn pixel_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if let Some(chunk) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") {
        let size = chunk.strip_prefix(b"\0\0\0\x0dIHDR")?;
        let (width, rest) = size.split_first_chunk()?;
        let height = rest.first_chunk()?;
        return Some((u32::from_be_bytes(*width), u32::from_be_bytes(*height)));
    }
    jpeg_size(bytes.strip_prefix(b"\xff\xd8")?)
}

/// JPEG の区切りをたどり、最初のフレームの見出し（SOF）から幅と高さを読む。横倒しの写真は、起こした後の幅と高さにする。
fn jpeg_size(mut rest: &[u8]) -> Option<(u32, u32)> {
    let mut on_side = None;
    loop {
        rest = rest.strip_prefix(b"\xff")?;
        let (&marker, after) = rest.split_first()?;
        match marker {
            // A marker may be preceded by any number of 0xFF.
            0xff => continue,
            // These carry no length.
            0x01 | 0xd0..=0xd7 => {
                rest = after;
                continue;
            }
            // Pixel data or the end came before any frame.
            0x00 | 0xd8..=0xda => return None,
            _ => {}
        }
        let len = usize::from(u16::from_be_bytes(*after.first_chunk()?));
        let (segment, next) = after.split_at_checked(len)?;
        let data = segment.get(2..)?;
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            let &[_, h1, h2, w1, w2] = data.first_chunk()?;
            let side = |high, low| u32::from(u16::from_be_bytes([high, low]));
            let (width, height) = (side(w1, w2), side(h1, h2));
            return Some(if on_side == Some(true) {
                (height, width)
            } else {
                (width, height)
            });
        }
        if marker == 0xe1 && on_side.is_none() {
            on_side = data.strip_prefix(b"Exif\0\0").map(is_on_side);
        }
        rest = next;
    }
}

/// EXIF の向きの印が、出すときに 90 度か 270 度回す値か。読めなければ回さない。
fn is_on_side(exif: &[u8]) -> bool {
    let orientation = || {
        let big = exif.starts_with(b"MM");
        let short = |bytes: &[u8]| {
            let bytes = *bytes.first_chunk()?;
            Some(if big {
                u16::from_be_bytes(bytes)
            } else {
                u16::from_le_bytes(bytes)
            })
        };
        let offset = *exif.get(4..)?.first_chunk()?;
        let offset = if big {
            u32::from_be_bytes(offset)
        } else {
            u32::from_le_bytes(offset)
        };
        let table = exif.get(usize::try_from(offset).ok()?..)?;
        let count = usize::from(short(table)?);
        let mut entries = table.get(2..)?.chunks(12).take(count);
        let entry = entries.find(|entry| short(entry) == Some(0x0112))?;
        short(entry.get(8..)?)
    };
    matches!(orientation(), Some(5..=8))
}

#[cfg(test)]
#[path = "images_tests.rs"]
mod tests;
