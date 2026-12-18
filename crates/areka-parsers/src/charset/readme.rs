//! 説明書の文字コードの読み解き（BOM → 宣言 → UTF-8 → Shift_JIS）。

use encoding_rs::{Encoding, SHIFT_JIS, UTF_8};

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
}

/// 説明書のバイト列を読み解く。順は BOM → `charset` → UTF-8 として正しければ UTF-8 → Shift_JIS。
///
/// 記録は残さない純粋な関数。`charset` の `replacement` と引けない名前は知らない名前として扱う。
pub fn decode_readme(bytes: &[u8], charset: Option<&str>) -> DecodedReadme {
    let declared = charset.map(|name| {
        Encoding::for_label(name.trim().as_bytes()).filter(|e| *e != encoding_rs::REPLACEMENT)
    });
    let unknown_label = matches!(declared, Some(None));
    let (enc, body) = if let Some((enc, len)) = Encoding::for_bom(bytes) {
        (enc, &bytes[len..])
    } else {
        let enc = declared.flatten().unwrap_or_else(|| {
            if std::str::from_utf8(bytes).is_ok() {
                UTF_8
            } else {
                SHIFT_JIS
            }
        });
        (enc, bytes)
    };
    let (text, had_errors) = enc.decode_without_bom_handling(body);
    DecodedReadme {
        text: text.replace("\r\n", "\n").replace('\r', "\n"),
        encoding: enc.name(),
        had_errors,
        unknown_label,
    }
}
