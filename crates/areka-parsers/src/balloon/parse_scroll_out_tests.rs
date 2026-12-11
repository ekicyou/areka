//! バルーンのキー `text_scroll_out` の生文字列転記のテスト。

use super::super::parse_tests::map;
use super::{parse, parse_str};

/// `descript.txt` の `text_scroll_out,fade,300` は `,` でつながった生文字列 `fade,300` で転記される。
#[test]
fn descript_text_scroll_out_is_transcribed_raw() {
    let got = parse_str("text_scroll_out,fade,300", None);

    assert_eq!(got.text_scroll_out_raw(), Some("fade,300"));
    assert_eq!(
        parse_str("text_scrollout,fade,300", None).text_scroll_out_raw(),
        None
    );
}

/// `balloon.*` ブレスの本体の同じ行も、同じ値で転記される。
#[test]
fn brace_body_text_scroll_out_matches_descript() {
    let body = "origin.x,4\ntext_scroll_out,fade,300\nfont.height,28";

    assert_eq!(
        parse_str(body, None).text_scroll_out_raw(),
        Some("fade,300")
    );
}

/// キー無しは無い値（`None`）で、`text_scroll_out,none` の宣言とは区別される。
#[test]
fn missing_key_is_none_and_distinct_from_declared_none() {
    assert_eq!(parse_str("origin.x,4", None).text_scroll_out_raw(), None);
    assert_eq!(
        parse_str("text_scroll_out,none", None).text_scroll_out_raw(),
        Some("none")
    );
}

/// 面別上書き層は descript 基層より後勝ちになる。
#[test]
fn image_layer_overrides_descript() {
    let descript = map(&[("text_scroll_out", "fade")]);
    let image = map(&[("text_scroll_out", "none")]);

    assert_eq!(
        parse(&descript, Some(&image)).text_scroll_out_raw(),
        Some("none")
    );
}
