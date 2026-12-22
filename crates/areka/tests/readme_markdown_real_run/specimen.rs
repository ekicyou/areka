//! 上限いっぱいの Markdown の説明書と画像を作る（実機の走りと、本体の単体テストが `#[path]` で共有する）。

use std::path::Path;

/// 説明書の分量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amounts {
    /// 文の大きさ。表では使わない。
    pub bytes: usize,
    /// 文と画像の塊の数。
    pub texts: usize,
    /// 押せるリンクの数。文の塊の後に 1 つずつ付けるので、`texts` 以下。
    pub links: usize,
    /// 文の塊に分けて入れる改行の数。
    pub breaks: usize,
    /// 表の列と行の数。在れば、文の代わりに表 1 つだけを置く。
    pub table: Option<(usize, usize)>,
    pub images: Images,
}

/// 置く画像。どれも同じ絵で、別のファイルにする。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Images {
    pub count: usize,
    pub width: u32,
    pub height: u32,
    /// ファイルの大きさ。`None` なら圧縮したまま。
    pub file_bytes: Option<usize>,
}

/// 1 枚と合計の画素数が上限いっぱい。
const PIXELS: Images = Images {
    count: 2,
    width: 8_000,
    height: 4_000,
    file_bytes: None,
};
/// 1 枚と合計の大きさと、合計の画素数が上限いっぱい。
const BYTES: Images = Images {
    count: 4,
    width: 4_000,
    height: 4_000,
    file_bytes: Some(16 * 1024 * 1024),
};
/// 文・押せるリンク・切れ目が上限いっぱい。
const FULL: Amounts = Amounts {
    bytes: 256 * 1024,
    texts: 500,
    links: 500,
    breaks: 5_000,
    table: None,
    images: PIXELS,
};
const TABLE: Amounts = Amounts {
    table: Some((1_000, 1)),
    images: BYTES,
    ..FULL
};

/// 本体の上限を使い切る 3 つ。上限と違えば、本体の単体テストが赤になる。
pub const LIMITS: [(&str, Amounts); 3] = [
    ("pixels", FULL),
    (
        "bytes",
        Amounts {
            images: BYTES,
            ..FULL
        },
    ),
    ("table", TABLE),
];

impl Amounts {
    /// `readme.md` の中身。
    pub fn text(&self) -> String {
        if let Some((columns, rows)) = self.table {
            return self.table_text(columns, rows);
        }
        // Each piece is what stands before the lines, the number of lines, and what follows them.
        let filled = self.texts - self.images.count;
        let pieces: Vec<(String, usize, String)> = (0..self.texts)
            .map(|n| {
                let link = match n < self.links {
                    true => format!("[リンク {n}](https://example.invalid/{n})\n\n"),
                    false => "\n".to_owned(),
                };
                let Some(place) = n.checked_sub(self.images.count) else {
                    return (format!("![図 {n}]({n}.png)\n"), 0, link);
                };
                // The line break before what follows is not shown.
                let lines = 1 + self.breaks / filled + usize::from(place < self.breaks % filled);
                (String::new(), lines, link)
            })
            .collect();
        let lines: usize = pieces.iter().map(|piece| piece.1).sum();
        let around: usize = pieces
            .iter()
            .map(|piece| piece.0.len() + piece.2.len())
            .sum();
        let chars = (self.bytes - around - lines) / 'あ'.len_utf8();
        let (length, mut longer) = (chars / lines, chars % lines);
        let mut text = String::with_capacity(self.bytes);
        for (before, lines, after) in pieces {
            text += &before;
            for _ in 0..lines {
                let length = length + usize::from(longer > 0);
                longer = longer.saturating_sub(1);
                text.extend(
                    "説明書の分量を確かめる行です。"
                        .chars()
                        .cycle()
                        .take(length),
                );
                text.push('\n');
            }
            text += &after;
        }
        let rest = self.bytes - text.len();
        text + &"\n".repeat(rest)
    }

    fn table_text(&self, columns: usize, rows: usize) -> String {
        let row = |row: usize| -> String {
            let cells = (row * columns..(row + 1) * columns).map(|n| match n {
                n if n < self.images.count => format!("![図 {n}]({n}.png)|"),
                n => format!("マス {n}|"),
            });
            format!("|{}\n", cells.collect::<String>())
        };
        let body: String = (1..rows).map(row).collect();
        format!("{}|{}\n{body}", row(0), "-|".repeat(columns))
    }

    /// `folder` に `readme.md` と画像を置く。
    pub fn place(&self, folder: &Path) {
        let put = |name: &str, bytes: &[u8]| {
            let path = folder.join(name);
            std::fs::write(&path, bytes)
                .unwrap_or_else(|e| panic!("{} を置けない: {e}", path.display()));
        };
        put("readme.md", self.text().as_bytes());
        let Images {
            count,
            width,
            height,
            file_bytes,
        } = self.images;
        let image = png(width, height, file_bytes);
        for n in 0..count {
            put(&format!("{n}.png"), &image);
        }
    }
}

/// 縦の縞の白黒 1 ビットの PNG。`file_bytes` が在れば、描き手が読み飛ばす区切りを挟んでその大きさにする。
fn png(width: u32, height: u32, file_bytes: Option<usize>) -> Vec<u8> {
    assert_eq!(width % 8, 0, "1 行を余りの無いバイト列にする");
    let mut row = vec![0x0f; width as usize / 8 + 1];
    row[0] = 0;
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    // Bit depth 1, grayscale, and the only defined compression and filter, not interlaced.
    header.extend([1, 0, 0, 0, 0]);
    let pixels = miniz_oxide::deflate::compress_to_vec_zlib(&row.repeat(height as usize), 1);

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &header);
    if let Some(size) = file_bytes {
        // Three chunks follow the header (padding, IDAT, IEND), each 12 bytes beside its data.
        let padding = size - out.len() - pixels.len() - 3 * 12;
        chunk(&mut out, b"paDd", &vec![0; padding]);
    }
    chunk(&mut out, b"IDAT", &pixels);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend_from_slice(data);
    let crc = areka_nar::crc32(&out[start..]);
    out.extend(crc.to_be_bytes());
}
