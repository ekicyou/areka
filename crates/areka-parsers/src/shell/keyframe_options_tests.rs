//! オプションの並びの分け方と、キーフレームに属する欄の範囲の檻。

use super::{OptionWord, element_keyframe_spans, option_words};

fn fields(text: &str) -> Vec<String> {
    text.split(',').map(str::to_string).collect()
}

fn word(name: &str, values: &[&str]) -> OptionWord {
    OptionWord {
        name: name.to_string(),
        values: values.iter().map(|value| value.to_string()).collect(),
    }
}

/// 範囲に入る欄を、範囲ごとに `,` でつないだもの。
fn spanned(text: &str) -> Vec<String> {
    let fields = fields(text);
    element_keyframe_spans(&fields)
        .into_iter()
        .map(|span| fields[span].join(","))
        .collect()
}

#[test]
fn words_take_values_up_to_the_next_name() {
    assert_eq!(
        option_words(&fields("5,6,--Keyframe,A,,B,--delay,-1s,--name")),
        [
            word("--Keyframe", &["A", "", "B"]),
            word("--delay", &["-1s"]),
            word("--name", &[]),
        ]
    );
    assert_eq!(option_words(&fields("5,6")), []);
    assert_eq!(option_words(&[]), []);
}

#[test]
fn spans_are_empty_without_name_keyframe_or_transform_origin() {
    for text in [
        "",
        "--alpha,50,--foo,--time,5",
        "--time,1s,--rate,2,--delay,1s,--iteration-count,2,--iteration-delay,1s,--fill-mode,both",
        "--easing,linear,--target,x",
        "keyframe,A,--time,1s",
    ] {
        assert_eq!(spanned(text), [""; 0], "{text}");
    }
}

#[test]
fn each_trigger_brings_the_play_options_into_the_spans() {
    for trigger in ["--name,a", "--keyframe,A,B", "--transform-origin,50%,100%"] {
        for option in [
            "--time,1s",
            "--rate,2",
            "--delay,1s",
            "--iteration-count,2",
            "--iteration-delay,1s",
            "--fill-mode,both",
        ] {
            assert_eq!(spanned(&format!("{trigger},{option}")), [trigger, option]);
            assert_eq!(spanned(&format!("{option},{trigger}")), [option, trigger]);
        }
    }
}

#[test]
fn definition_only_options_are_spanned_only_after_the_first_keyframe() {
    for option in [
        "--easing,linear",
        "--composition,add",
        "--option,shared",
        "--target,x",
    ] {
        assert_eq!(
            spanned(&format!("{option},--keyframe,A,{option},--keyframe,B")),
            ["--keyframe,A", option, "--keyframe,B"]
        );
        assert_eq!(
            spanned(&format!("--name,a,{option},--transform-origin,0,0")),
            ["--name,a", "--transform-origin,0,0"]
        );
    }
}

#[test]
fn canonical_and_unknown_options_are_not_spanned() {
    assert_eq!(
        spanned("7,--keyframe,A,--alpha,128,--delay,1s,--clipping,1,2,3,4,--scaling,9,9,--foo,x"),
        ["--keyframe,A", "--delay,1s"]
    );
}

#[test]
fn span_names_are_ascii_case_insensitive() {
    assert_eq!(
        spanned("--KeyFrame,A,--DELAY,1s,--Easing,linear"),
        ["--KeyFrame,A", "--DELAY,1s", "--Easing,linear"]
    );
}
