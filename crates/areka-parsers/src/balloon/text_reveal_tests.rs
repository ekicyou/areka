//! バルーンのキー `text_reveal` の生文字列転記のテスト。

use super::parse::{parse, parse_str};
use super::parse_tests::map;

/// `descript.txt` の `text_reveal,fade,150` は `,` でつながった生文字列 `fade,150` で転記される。
#[test]
fn descript_text_reveal_is_transcribed_raw() {
    let got = parse_str("text_reveal,fade,150", None);

    assert_eq!(got.text_reveal_raw(), Some("fade,150"));
}

/// `balloon.*` ブレスの本体の同じ行も、同じ値で転記される。
#[test]
fn brace_body_text_reveal_matches_descript() {
    let body = "origin.x,4\ntext_reveal,fade,150\nfont.height,28";

    assert_eq!(parse_str(body, None).text_reveal_raw(), Some("fade,150"));
    assert_eq!(
        parse_str(body, None).text_reveal_raw(),
        parse_str("text_reveal,fade,150", None).text_reveal_raw(),
    );
}

/// キー無しは無い値（`None`）で、`text_reveal,none` の宣言とは区別される。
#[test]
fn missing_key_is_none_and_distinct_from_declared_none() {
    assert_eq!(parse_str("origin.x,4", None).text_reveal_raw(), None);
    assert_eq!(
        parse_str("text_reveal,none", None).text_reveal_raw(),
        Some("none")
    );
}

/// 面別上書き層は descript 基層より後勝ちになる。
#[test]
fn image_layer_overrides_descript() {
    let descript = map(&[("text_reveal", "fade")]);
    let image = map(&[("text_reveal", "none")]);

    assert_eq!(
        parse(&descript, Some(&image)).text_reveal_raw(),
        Some("none")
    );
}
