//! バルーンのキー `line_break`・`hanging_punctuation` の生文字列転記のテスト。

use super::parse::{parse, parse_str};
use super::parse_tests::map;

/// `descript.txt` の値は、大文字も並びもそのまま転記される。
#[test]
fn descript_values_are_transcribed_raw() {
    let got = parse_str(
        "line_break,Strict\nhanging_punctuation,first,allow-end",
        None,
    );

    assert_eq!(got.line_break_raw(), Some("Strict"));
    assert_eq!(got.hanging_punctuation_raw(), Some("first,allow-end"));
}

/// 面ごとの定義は `descript.txt` より優先し、書いていないキーは `descript.txt` のまま残る。
#[test]
fn image_layer_overrides_descript() {
    let descript = map(&[
        ("line_break", "normal"),
        ("hanging_punctuation", "allow-end"),
    ]);

    let both = map(&[("line_break", "loose"), ("hanging_punctuation", "none")]);
    let got = parse(&descript, Some(&both));
    assert_eq!(got.line_break_raw(), Some("loose"));
    assert_eq!(got.hanging_punctuation_raw(), Some("none"));

    let got = parse(&descript, Some(&map(&[("origin.x", "4")])));
    assert_eq!(got.line_break_raw(), Some("normal"));
    assert_eq!(got.hanging_punctuation_raw(), Some("allow-end"));
}

/// シェル内バルーンの `balloon.*` ブレスの本体も、同じ値で転記される。
#[test]
fn brace_body_is_transcribed() {
    let body = "origin.x,4\nline_break,strict\nhanging_punctuation,allow-end\nfont.height,28";
    let got = parse_str(body, None);

    assert_eq!(got.line_break_raw(), Some("strict"));
    assert_eq!(got.hanging_punctuation_raw(), Some("allow-end"));
}

/// 同じキーを 2 回書くと後の行が勝つ。
#[test]
fn last_line_wins() {
    let got = parse_str(
        "line_break,loose\nhanging_punctuation,none\nline_break,strict\nhanging_punctuation,allow-end",
        None,
    );

    assert_eq!(got.line_break_raw(), Some("strict"));
    assert_eq!(got.hanging_punctuation_raw(), Some("allow-end"));
}

/// 書いていなければ `None`。
#[test]
fn missing_keys_are_none() {
    let got = parse_str("origin.x,4", None);

    assert_eq!(got.line_break_raw(), None);
    assert_eq!(got.hanging_punctuation_raw(), None);
}
