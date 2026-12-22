//! 読む前の支度（大きさでの切り方・行の頭の幅・太字の印）のテスト。

use std::time::{Duration, Instant};

use super::{MARK, MAX_TEXT_BYTES, TextEnd, prepare};

/// 支度の後の文。印は見えるように `|` で書く。
fn marked(text: &str) -> String {
    let (text, end) = prepare(text).expect("幅は上限の内");
    assert_eq!(end, TextEnd::Whole);
    text.replace(MARK, "|")
}

fn cut(text: &str) -> (usize, TextEnd) {
    let (text, end) = prepare(text).expect("幅は上限の内");
    (text.len(), end)
}

fn refused(text: &str) -> bool {
    prepare(text).is_none()
}

#[test]
fn text_up_to_the_limit_is_kept_whole() {
    let text = "a".repeat(MAX_TEXT_BYTES);
    assert_eq!(cut(&text), (MAX_TEXT_BYTES, TextEnd::Whole));
}

#[test]
fn text_over_the_limit_is_cut_at_the_last_blank() {
    for blank in [" ", "\n", "\u{3000}"] {
        let head = "a ".repeat(100) + &"a".repeat(MAX_TEXT_BYTES - 1000);
        let text = format!("{head}{blank}{}", "a".repeat(2000));
        assert_eq!(cut(&text), (head.len(), TextEnd::AtBlank), "{blank:?}");
    }
}

#[test]
fn the_search_for_a_blank_goes_back_four_kib_at_most() {
    let with_blank_at = |at: usize| {
        let mut text = "a".repeat(MAX_TEXT_BYTES + 1);
        text.replace_range(at..=at, " ");
        text
    };
    let farthest = MAX_TEXT_BYTES - 4096;
    assert_eq!(cut(&with_blank_at(farthest)), (farthest, TextEnd::AtBlank));
    assert_eq!(
        cut(&with_blank_at(farthest - 1)),
        (MAX_TEXT_BYTES, TextEnd::MidWord)
    );
}

#[test]
fn a_long_line_without_blanks_is_cut_between_characters() {
    // 1 MiB は 3 で割り切れないので、上限は「あ」の途中に当たる。
    let text = "あ".repeat(MAX_TEXT_BYTES / 3 + 1);
    assert_eq!(cut(&text), (MAX_TEXT_BYTES / 3 * 3, TextEnd::MidWord));
}

#[test]
fn a_line_prefix_of_256_is_read_and_257_is_refused() {
    let shapes: [(&str, String); 7] = [
        ("引用", ">".repeat(256)),
        ("箇条書き", "- ".repeat(128)),
        ("記号の種類", "* + ".repeat(64)),
        ("番号", "123456789. 1) ".repeat(18) + "1.  "),
        ("字下げ", " ".repeat(256)),
        ("タブ", "\t".repeat(64)),
        ("脚注の後", format!("[^1]:{}", ">".repeat(255))),
    ];
    for (name, prefix) in shapes {
        assert!(!refused(&format!("{prefix}a")), "{name}");
        assert!(refused(&format!("{prefix}>a")), "{name}");
    }
}

#[test]
fn piled_up_indentation_is_refused_once_a_line_gets_too_wide() {
    let piled = |levels: usize| -> String {
        (0..levels)
            .map(|level| format!("{}- a\n", "  ".repeat(level)))
            .collect()
    };
    // 最後の行の幅は、字下げ 2 ×（段 − 1）に記号と空白の 2 を足した数。
    assert!(!refused(&piled(128)));
    assert!(refused(&piled(129)));
}

#[test]
fn every_line_is_measured_whatever_ends_it() {
    let wide = ">".repeat(257);
    for before in ["a\n", "a\r\n", "a\r", "\n\n"] {
        assert!(refused(&format!("{before}{wide}")), "{before:?}");
    }
}

#[test]
fn a_marker_at_the_end_of_a_line_counts() {
    let blanks = " ".repeat(256);
    for marker in ["-", "+", "*", "1.", "1)"] {
        assert!(refused(&format!("{blanks}{marker}")), "{marker}");
        assert!(refused(&format!("{blanks}{marker}\r\na")), "{marker}");
    }
}

#[test]
fn characters_that_do_not_nest_end_the_prefix() {
    let blanks = " ".repeat(256);
    for text in [
        "-a",
        "**a**",
        "1.a",
        "1234567890. a",
        "1",
        "[a]: >",
        "[^a] >",
    ] {
        assert!(!refused(&format!("{blanks}{text}")), "{text}");
    }
    assert!(!refused(&format!("a{}", ">".repeat(300))));
}

#[test]
fn a_footnote_name_may_hold_an_escaped_bracket() {
    let wide = ">".repeat(257);
    assert!(refused(&format!(r"[^a\]: b]: {wide}")));
}

#[test]
fn blanks_the_parser_skips_after_a_footnote_name_do_not_end_the_prefix() {
    let wide = ">".repeat(257);
    for blank in ["\x0b", "\x0c"] {
        assert!(refused(&format!("[^a]:{blank}{wide}")), "{blank:?}");
    }
}

#[test]
fn the_mark_character_cannot_hide_a_wide_prefix() {
    assert!(refused(&format!("{MARK}{}", ">".repeat(257))));
}

#[test]
fn a_full_size_text_of_quote_signs_is_refused_within_a_second() {
    let text = ">".repeat(MAX_TEXT_BYTES);
    let started = Instant::now();
    assert!(refused(&text));
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn bold_next_to_brackets_and_punctuation_gets_a_mark() {
    for (written, expected) in [
        ("**「重要」**です", "**「重要」|**です"),
        ("これは**「重要」**", "これは**|「重要」**"),
        (
            "**「重要」**です。これは**「別」**です",
            "**「重要」|**です。これは**|「別」|**です",
        ),
        ("a**(b)**c", "a**|(b)|**c"),
    ] {
        assert_eq!(marked(written), expected);
    }
}

#[test]
fn stars_that_are_not_a_plain_pair_get_no_mark() {
    for text in [
        "2 ** 3",
        "これは**重要**です",
        "**「重要」** です",
        r"a\**「b",
        "a*「b」*c",
        "a***「b」***c",
        "「**「",
        "**",
        "",
    ] {
        assert_eq!(marked(text), text);
    }
}

#[test]
fn the_mark_character_written_in_the_text_is_dropped_first() {
    assert_eq!(marked("a\u{FDD0}b"), "ab");
    assert_eq!(marked("は*\u{FDD0}*「重要」"), "は**|「重要」");
}
