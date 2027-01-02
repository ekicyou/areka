//! MAKOTO の宣言の読みの兄弟テスト。

use std::fs;

use log_capture_kit::CapturedEvent;
use temp_path_kit::TempPath;

use crate::charset::DefaultEncoding;

use super::{MakotoDecl, read_makoto_decl};

/// `descript` があれば書いた一時フォルダを読み、宣言と `warn` を返す。
fn read(tag: &str, descript: Option<&[u8]>) -> (MakotoDecl, Vec<CapturedEvent>) {
    let dir = TempPath::new(&format!("parsers-makoto-{tag}"));
    fs::create_dir_all(dir.path()).expect("create side dir");
    if let Some(bytes) = descript {
        fs::write(dir.path().join("descript.txt"), bytes).expect("write descript.txt");
    }
    let (decl, events) =
        log_capture_kit::capture(|| read_makoto_decl(dir.path(), DefaultEncoding::Utf8));
    let warns = events
        .into_iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .collect();
    (decl, warns)
}

#[test]
fn names_are_read_in_written_order() {
    let cases: [(&str, &str, &[&str]); 7] = [
        ("none", "name,x\n", &[]),
        ("empty", "makoto,\n", &[]),
        ("one", "makoto,makoto.dll\n", &["makoto.dll"]),
        ("list", "makoto,[a.dll,b.dll]\n", &["a.dll", "b.dll"]),
        ("blanks", "makoto,[ b.dll , ,a.dll,]\n", &["b.dll", "a.dll"]),
        ("unclosed", "makoto,[a.dll\n", &["[a.dll"]),
        ("key-case", "MaKoTo,a.dll\n", &["a.dll"]),
    ];
    for (tag, body, expected) in cases {
        let (decl, warns) = read(tag, Some(body.as_bytes()));
        assert_eq!(decl.files, expected, "{tag}");
        assert!(warns.is_empty(), "{tag}: {warns:?}");
    }
}

#[test]
fn charset_is_the_raw_value() {
    let (decl, _) = read("charset", Some(b"CharSet,utf-8\n"));
    assert_eq!(decl.charset.as_deref(), Some("utf-8"));
    let (decl, _) = read("charset-none", Some(b"makoto,a.dll\n"));
    assert_eq!(decl.charset, None);
}

#[test]
fn shift_jis_file_is_decoded_by_its_declaration() {
    let (bytes, _, _) = encoding_rs::SHIFT_JIS.encode("charset,Shift_JIS\nmakoto,翻訳.dll\n");
    let (decl, warns) = read("sjis", Some(&bytes));
    assert_eq!(decl.files, ["翻訳.dll"]);
    assert_eq!(decl.charset.as_deref(), Some("Shift_JIS"));
    assert!(warns.is_empty(), "{warns:?}");
}

#[test]
fn undeclared_file_is_decoded_by_the_default_encoding() {
    let (decl, warns) = read("default-encoding", Some("makoto,翻訳.dll\n".as_bytes()));
    assert_eq!(decl.files, ["翻訳.dll"]);
    assert!(warns.is_empty(), "{warns:?}");
}

#[test]
fn each_name_pointing_outside_warns_once_and_is_kept() {
    let (decl, warns) = read("outside", Some(br"makoto,[..\a.dll,in.dll,C:\b.dll]"));
    assert_eq!(decl.files, [r"..\a.dll", "in.dll", r"C:\b.dll"]);
    let named: Vec<_> = warns.iter().map(|w| w.field("dll")).collect();
    assert_eq!(named, [Some(r"..\a.dll"), Some(r"C:\b.dll")], "{warns:?}");
    for warn in &warns {
        assert_eq!(warn.field_str("event"), Some("makoto_path_outside"));
    }
}

#[test]
fn missing_descript_is_silently_empty() {
    let (decl, warns) = read("missing", None);
    assert_eq!(decl, MakotoDecl::default());
    assert!(warns.is_empty(), "{warns:?}");
}

#[test]
fn unreadable_descript_warns_once_and_is_empty() {
    // 同名のフォルダは「無い」以外の理由で読めない。
    let dir = TempPath::new("parsers-makoto-unreadable");
    fs::create_dir_all(dir.path().join("descript.txt")).expect("create descript.txt dir");
    let (decl, events) =
        log_capture_kit::capture(|| read_makoto_decl(dir.path(), DefaultEncoding::Utf8));
    assert_eq!(decl, MakotoDecl::default());
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, tracing::Level::WARN);
    assert_eq!(
        events[0].field_str("event"),
        Some("makoto_descript_unreadable")
    );
}
