use std::path::{Path, PathBuf};
use std::time::Duration;

use areka_reactor::{Block, BlockBody};
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use wintf::ecs::world::waking_channel;

use super::*;

const SJIS_AIU: &[u8] = b"\x82\xa0\x82\xa2\x82\xa4";

fn read(text: &str) -> LoadedFile {
    LoadedFile::Read {
        body: TabBody::Plain(text.to_owned()),
        file_name: "readme.txt".to_owned(),
        encoding: "UTF-8",
    }
}

fn plain(body: &TabBody) -> &str {
    match body {
        TabBody::Plain(text) => text,
        TabBody::Blocks(blocks) => panic!("塊の列: {blocks:?}"),
    }
}

fn blocks(body: &TabBody) -> &[Block] {
    match body {
        TabBody::Blocks(blocks) => blocks,
        TabBody::Plain(text) => {
            let head: String = text.chars().take(100).collect();
            panic!("字のまま: {head}");
        }
    }
}

/// 塊を短い字で並べる。
fn shown(body: &TabBody) -> Vec<String> {
    let one = |block: &Block| match &block.body {
        BlockBody::Text(runs) => {
            let text: String = runs.iter().map(|run| run.text.as_str()).collect();
            format!("{}{text}", "#".repeat(block.heading.into()))
        }
        BlockBody::Image(image) => format!("image:{}", image.name),
        other => format!("{other:?}"),
    };
    blocks(body).iter().map(one).collect()
}

fn headings(d: &TextWindowDescription) -> Vec<&str> {
    d.tabs.iter().map(|t| t.heading.as_str()).collect()
}

fn texts(d: &TextWindowDescription) -> Vec<&str> {
    d.tabs.iter().map(|t| plain(&t.body)).collect()
}

fn statuses(d: &TextWindowDescription) -> Vec<&str> {
    d.tabs
        .iter()
        .map(|t| t.status.as_deref().unwrap_or("(無し)"))
        .collect()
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

/// 幅 3・高さ 2 の JPEG の見出し。`tail` は見出しの後の中身。
fn jpeg(tail: &[u8]) -> Vec<u8> {
    let mut bytes = b"\xff\xd8\xff\xc0\x00\x0b\x08\x00\x02\x00\x03\x01\x01\x11\x00".to_vec();
    bytes.extend_from_slice(tail);
    bytes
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
fn the_file_name_decides_between_blocks_and_plain_text() {
    let root = TempPath::new("readme-load-md");
    let written = "# title\n*x* <b>y</b> [a](http://a)";
    let g = ghost(&root, Some(written.as_bytes()), "charset,UTF-8\n");
    let shell = package(&root, "shell", &[("readme.md", b"# title\n*x*")]);
    let balloon = package(&root, "balloon", &[("README.Markdown", b"# title\n*x*")]);
    write(
        &balloon.join("descript.txt"),
        b"charset,UTF-8\nreadme,README.Markdown\n",
    );

    let (d, events) = capture(|| load(&sources(g, Some(shell), Some(balloon))));

    assert_eq!(plain(&d.tabs[0].body), written);
    assert_eq!(shown(&d.tabs[1].body), ["#title", "x"]);
    assert_eq!(shown(&d.tabs[2].body), ["#title", "x"]);
    assert!(
        events
            .iter()
            .all(|e| !e.field_str("event").unwrap().starts_with("readme_markdown")),
        "{events:?}"
    );
}

#[test]
fn packages_without_a_readme_get_no_tab() {
    let root = TempPath::new("readme-load-none");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    let balloon = package(&root, "balloon", &[("descript.txt", b"charset,UTF-8\n")]);

    let d = load(&sources(g, None, Some(balloon)));

    assert_eq!(headings(&d), ["ゴースト"]);
}

#[test]
fn a_markdown_readme_becomes_headings_and_pictures_after_decoding() {
    let root = TempPath::new("readme-load-blocks");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    let text = "# ふたりの名前\r\n\r\n![表紙](cover.jpg)\r\n\r\n短い紹介。\r\n\r\n## 入れ方\r\n";
    let bom = [b"\xef\xbb\xbf", text.as_bytes()].concat();
    let named_charset = format!("charset,UTF-8\r\n{text}");
    for (name, readme) in [("bom", &bom[..]), ("charset", named_charset.as_bytes())] {
        let shell = package(
            &root,
            name,
            &[("readme.md", readme), ("cover.jpg", &jpeg(b""))],
        );
        let d = load(&sources(g.clone(), Some(shell), None));
        assert_eq!(
            shown(&d.tabs[1].body),
            ["#ふたりの名前", "image:表紙", "短い紹介。", "##入れ方"],
            "{name}"
        );
    }
}

#[test]
fn a_changed_picture_alone_changes_the_description() {
    let root = TempPath::new("readme-load-picture");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    let shell = package(
        &root,
        "shell",
        &[("readme.md", b"![](a.jpg)"), ("a.jpg", &jpeg(b"1"))],
    );
    let picture = shell.join("a.jpg");
    let s = sources(g, Some(shell), None);

    let first = load(&s);
    assert_eq!(shown(&first.tabs[1].body), ["image:a.jpg"]);
    assert_eq!(load(&s), first);
    write(&picture, &jpeg(b"2"));
    assert_ne!(load(&s), first);
}

#[test]
fn what_markdown_left_out_is_logged_with_kind_and_path() {
    let root = TempPath::new("readme-load-report");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    let deep = format!("{}<b>a</b>\n\n<!-- 閉じない", "> ".repeat(17));
    let shell = package(&root, "shared", &[("readme.md", deep.as_bytes())]);
    let path = shell.join("readme.md").display().to_string();

    let (_, events) = capture(|| load(&sources(g, Some(shell.clone()), Some(shell))));

    for (name, level, field, value) in [
        (
            "readme_markdown_cut",
            tracing::Level::WARN,
            "limits",
            "unclosed_html",
        ),
        (
            "readme_markdown_too_deep",
            tracing::Level::WARN,
            "path",
            path.as_str(),
        ),
        (
            "readme_markdown_html_dropped",
            tracing::Level::INFO,
            "count",
            "3",
        ),
    ] {
        let found = named(&events, name);
        let kinds: Vec<_> = found.iter().map(|e| e.field_str("kind")).collect();
        assert_eq!(kinds, [Some("shell"), Some("balloon")], "{name}");
        for event in found {
            assert_eq!(event.level, level, "{name}");
            assert_eq!(event.field("path"), Some(path.as_str()), "{name}");
            assert_eq!(event.field(field), Some(value), "{name}");
        }
    }
}

#[test]
fn a_line_prefix_too_wide_shows_the_text_as_written_with_a_note() {
    let root = TempPath::new("readme-load-prefix");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    let written = format!("# 題\n{}a", ">".repeat(257));
    let shell = package(&root, "shell", &[("readme.md", written.as_bytes())]);
    let path = shell.join("readme.md").display().to_string();

    let (d, events) = capture(|| load(&sources(g, Some(shell), None)));

    assert_eq!(
        plain(&d.tabs[1].body),
        format!("{NOT_MARKDOWN}{written}").as_str()
    );
    let refused = named(&events, "readme_markdown_refused");
    assert_eq!(refused.len(), 1, "{events:?}");
    assert_eq!(refused[0].level, tracing::Level::WARN);
    assert_eq!(refused[0].field_str("kind"), Some("shell"));
    assert_eq!(refused[0].field("path"), Some(path.as_str()));
    assert_eq!(refused[0].field_str("reason"), Some("line_prefix"));
}

#[test]
fn a_panic_in_markdown_shows_the_text_as_written_and_logs_the_reason() {
    type Payload = Box<dyn std::any::Any + Send>;
    let cases: [(Payload, &str); 3] = [
        (Box::new("boom"), "boom"),
        (Box::new(5), "<non-string payload>"),
        (Box::new("長".repeat(1000)), &"長".repeat(200)),
    ];
    for (payload, detail) in cases {
        let text = "# 題".to_owned();
        let (body, events) = capture(|| {
            markdown_body(Kind::Balloon, Path::new("b/readme.md"), text, |_| {
                std::panic::resume_unwind(payload)
            })
        });
        assert_eq!(plain(&body), format!("{NOT_MARKDOWN}# 題"));
        let failed = named(&events, "readme_markdown_failed");
        assert_eq!(failed.len(), 1, "{events:?}");
        assert_eq!(failed[0].level, tracing::Level::ERROR);
        assert_eq!(failed[0].field_str("kind"), Some("balloon"));
        assert_eq!(failed[0].field("path"), Some("b/readme.md"));
        assert_eq!(failed[0].field("detail"), Some(detail));
        assert!(named(&events, "readme_markdown_refused").is_empty());
    }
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
fn the_status_has_the_name_as_in_the_folder_and_the_encoding_read() {
    let root = TempPath::new("readme-load-status");
    let mut g = ghost(
        &root,
        None,
        "charset,UTF-8\nreadme,docs/manual.txt\nreadme.charset,sjis\n",
    );
    let ghost_dir = g.0.parent().unwrap().to_owned();
    write(&ghost_dir.join("docs").join("Manual.TXT"), SJIS_AIU);
    g.0 = ghost_dir.join("docs/manual.txt");
    let shell = package(&root, "shell", &[("README.md", b"# a")]);
    let balloon = package(
        &root,
        "balloon",
        &[("お読みください.TXT", b"charset,EUC-JP\na")],
    );

    let d = load(&sources(g, Some(shell), Some(balloon)));

    assert_eq!(
        statuses(&d),
        [
            "Manual.TXT\u{3000}Shift_JIS",
            "README.md\u{3000}UTF-8",
            "お読みください.TXT\u{3000}EUC-JP"
        ]
    );
    assert_eq!(shown(&d.tabs[1].body), ["#a"]);
}

#[test]
fn an_unreadable_tab_has_only_the_name_in_its_status() {
    let root = TempPath::new("readme-load-status-unreadable");
    let g = ghost(&root, None, "charset,UTF-8\n");
    // フォルダはファイルとして読めないので、在るのに読めない説明書の代わりになる。
    std::fs::create_dir(g.0.with_file_name("ReadMe.TXT")).unwrap();
    assert_eq!(
        statuses(&load(&sources(g, None, None))),
        ["ReadMe.TXT"],
        "在るとおりの綴り"
    );

    let gone = (root.child("none").join("readme.txt"), root.child("d.txt"));
    let (d, events) = capture(|| load(&sources(gone, None, None)));
    assert_eq!(statuses(&d), ["readme.txt"], "一覧を読めなければ探した綴り");
    assert_eq!(named(&events, "readme_window_dir_unlisted").len(), 1);
}

#[test]
fn a_name_that_differs_only_by_width_is_another_file() {
    let root = TempPath::new("readme-load-status-width");
    let g = ghost(&root, Some(b"g"), "charset,UTF-8\n");
    write(&g.0.with_file_name("ＲＥＡＤＭＥ.txt"), b"x");
    let d = load(&sources(g, None, None));
    assert_eq!(statuses(&d), ["readme.txt\u{3000}UTF-8"]);
}

#[test]
fn an_unknown_charset_on_the_first_line_is_logged_with_a_quoted_label() {
    let root = TempPath::new("readme-load-first-line");
    let g = ghost(&root, Some(b"charset,\ng"), "charset,UTF-8\n");
    let ghost_path = g.0.display().to_string();
    let shell = package(&root, "shell", &[("readme.md", b"charset,no-such\n# a")]);
    let shell_path = shell.join("readme.md").display().to_string();
    let long = format!("charset,{}", "長".repeat(1000));
    let balloon = package(&root, "balloon", &[("readme.txt", long.as_bytes())]);

    let (d, events) = capture(|| load(&sources(g, Some(shell), Some(balloon))));

    assert_eq!(plain(&d.tabs[0].body), "g");
    assert_eq!(shown(&d.tabs[1].body), ["#a"]);
    let unknown = named(&events, "readme_first_line_charset_unknown");
    assert_eq!(unknown.len(), 3, "{events:?}");
    assert!(unknown.iter().all(|e| e.level == tracing::Level::WARN));
    assert_eq!(unknown[0].field_str("kind"), Some("ghost"));
    assert_eq!(unknown[0].field("path"), Some(ghost_path.as_str()));
    assert_eq!(unknown[0].field("label"), Some("\"\""));
    assert_eq!(unknown[1].field_str("kind"), Some("shell"));
    assert_eq!(unknown[1].field("path"), Some(shell_path.as_str()));
    assert_eq!(unknown[1].field("label"), Some("\"no-such\""));
    assert_eq!(
        unknown[2].field_str("label"),
        Some("長".repeat(200).as_str())
    );
}

#[test]
fn a_readme_key_without_its_file_is_logged_once_for_each_kind() {
    let root = TempPath::new("readme-load-key-missing");
    let g = ghost(&root, Some(b"g"), "");
    write(
        &g.1,
        b"charset,Shift_JIS\nReadMe,sub\\\x82\xa0.txt\nreadme.charset,UTF-8\n",
    );
    let shell = package(
        &root,
        "shell",
        &[
            ("descript.txt", b"readme, manual.txt \n"),
            ("readme.md", b"s"),
        ],
    );
    let balloon = package(
        &root,
        "balloon",
        &[
            ("descript.txt", b"readme,..\\shell\\readme.md\n"),
            ("README", b"b"),
        ],
    );
    let s = sources(g, Some(shell), Some(balloon));

    let (_, events) = capture(|| load(&s));

    let missing = named(&events, "readme_key_missing");
    assert!(missing.iter().all(|e| e.level == tracing::Level::WARN));
    let fields: Vec<_> = missing
        .iter()
        .map(|e| ["kind", "written", "chosen"].map(|name| e.field_str(name).unwrap()))
        .collect();
    assert_eq!(
        fields,
        [
            ["ghost", "sub\\あ.txt", "readme.txt"],
            ["shell", "manual.txt", "readme.md"],
            ["balloon", "..\\shell\\readme.md", "README"],
        ]
    );
}

#[test]
fn a_readme_key_that_is_empty_absent_or_points_to_the_chosen_file_is_not_logged() {
    let root = TempPath::new("readme-load-key-present");
    for (i, (key, chosen)) in [
        ("", "readme.txt"),
        ("readme,\n", "readme.txt"),
        ("readme, \n", "readme.txt"),
        ("readme,Manual.TXT\n", "Manual.TXT"),
        ("readme,docs/a.txt\n", "docs\\a.txt"),
        ("readme,docs\\a.txt\n", "docs/a.txt"),
        ("readme,./a.txt\n", "./a.txt"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut g = ghost(&root, None, key);
        g.0 = g.0.parent().unwrap().join(chosen);
        write(&g.0, b"g");
        let shell = package(
            &root,
            &format!("shell{i}"),
            &[
                ("descript.txt", b"readme,.\\README.txt\n"),
                ("readme.txt", b"s"),
            ],
        );
        let balloon = package(&root, &format!("balloon{i}"), &[("readme.txt", b"b")]);
        let (d, events) = capture(|| load(&sources(g, Some(shell), Some(balloon))));
        assert_eq!(d.tabs.len(), 3, "{key:?}");
        assert!(
            named(&events, "readme_key_missing").is_empty(),
            "{key:?}: {events:?}"
        );
    }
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
