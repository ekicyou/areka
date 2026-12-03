//! 動く絵の見分け: ファイルの見出し（PNG のチャンク・WebP の RIFF チャンク・GIF のブロック）だけを読み、
//! コマが 2 枚以上の APNG・WebP かどうかとコマの枚数・寸法、コマが 2 枚以上の GIF かを答える。画素は解かない。
//!
//! 読むのはチャンクの見出し 8 バイトと、`IHDR`・`acTL`・`VP8X` の中身の先頭だけ。ほかの中身は
//! seek で飛ばす。チャンクの長さが残りのファイルより長ければそこで止め、それまでの結果で答える
//! （長さの欄の値でメモリを取らないので、壊れた長さでも読み過ぎない）。

use std::io::{Read, Seek, SeekFrom};

use super::AnimationInfo;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// `VP8X` の旗のうち「動く」の 1 ビット。
const WEBP_ANIMATION_FLAG: u8 = 0x02;

/// 動く APNG・WebP なら見出しを返す。それ以外（静止画・GIF・読めない）は None。
///
/// 署名で形式を分ける（拡張子は見ない）。読み手の位置はどこからでもよい（先頭へ戻して読む）。
pub(crate) fn sniff<R: Read + Seek>(reader: &mut R) -> Option<AnimationInfo> {
    let total = reader.seek(SeekFrom::End(0)).ok()?;
    let head = read_at::<12, _>(reader, 0)?;
    match format_of(&head)? {
        Format::Png => sniff_png(reader, total),
        Format::Webp => sniff_webp(reader, total),
    }
}

/// 動く絵になりうる形式（先頭の署名で分ける）。
pub(super) enum Format {
    Png,
    Webp,
}

/// ファイルの先頭 12 バイトの署名で形式を分ける。見分け（`sniff`）と読み手（`image_arm`）が
/// 同じ判定を使うので、「動く絵と見分けたのに読み手が開けない」ずれが起きない。
pub(super) fn format_of(head: &[u8; 12]) -> Option<Format> {
    if head[..8] == PNG_SIGNATURE {
        Some(Format::Png)
    } else if &head[..4] == b"RIFF" && &head[8..] == b"WEBP" {
        Some(Format::Webp)
    } else {
        None
    }
}

/// PNG: `IDAT` に着くまでチャンクの見出しをたどり、`IHDR` の寸法と `acTL` の枚数を読む。
fn sniff_png<R: Read + Seek>(reader: &mut R, total: u64) -> Option<AnimationInfo> {
    let mut pos = 8u64;
    let mut size = None;
    let mut frames = 0u32;
    // 見出し（長さ 4・種類 4）＋中身＋CRC 4。
    while let Some(header) = read_at::<8, _>(reader, pos) {
        let len = u64::from(be32(&header[..4]));
        let kind = &header[4..];
        let end = pos + 12 + len;
        if kind == b"IDAT" || end > total {
            break;
        }
        if kind == b"IHDR" && len >= 8 {
            let Some(d) = read_at::<8, _>(reader, pos + 8) else {
                break;
            };
            size = Some((be32(&d[..4]), be32(&d[4..])));
        } else if kind == b"acTL" && len >= 4 {
            let Some(d) = read_at::<4, _>(reader, pos + 8) else {
                break;
            };
            frames = be32(&d);
        }
        pos = end;
    }
    let (width, height) = size?;
    (frames >= 2).then_some(AnimationInfo {
        width,
        height,
        frame_count: frames,
    })
}

/// WebP: 最初のチャンクが動きの旗の立った `VP8X` なら寸法を読み、`ANMF` の数を数える。
fn sniff_webp<R: Read + Seek>(reader: &mut R, total: u64) -> Option<AnimationInfo> {
    let header = read_at::<8, _>(reader, 12)?;
    let len = u64::from(le32(&header[4..]));
    if &header[..4] != b"VP8X" || len < 10 {
        return None;
    }
    let d = read_at::<10, _>(reader, 20)?;
    if d[0] & WEBP_ANIMATION_FLAG == 0 {
        return None;
    }
    let width = le24(&d[4..7]) + 1;
    let height = le24(&d[7..10]) + 1;

    // 見出し（種類 4・長さ 4）＋中身＋奇数長なら詰め 1 バイト。
    let mut pos = 20 + len + (len & 1);
    let mut frames = 0u32;
    while let Some(header) = read_at::<8, _>(reader, pos) {
        let len = u64::from(le32(&header[4..]));
        if pos + 8 + len > total {
            break;
        }
        if &header[..4] == b"ANMF" {
            frames = frames.saturating_add(1);
        }
        pos += 8 + len + (len & 1);
    }
    (frames >= 2).then_some(AnimationInfo {
        width,
        height,
        frame_count: frames,
    })
}

/// コマが 2 枚以上の GIF か。2 つ目の画像の記述（`0x2C`）に着いたら true。
///
/// 署名・論理画面の記述・色の表・拡張のブロック・画像の記述の副ブロックを seek で飛ばしてたどる。
/// 終わり（`0x3B`）・知らない札・長さが残りのファイルを越えるところで止め、そこまでの数で答える。
pub(crate) fn is_animated_gif<R: Read + Seek>(reader: &mut R) -> bool {
    let Ok(total) = reader.seek(SeekFrom::End(0)) else {
        return false;
    };
    let Some(head) = read_at::<13, _>(reader, 0) else {
        return false;
    };
    if &head[..6] != b"GIF87a" && &head[..6] != b"GIF89a" {
        return false;
    }
    let mut pos = 13 + gif_color_table_len(head[10]);
    let mut images = 0u32;
    while let Some([label]) = read_at::<1, _>(reader, pos) {
        let blocks = match label {
            0x2C => {
                images += 1;
                if images >= 2 {
                    return true;
                }
                // 画像の記述 9 バイト・局所の色の表・LZW の最小の符号の長さ 1 バイト。
                let Some(d) = read_at::<9, _>(reader, pos + 1) else {
                    break;
                };
                pos + 10 + gif_color_table_len(d[8]) + 1
            }
            // 拡張の札 1 バイトの後が副ブロック。
            0x21 => pos + 2,
            _ => break,
        };
        let Some(end) = skip_gif_sub_blocks(reader, blocks, total) else {
            break;
        };
        pos = end;
    }
    false
}

/// 色の表の旗（最上位ビット）が立っていれば 3 × 2^(下位 3 ビット＋1) バイト。
fn gif_color_table_len(packed: u8) -> u64 {
    if packed & 0x80 == 0 {
        0
    } else {
        3 << ((packed & 0x07) + 1)
    }
}

/// 長さ 0 の副ブロックまで飛ばし、その次の位置を返す。残りを越えたら None。
fn skip_gif_sub_blocks<R: Read + Seek>(reader: &mut R, mut pos: u64, total: u64) -> Option<u64> {
    loop {
        let [len] = read_at::<1, _>(reader, pos)?;
        pos += 1 + u64::from(len);
        if pos > total {
            return None;
        }
        if len == 0 {
            return Some(pos);
        }
    }
}

/// `pos` から `N` バイトを読む。読めなければ None。
fn read_at<const N: usize, R: Read + Seek>(reader: &mut R, pos: u64) -> Option<[u8; N]> {
    let mut buf = [0u8; N];
    reader.seek(SeekFrom::Start(pos)).ok()?;
    reader.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn le24(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], 0])
}

#[cfg(test)]
#[path = "sniff_tests.rs"]
mod tests;
