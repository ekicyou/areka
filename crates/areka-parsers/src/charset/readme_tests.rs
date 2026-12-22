//! 説明書の文字コード読み解きの兄弟テスト。

use super::{DecodedReadme, decode_readme};

fn sjis(s: &str) -> Vec<u8> {
    encoding_rs::SHIFT_JIS.encode(s).0.into_owned()
}

fn run(bytes: &[u8], charset: Option<&str>) -> DecodedReadme {
    decode_readme(bytes, charset)
}

#[test]
fn utf8_bom_wins_over_declaration() {
    let mut b = vec![0xEF, 0xBB, 0xBF];
    b.extend_from_slice("あい".as_bytes());
    let d = run(&b, Some("Shift_JIS"));
    assert_eq!(d.text, "あい");
    assert_eq!(d.encoding, "UTF-8");
    assert!(!d.had_errors && !d.unknown_label);
}

#[test]
fn unknown_label_is_reported_even_with_bom() {
    let mut b = vec![0xEF, 0xBB, 0xBF];
    b.extend_from_slice("あい".as_bytes());
    let d = run(&b, Some("NOSUCH"));
    assert!(d.unknown_label);
    assert_eq!(d.encoding, "UTF-8");
    assert_eq!(d.text, "あい");
}

#[test]
fn utf16le_bom_is_decoded() {
    let mut b = vec![0xFF, 0xFE];
    for u in "あA".encode_utf16() {
        b.extend_from_slice(&u.to_le_bytes());
    }
    let d = run(&b, None);
    assert_eq!(d.text, "あA");
    assert_eq!(d.encoding, "UTF-16LE");
}

#[test]
fn declared_shift_jis_wins_over_valid_utf8() {
    let b = "é".as_bytes();
    assert!(std::str::from_utf8(b).is_ok());
    let d = run(b, Some("Shift_JIS"));
    assert_eq!(d.text, "ﾃｩ");
    assert_eq!(d.encoding, "Shift_JIS");
    assert!(!d.had_errors);
}

#[test]
fn declared_utf16le_without_bom_is_decoded() {
    let b: Vec<u8> = "あA".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let d = run(&b, Some("UTF-16LE"));
    assert_eq!((d.text.as_str(), d.encoding), ("あA", "UTF-16LE"));
    assert!(!d.had_errors && !d.unknown_label);
}

#[test]
fn empty_and_bom_only_are_empty_utf8() {
    for b in [&[][..], &[0xEF, 0xBB, 0xBF][..]] {
        let d = run(b, None);
        assert_eq!((d.text.as_str(), d.encoding), ("", "UTF-8"));
        assert!(!d.had_errors && !d.unknown_label);
    }
}

#[test]
fn declared_utf8_and_euc_jp() {
    let d = run("あ".as_bytes(), Some("UTF-8"));
    assert_eq!((d.text.as_str(), d.encoding), ("あ", "UTF-8"));
    let (b, _, _) = encoding_rs::EUC_JP.encode("あ");
    let d = run(&b, Some("EUC-JP"));
    assert_eq!((d.text.as_str(), d.encoding), ("あ", "EUC-JP"));
}

#[test]
fn undeclared_valid_utf8_is_utf8() {
    let d = run("日本語".as_bytes(), None);
    assert_eq!((d.text.as_str(), d.encoding), ("日本語", "UTF-8"));
    assert!(!d.had_errors);
}

#[test]
fn undeclared_invalid_utf8_falls_to_shift_jis() {
    let d = run(&sjis("日本語"), None);
    assert_eq!((d.text.as_str(), d.encoding), ("日本語", "Shift_JIS"));
    assert!(!d.had_errors);
}

#[test]
fn unknown_label_and_replacement_are_reported_and_auto_detected() {
    for label in ["NOSUCH", "replacement"] {
        let d = run(&sjis("日本語"), Some(label));
        assert!(d.unknown_label, "{label}");
        assert_eq!(d.text, "日本語");
        assert_eq!(d.encoding, "Shift_JIS");
    }
    let d = run("あ".as_bytes(), Some("NOSUCH"));
    assert!(d.unknown_label);
    assert_eq!(d.encoding, "UTF-8");
}

#[test]
fn undecodable_bytes_become_replacement_characters_and_are_reported() {
    let d = run(&[b'a', 0x81, b' '], Some("Shift_JIS"));
    assert!(d.had_errors);
    assert!(d.text.contains('\u{FFFD}'));
    let d = run(&[b'a', 0xFF, b'b'], Some("UTF-8"));
    assert!(d.had_errors);
    assert_eq!(d.text, "a\u{FFFD}b");
}

#[test]
fn line_endings_are_normalized_to_lf() {
    let d = run(b"a\r\nb\rc\nd", None);
    assert_eq!(d.text, "a\nb\nc\nd");
    let d = run(b"a\r\r\nb", None);
    assert_eq!(d.text, "a\n\nb");
}

#[test]
fn first_line_charset_wins_over_declaration_and_is_removed() {
    let d = run(
        &sjis("charset,Shift_JIS\r\n日本語\r\n2 行目"),
        Some("UTF-8"),
    );
    assert_eq!(
        (d.text.as_str(), d.encoding),
        ("日本語\n2 行目", "Shift_JIS")
    );
    assert!(!d.had_errors && !d.unknown_label);
    assert_eq!(d.unknown_first_line, None);
}

#[test]
fn first_line_charset_wins_over_valid_utf8() {
    let d = run("charset,Shift_JIS\né".as_bytes(), None);
    assert_eq!((d.text.as_str(), d.encoding), ("ﾃｩ", "Shift_JIS"));
}

#[test]
fn first_line_charset_key_ignores_case_and_spaces_and_any_line_ending() {
    for head in [
        " Charset , shift_jis \n",
        "CHARSET,Shift_JIS\r",
        "charset,Shift_JIS\r\n",
    ] {
        let d = run(&sjis(&format!("{head}日本語")), Some("UTF-8"));
        assert_eq!(
            (d.text.as_str(), d.encoding),
            ("日本語", "Shift_JIS"),
            "{head:?}"
        );
    }
    let d = run(b"charset,Shift_JIS", None);
    assert_eq!((d.text.as_str(), d.encoding), ("", "Shift_JIS"));
}

#[test]
fn bom_wins_over_first_line_charset_and_line_is_removed_without_report() {
    for name in ["Shift_JIS", "NOSUCH"] {
        let text = format!("charset,{name}\r\nあい");
        let utf8 = [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat();
        let utf16: Vec<u8> = format!("\u{FEFF}{text}")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        for (bytes, encoding) in [(utf8, "UTF-8"), (utf16, "UTF-16LE")] {
            let d = run(&bytes, None);
            assert_eq!((d.text.as_str(), d.encoding), ("あい", encoding), "{name}");
            assert_eq!(d.unknown_first_line, None, "{name}");
        }
    }
}

#[test]
fn unusable_first_line_charset_is_reported_removed_and_skipped() {
    for name in ["NOSUCH", "replacement", "UTF-16", "UTF-16LE", "UTF-16BE"] {
        let head = format!("charset,{name}\n");
        let d = run(&sjis(&format!("{head}日本語")), None);
        assert_eq!(
            (d.text.as_str(), d.encoding),
            ("日本語", "Shift_JIS"),
            "{name}"
        );
        assert_eq!(d.unknown_first_line.as_deref(), Some(name));
        assert!(!d.unknown_label, "{name}");

        let d = run(format!("{head}日本語").as_bytes(), None);
        assert_eq!((d.text.as_str(), d.encoding), ("日本語", "UTF-8"), "{name}");

        let d = run(format!("{head}é").as_bytes(), Some("Shift_JIS"));
        assert_eq!((d.text.as_str(), d.encoding), ("ﾃｩ", "Shift_JIS"), "{name}");
        assert_eq!(d.unknown_first_line.as_deref(), Some(name));
    }
}

#[test]
fn text_without_first_line_charset_is_unchanged() {
    for text in [
        "説明書\ncharset,Shift_JIS\n",
        "\ncharset,Shift_JIS\n",
        "charset:Shift_JIS\n本文",
        "charsets,Shift_JIS\n本文",
        "charset\n本文",
    ] {
        let d = run(text.as_bytes(), None);
        assert_eq!((d.text.as_str(), d.encoding), (text, "UTF-8"));
        assert_eq!(d.unknown_first_line, None);
    }
}
