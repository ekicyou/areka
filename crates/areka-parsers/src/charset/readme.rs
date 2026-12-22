//! 説明書の文字コードの読み解き（BOM → 1 行目の `charset,` → 宣言 → UTF-8 → Shift_JIS）。

use encoding_rs::{Encoding, SHIFT_JIS, UTF_8};

use super::prescan::prescan_charset;

/// 読み解いた説明書。
pub struct DecodedReadme {
    /// 改行を `\n` にそろえた文。
    pub text: String,
    /// 使った文字コードの名前（記録用）。
    pub encoding: &'static str,
    /// 読めないバイトの並びを代わりの文字にしたか。
    pub had_errors: bool,
    /// `readme.charset` の値が知らない名前だったか。
    pub unknown_label: bool,
    /// 1 行目の `charset,` に書かれた、知らない文字コードの名前（BOM が在るときは載せない）。
    pub unknown_first_line: Option<String>,
}

/// 説明書のバイト列を読み解く。順は BOM → 1 行目の `charset,` → `charset` → UTF-8 として正しければ UTF-8 → Shift_JIS。
///
/// 1 行目の `charset,` の指定は、使ったかどうかによらず文から取り除く。
/// 記録は残さない純粋な関数。`charset` の `replacement` と引けない名前は知らない名前として扱う。
pub fn decode_readme(bytes: &[u8], charset: Option<&str>) -> DecodedReadme {
    let declared = charset.map(|name| {
        Encoding::for_label(name.trim().as_bytes()).filter(|e| *e != encoding_rs::REPLACEMENT)
    });
    let unknown_label = matches!(declared, Some(None));
    let mut unknown_first_line = None;
    let (enc, body) = if let Some((enc, len)) = Encoding::for_bom(bytes) {
        (enc, &bytes[len..])
    } else {
        let first_line = bytes.split(|b| matches!(b, b'\r' | b'\n')).next();
        let named = first_line.and_then(prescan_charset).and_then(|name| {
            // UTF-16 は 1 行目が 1 バイトずつの字で読めたことと両立しない。
            let enc = Encoding::for_label(name.as_bytes()).filter(|e| e.output_encoding() == *e);
            if enc.is_none() {
                unknown_first_line = Some(name);
            }
            enc
        });
        let enc = named.or(declared.flatten()).unwrap_or_else(|| {
            if std::str::from_utf8(bytes).is_ok() {
                UTF_8
            } else {
                SHIFT_JIS
            }
        });
        (enc, bytes)
    };
    let (text, had_errors) = enc.decode_without_bom_handling(body);
    let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
    let (first_line, rest) = text.split_once('\n').unwrap_or((&text, ""));
    if prescan_charset(first_line.as_bytes()).is_some() {
        text = rest.to_owned();
    }
    DecodedReadme {
        text,
        encoding: enc.name(),
        had_errors,
        unknown_label,
        unknown_first_line,
    }
}
