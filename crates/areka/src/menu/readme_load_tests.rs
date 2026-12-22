use std::path::{Path, PathBuf};
use std::time::Duration;

use areka_parsers::charset::decode_readme;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use wintf::ecs::world::waking_channel;

use super::*;

const SJIS_AIU: &[u8] = b"\x82\xa0\x82\xa2\x82\xa4";

fn read(text: &str) -> LoadedFile {
    LoadedFile::Read(decode_readme(text.as_bytes(), None))
}

fn plain(body: &TabBody) -> &str {
    match body {
        TabBody::Plain(text) => text,
        TabBody::Blocks(blocks) => panic!("塊の列: {blocks:?}"),
    }
}

fn headings(d: &TextWindowDescription) -> Vec<&str> {
    d.tabs.iter().map(|t| t.heading.as_str()).collect()
}

fn texts(d: &TextWindowDescription) -> Vec<&str> {
    d.tabs.iter().map(|t| plain(&t.body)).collect()
}

fn named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// ゴーストの説明書（`readme.txt`）と descript を置き、在りかを返す。
fn ghost(root: &TempPath, readme: Option<&[u8]>, descript: &str) -> (PathBuf, PathBuf) {
    let dir = root.child("ghost");
    let readme_path = dir.join("readme.txt");
    if let Some(bytes) = readme {
        write(&readme_path, bytes);
    }
    let descript_path = dir.join("ghost").join("master").join("descript.txt");
    write(&descript_path, descript.as_bytes());
    (readme_path, descript_path)
}

fn package(root: &TempPath, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let dir = root.child(name);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, bytes) in files {
        write(&dir.join(file), bytes);
    }
    dir
}

fn sources(
    ghost: (PathBuf, PathBuf),
    shell_dir: Option<PathBuf>,
    balloon_dir: Option<PathBuf>,
) -> ReadmeSources {
    ReadmeSources {
        title: "テスト の説明書".to_owned(),
        ghost: ghost.0,
        ghost_descript: ghost.1,
        shell_dir,
        balloon_dir,
    }
}

#[test]
fn describe_orders_ghost_shell_balloon_with_fixed_headings_and_no_copy_button() {
    let d = describe(
        "名前 の説明書".to_owned(),
        vec![
            (Kind::Balloon, read("b")),
            (Kind::Ghost, read("g")),
            (Kind::Shell, read("s")),
        ],
    );
    assert_eq!(d.title, "名前 の説明書");
    assert_eq!(headings(&d), ["ゴースト", "シェル", "バルーン"]);
    assert_eq!(texts(&d), ["g", "s", "b"]);
    assert!(d.tabs.iter().all(|t| t.copy.is_none()));
}

#[test]
fn describe_makes_tabs_only_for_the_files_given() {
    let d = describe(
        "t".to_owned(),
        vec![(Kind::Ghost, read("g")), (Kind::Balloon, read("b"))],
    );
    assert_eq!(headings(&d), ["ゴースト", "バルーン"]);
}

#[test]
fn describe_keeps_an_unreadable_tab_with_a_short_note() {
    let d = describe(
        "t".to_owned(),
        vec![
            (
                Kind::Ghost,
                LoadedFile::Unreadable {
                    file_name: "readme.txt".to_owned(),
                },
            ),
            (Kind::Shell, read("s")),
        ],
    );
    assert_eq!(
        texts(&d),
        [
            "readme.txt を読めませんでした。理由は areka の記録にあります。",
            "s"
        ]
    );
}

#[test]
fn load_reads_sjis_utf8_and_bom_per_package() {
    let root = TempPath::new("readme-load-charsets");
    let mut sjis = SJIS_AIU.to_vec();
    sjis.extend_from_slice(b"\r\n");
    let g = ghost(
        &root,
        Some(&sjis),
        "charset,UTF-8\nreadme.charset,Shift_JIS\n",
    );
    let shell = package(&root, "shell", &[("readme.txt", "かきく".as_bytes())]);
    let mut bom = b"\xef\xbb\xbf".to_vec();
    bom.extend_from_slice("さしす".as_bytes());
    let balloon = package(&root, "balloon", &[("readme.txt", &bom)]);

    let (d, events) = capture(|| load(&sources(g, Some(shell), Some(balloon))));

    assert_eq!(d.title, "テスト の説明書");
    assert_eq!(headings(&d), ["ゴースト", "シェル", "バルーン"]);
    assert_eq!(texts(&d), ["あいう\n", "かきく", "さしす"]);
    let loaded = named(&events, "readme_window_loaded");
    assert_eq!(loaded.len(), 1, "{events:?}");
    assert_eq!(loaded[0].level, tracing::Level::DEBUG);
    assert_eq!(loaded[0].field("tabs"), Some("3"));
    assert_eq!(
        loaded[0].field("bytes"),
        Some(
            (sjis.len() + "かきく".len() + bom.len())
                .to_string()
                .as_str()
        )
    );
    assert!(loaded[0].field("elapsed_ms").is_some());
    assert!(events.iter().all(|e| e.level != tracing::Level::WARN));
}

#[test]
fn load_falls_back_to_readme_md_as_plain_text_and_skips_packages_without_readme() {
    let root = TempPath::new("readme-load-md");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    let shell = package(&root, "shell", &[("readme.md", b"# title\n*x*")]);
    let balloon = package(&root, "balloon", &[("descript.txt", b"charset,UTF-8\n")]);

    let d = load(&sources(g, Some(shell), Some(balloon)));

    assert_eq!(headings(&d), ["ゴースト", "シェル"]);
    assert_eq!(texts(&d), ["g", "# title\n*x*"]);
}

#[test]
fn load_without_shell_or_balloon_folder_has_only_the_ghost_tab() {
    let root = TempPath::new("readme-load-ghost-only");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");

    let d = load(&sources(g, None, None));

    assert_eq!(headings(&d), ["ゴースト"]);
}

#[test]
fn load_logs_an_unknown_charset_name_and_reads_by_the_fallback() {
    let root = TempPath::new("readme-load-unknown");
    let g = ghost(&root, Some(SJIS_AIU), "charset,UTF-8\n");
    let shell = package(
        &root,
        "shell",
        &[
            (
                "descript.txt",
                b"charset,UTF-8\nreadme.charset,no-such-code\n",
            ),
            ("readme.txt", "かきく".as_bytes()),
        ],
    );
    let shell_descript = shell.join("descript.txt");

    let (d, events) = capture(|| load(&sources(g, Some(shell), None)));

    assert_eq!(texts(&d), ["あいう", "かきく"]);
    let unknown = named(&events, "readme_window_charset_unknown");
    assert_eq!(unknown.len(), 1, "{events:?}");
    assert_eq!(unknown[0].level, tracing::Level::WARN);
    assert_eq!(unknown[0].field_str("kind"), Some("shell"));
    assert_eq!(unknown[0].field_str("label"), Some("no-such-code"));
    assert_eq!(
        unknown[0].field("descript"),
        Some(shell_descript.display().to_string().as_str())
    );
}

#[test]
fn load_logs_lossy_decoding_with_path_and_encoding() {
    let root = TempPath::new("readme-load-lossy");
    let mut bytes = SJIS_AIU.to_vec();
    bytes.push(0xff);
    let g = ghost(
        &root,
        Some(&bytes),
        "charset,UTF-8\nreadme.charset,Shift_JIS\n",
    );
    let path = g.0.clone();

    let (d, events) = capture(|| load(&sources(g, None, None)));

    assert!(plain(&d.tabs[0].body).starts_with("あいう"));
    assert!(plain(&d.tabs[0].body).contains('\u{fffd}'));
    let lossy = named(&events, "readme_window_decode_lossy");
    assert_eq!(lossy.len(), 1, "{events:?}");
    assert_eq!(lossy[0].level, tracing::Level::WARN);
    assert_eq!(lossy[0].field_str("kind"), Some("ghost"));
    assert_eq!(lossy[0].field_str("encoding"), Some("Shift_JIS"));
    assert_eq!(
        lossy[0].field("path"),
        Some(path.display().to_string().as_str())
    );
}

#[test]
fn load_keeps_an_unreadable_file_as_a_note_tab_and_logs_it() {
    let root = TempPath::new("readme-load-unreadable");
    let g = ghost(&root, None, "charset,UTF-8\n");
    let path = g.0.clone();
    let shell = package(&root, "shell", &[("readme.txt", b"s")]);

    let (d, events) = capture(|| load(&sources(g, Some(shell), None)));

    assert_eq!(headings(&d), ["ゴースト", "シェル"]);
    assert_eq!(
        texts(&d),
        [
            "readme.txt を読めませんでした。理由は areka の記録にあります。",
            "s"
        ]
    );
    let unreadable = named(&events, "readme_window_unreadable");
    assert_eq!(unreadable.len(), 1, "{events:?}");
    assert_eq!(unreadable[0].level, tracing::Level::ERROR);
    assert_eq!(unreadable[0].field_str("kind"), Some("ghost"));
    assert_eq!(
        unreadable[0].field("path"),
        Some(path.display().to_string().as_str())
    );
    assert!(unreadable[0].field("error").is_some());
}

#[test]
fn load_reads_a_large_file_whole() {
    let root = TempPath::new("readme-load-large");
    let line = "説明書の一行。\n";
    let body = line.repeat(1024 * 1024 / line.len() + 1);
    let g = ghost(&root, Some(body.as_bytes()), "charset,UTF-8\n");

    let d = load(&sources(g, None, None));

    assert!(body.len() > 1024 * 1024);
    assert_eq!(plain(&d.tabs[0].body), body);
}

#[test]
fn spawn_sends_the_description_over_the_channel() {
    let root = TempPath::new("readme-load-spawn");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    let (tx, rx) = waking_channel();

    spawn(7u32, sources(g, None, None), tx).expect("thread starts");

    let (key, d) = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the loader sends its result");
    assert_eq!(key, 7);
    assert_eq!(texts(&d), ["g"]);
}

#[test]
fn a_panicking_load_still_sends_an_empty_description_and_logs_it() {
    let s = sources(
        (PathBuf::from("readme.txt"), PathBuf::from("descript.txt")),
        None,
        None,
    );
    let (description, events) = capture(|| load_or_empty(&s, |_| panic!("boom")));
    assert!(description.tabs.is_empty());
    assert_eq!(description.title, s.title);
    assert_eq!(named(&events, "readme_window_load_panicked").len(), 1);
}
