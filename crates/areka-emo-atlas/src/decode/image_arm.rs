//! `image` クレートで動く絵と動かない WebP（APNG・WebP）の全コマ／1 枚目を読み、乗算済み（または乗算しない）BGRA へ直す。
//! 本番のソースで `image` の型を綴る唯一のファイル。公開面には `image` の型を出さない
//! （答えは `decode.rs` の型と `String` の失敗だけ）。
//!
//! - 読み手は先頭の署名で選ぶ（拡張子は見ない）。`set_background_color` は呼ばない。
//! - 透明度を持つかは、読む前に色の形式で 1 回だけ聞き、全コマ同じ値にする。
//! - 状態を持たない関数なので、同じファイルからは同じ答えになる。

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, DynamicImage, Frame, Frames, ImageDecoder, RgbaImage};

use super::sniff::{Format, format_of};
use super::{AnimatedImage, AnimationFrame, AnimationInfo, DecodedImage, pixel_len};
use crate::table::LoopCount;

/// 開いた動く絵（重ね済みのコマの並び・透明度の有無・繰り返し回数）。
struct Opened {
    frames: Frames<'static>,
    has_alpha: bool,
    loop_count: LoopCount,
}

/// 動く絵の全コマを読む。`info` は `sniff` が返した見出し。枚数・寸法が `info` と違えば `Err`。
/// 最初に読めなかったコマで止める（読めた分だけを返さない）。`premultiplied` が偽なら色に α を掛けない。
pub(crate) fn read_frames(
    path: &Path,
    info: AnimationInfo,
    premultiplied: bool,
) -> Result<AnimatedImage, String> {
    let opened = open(path)?;
    let mut frames = Vec::new();
    for (n, frame) in opened.frames.enumerate() {
        if n as u64 >= u64::from(info.frame_count) {
            return Err(format!(
                "more frames than the header's {}",
                info.frame_count
            ));
        }
        let frame = frame.map_err(|e| format!("frame {n}: {e}"))?;
        let delay_ms = {
            let (numer, denom) = frame.delay().numer_denom_ms();
            delay_ms(numer, denom)
        };
        let image = to_bgra(frame, info, opened.has_alpha, premultiplied)
            .map_err(|e| format!("frame {n}: {e}"))?;
        frames.push(AnimationFrame { image, delay_ms });
    }
    if frames.len() as u64 != u64::from(info.frame_count) {
        return Err(format!(
            "{} frames, but the header says {}",
            frames.len(),
            info.frame_count
        ));
    }
    Ok(AnimatedImage {
        frames,
        loop_count: opened.loop_count,
    })
}

/// 動きの 1 枚目だけを読む。コマの並びから最初の 1 つを取って止める（2 枚目以降は解かない）。
/// `read_frames` と同じ内部の関数を通るので、`read_frames` の 0 番のコマと同じ絵になる。
pub(crate) fn read_first_frame(
    path: &Path,
    info: AnimationInfo,
    premultiplied: bool,
) -> Result<DecodedImage, String> {
    let mut opened = open(path)?;
    let frame = opened
        .frames
        .next()
        .ok_or("no animation frame")?
        .map_err(|e| format!("frame 0: {e}"))?;
    to_bgra(frame, info, opened.has_alpha, premultiplied).map_err(|e| format!("frame 0: {e}"))
}

/// 中身が WebP なら 1 枚読む（動く WebP は動きの 1 枚目）。WebP でなければ（読めない・短いときも）`None`。
/// 名前の拡張子は見ない。向き（EXIF）と ICC は当てない（WIC の 1 枚読みと同じ）。
pub(crate) fn read_still_webp(
    path: &Path,
    premultiplied: bool,
) -> Option<Result<DecodedImage, String>> {
    let mut reader = BufReader::new(File::open(path).ok()?);
    let mut head = [0u8; 12];
    reader.read_exact(&mut head).ok()?;
    if !matches!(format_of(&head), Some(Format::Webp)) {
        return None;
    }
    Some(decode_still_webp(reader, premultiplied))
}

fn decode_still_webp(
    mut reader: BufReader<File>,
    premultiplied: bool,
) -> Result<DecodedImage, String> {
    reader.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let webp = WebPDecoder::new(reader).map_err(|e| e.to_string())?;
    pixel_len(webp.dimensions().0, webp.dimensions().1)?;
    let has_alpha = webp.color_type().has_alpha();
    let rgba = DynamicImage::from_decoder(webp)
        .map_err(|e| e.to_string())?
        .into_rgba8();
    Ok(into_bgra(rgba, has_alpha, premultiplied))
}

/// 先頭の署名で APNG・WebP の読み手を選んで開く。
fn open(path: &Path) -> Result<Opened, String> {
    let mut reader = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let mut head = [0u8; 12];
    reader
        .read_exact(&mut head)
        .and_then(|_| reader.seek(SeekFrom::Start(0)))
        .map_err(|e| e.to_string())?;
    match format_of(&head) {
        Some(Format::Png) => {
            let png = PngDecoder::new(reader).map_err(|e| e.to_string())?;
            pixel_len(png.dimensions().0, png.dimensions().1)?; // 1 枚目を読む前に見出しの寸法で断る
            let has_alpha = png.color_type().has_alpha();
            let apng = png.apng().map_err(|e| e.to_string())?;
            Ok(opened(apng, has_alpha))
        }
        Some(Format::Webp) => {
            let webp = WebPDecoder::new(reader).map_err(|e| e.to_string())?;
            pixel_len(webp.dimensions().0, webp.dimensions().1)?;
            let has_alpha = webp.color_type().has_alpha();
            Ok(opened(webp, has_alpha))
        }
        None => Err("not an APNG or WebP file".into()),
    }
}

fn opened<D: AnimationDecoder<'static>>(decoder: D, has_alpha: bool) -> Opened {
    let loop_count = match decoder.loop_count() {
        image::metadata::LoopCount::Infinite => LoopCount::Infinite,
        image::metadata::LoopCount::Finite(n) => LoopCount::Finite(n),
    };
    Opened {
        frames: decoder.into_frames(),
        has_alpha,
        loop_count,
    }
}

/// 重ね済みのコマ（乗算していない RGBA・絵の全体）を BGRA へ直す（`premultiplied` なら乗算する）。
/// 寸法が違えば `Err`。
fn to_bgra(
    frame: Frame,
    info: AnimationInfo,
    has_alpha: bool,
    premultiplied: bool,
) -> Result<DecodedImage, String> {
    let rgba: RgbaImage = frame.into_buffer();
    let (width, height) = rgba.dimensions();
    if (width, height) != (info.width, info.height) {
        return Err(format!(
            "frame is {width}x{height}, but the header says {}x{}",
            info.width, info.height
        ));
    }
    Ok(into_bgra(rgba, has_alpha, premultiplied))
}

/// 乗算していない RGBA を BGRA へ直す（`premultiplied` なら乗算する）。
fn into_bgra(rgba: RgbaImage, has_alpha: bool, premultiplied: bool) -> DecodedImage {
    let (width, height) = rgba.dimensions();
    let mut bgra = rgba.into_raw();
    for px in bgra.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = *px;
        *px = if premultiplied {
            [premultiply(b, a), premultiply(g, a), premultiply(r, a), a]
        } else {
            [b, g, r, a]
        };
    }
    DecodedImage {
        width,
        height,
        stride: width * 4,
        bgra,
        has_alpha,
    }
}

/// 色を乗算する（`(c × a + 127) / 255`・WIC と全 65,536 通りで一致する式）。
pub(crate) fn premultiply(c: u8, a: u8) -> u8 {
    ((u32::from(c) * u32::from(a) + 127) / 255) as u8
}

/// 待ち時間の分数（ミリ秒）を四捨五入した整数のミリ秒にする。0 は 0。分母 0 は `image` が
/// 作らない（作れば panic する）が、ここでは 0 として扱い panic しない。
/// 答えは `(2n+d)/(2d) <= n <= u32::MAX`（d ≥ 1）なので、`u32` へ戻す変換は飽和しない。
fn delay_ms(numer: u32, denom: u32) -> u32 {
    if denom == 0 {
        return 0;
    }
    let (n, d) = (u64::from(numer), u64::from(denom));
    ((n * 2 + d) / (d * 2)) as u32
}

#[cfg(test)]
#[path = "image_arm_tests.rs"]
mod tests;
