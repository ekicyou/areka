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
