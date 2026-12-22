//! 行き先の分け方・「文字（行き先）」の綴り・そのままの URL の探し方のテスト。

use std::time::{Duration, Instant};

use pulldown_cmark::LinkType;

use super::{Destination, bare_urls, label, sort, visible};

fn open(url: &str) -> Destination {
    Destination::Open(url.to_owned())
}

fn shown(path: &str) -> Destination {
    Destination::Shown(path.to_owned())
}

fn sorted(written: &str) -> Destination {
    sort(LinkType::Inline, written)
}

fn found(text: &str) -> Vec<&str> {
    bare_urls(text).into_iter().map(|at| &text[at]).collect()
}

#[test]
fn http_https_and_mailto_become_pressable() {
    for url in [
        "http://example.invalid",
        "https://example.invalid/a?b=c#d",
        "HTTPS://example.invalid/",
        "mailto:a@b.c",
        "https://例え.invalid/説明",
        "http://[::1]/",
    ] {
        assert_eq!(sorted(url), open(url), "{url}");
    }
}

#[test]
fn a_mail_autolink_gets_the_scheme() {
    assert_eq!(sort(LinkType::Email, "a@b.c"), open("mailto:a@b.c"));
}

#[test]
fn a_scheme_with_nothing_after_it_is_text_only() {
    for url in ["http://", "HTTPS://", "http:///", "mailto:"] {
        assert_eq!(sorted(url), Destination::TextOnly, "{url}");
    }
}

#[test]
fn a_relative_path_is_shown() {
    for path in ["readme.txt", "../doc/a b.md", "/a", "a#b"] {
        assert_eq!(sorted(path), shown(path), "{path}");
    }
    assert_eq!(sorted("a\u{202E}txt.exe"), shown("atxt.exe"));
    assert_eq!(sorted("説明\u{3000}書.md"), shown("説明\u{3000}書.md"));
}

#[test]
fn headings_files_and_other_schemes_are_text_only() {
    for written in [
        "#heading",
        "\u{200B}#heading",
        "file:///C:/a.txt",
        "C:\\a.txt",
        "javascript:alert(1)",
        "ftp://example.invalid/",
        "",
        "\u{200B}",
    ] {
        assert_eq!(sorted(written), Destination::TextOnly, "{written:?}");
    }
}

#[test]
fn an_invisible_character_makes_a_link_not_pressable() {
    for hidden in [
        ' ',
        '\n',
        '\t',
        '\0',
        '\u{7F}',
        '\u{A0}',
        '\u{AD}',
        '\u{34F}',
        '\u{61C}',
        '\u{115F}',
        '\u{17B4}',
        '\u{180B}',
        '\u{180E}',
        '\u{200B}',
        '\u{200F}',
        '\u{2028}',
        '\u{202E}',
        '\u{2060}',
        '\u{2066}',
        '\u{206F}',
        '\u{3000}',
        '\u{3164}',
        '\u{FE00}',
        '\u{FE0F}',
        '\u{FEFF}',
        '\u{FFA0}',
        '\u{FFF9}',
        '\u{FFFB}',
        '\u{1BCA0}',
        '\u{1D173}',
        '\u{E0000}',
        '\u{E0FFF}',
    ] {
        let url = format!("https://example.invalid/a{hidden}b");
        assert_eq!(sorted(&url), Destination::TextOnly, "{url:?}");
        let kept = match hidden {
            '\u{3000}' => "a\u{3000}b",
            ' ' | '\n' | '\t' | '\u{A0}' | '\u{2028}' => "a b",
            _ => "ab",
        };
        assert_eq!(visible(&format!("a{hidden}b")), kept, "{hidden:?}");
    }
}

#[test]
fn the_label_shows_the_text_and_the_destination() {
    let url = "https://example.invalid/";
    assert_eq!(
        label("配布 サイト", url),
        "配布 サイト（https://example.invalid/）"
    );
    assert_eq!(
        label("\u{202E}配布\u{200B}", url),
        "配布（https://example.invalid/）"
    );
    assert_eq!(label("説明", "readme.txt"), "説明（readme.txt）");
}

#[test]
fn the_label_keeps_the_word_boundaries() {
    let url = "https://example.invalid/";
    assert_eq!(
        label("foo\nbar", url),
        "foo bar（https://example.invalid/）"
    );
    assert_eq!(
        label("配布\u{3000}サイト", url),
        "配布\u{3000}サイト（https://example.invalid/）"
    );
}

#[test]
fn the_label_shows_the_same_or_missing_text_once() {
    let url = "https://example.invalid/";
    for text in [
        url,
        "https://example.invalid\u{200B}/",
        "\nhttps://example.invalid/\n",
        "",
        " ",
        "\n",
        "\u{3000}",
    ] {
        assert_eq!(label(text, url), url, "{text:?}");
    }
    for path in ["readme.txt", "説明\u{3000}書.md"] {
        assert_eq!(label(path, path), path);
    }
}

#[test]
fn a_bare_url_ends_before_what_a_url_cannot_hold() {
    let url = "http://example.invalid/a";
    for after in [
        " ）", "）", "です", "。", "\u{3000}", "\n", "\u{200B}", "<", ">", "\"", "\\", "^", "{",
        "|", "}", "`", ")", "]", ")b", "[^1]", "[注]", "[1]",
    ] {
        let text = format!("（{url}{after}");
        assert_eq!(found(&text), [url], "{text:?}");
    }
}

#[test]
fn a_bare_url_leaves_out_the_closing_punctuation() {
    let url = "https://example.invalid/a.b?c=d,e";
    for after in [".", ",", ":", ";", "!", "?", "?!...", ".)", ""] {
        let text = format!("見て{url}{after}");
        assert_eq!(found(&text), [url], "{text:?}");
    }
}

#[test]
fn every_bare_url_is_found_in_any_case() {
    assert_eq!(
        found("HTTP://a.b/、Https://c.d と http://e.f/http://g.h"),
        ["HTTP://a.b/", "Https://c.d", "http://e.f/http://g.h"]
    );
}

#[test]
fn what_is_not_a_bare_url_is_left_as_text() {
    for text in [
        "http://",
        "http://。",
        "http://...",
        "http:///",
        "http:/a",
        "ftp://a.b/",
        "://a.b",
        "ＨＴＴＰ://a.b",
        "mailto:a@b.c",
        "http://[::1]/",
    ] {
        assert!(found(text).is_empty(), "{text}");
    }
    assert_eq!(found("http://. http://a.b"), ["http://a.b"]);
}

#[test]
fn a_long_text_is_searched_in_one_pass() {
    let size = 1024 * 1024;
    for piece in ["http://", "http://.", "://", "http://a ", "h", "http://a.:"] {
        let text = piece.repeat(size / piece.len());
        let started = Instant::now();
        bare_urls(&text);
        assert!(started.elapsed() < Duration::from_secs(10), "{piece}");
    }
}
