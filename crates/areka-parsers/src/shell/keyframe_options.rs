//! オプションの並びを名前と値に分け、element定義の行でキーフレームに属する欄の範囲を求める。

use std::ops::Range;

/// 名前つきのオプション 1 つ。値は、次の `--` で始まる欄の手前まで。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionWord {
    /// `--` を含む、書かれたままの綴り。
    pub name: String,
    pub values: Vec<String>,
}

/// これが 1 つも無い行では、キーフレームのオプションを 1 つも読まない。
const TRIGGERS: [&str; 3] = ["--name", KEYFRAME, "--transform-origin"];
const KEYFRAME: &str = "--keyframe";
const PLAY: [&str; 6] = [
    "--time",
    "--rate",
    "--delay",
    "--iteration-count",
    "--iteration-delay",
    "--fill-mode",
];
/// 定義の側だけで決まるもの。`--keyframe` の後ろでは、上書きできないものとして読む。
const DEFINITION_ONLY: [&str; 4] = ["--easing", "--composition", "--option", "--target"];

/// 欄が `--name`・`--keyframe`・`--transform-origin` のどれかか（英字の大小は問わない）。
pub(crate) fn is_trigger(field: &str) -> bool {
    TRIGGERS.iter().any(|name| field.eq_ignore_ascii_case(name))
}

/// `--` で始まる欄から、次の `--` で始まる欄の手前までの範囲（登場順）。
fn option_ranges<S: AsRef<str>>(fields: &[S]) -> Vec<Range<usize>> {
    let names: Vec<usize> = (0..fields.len())
        .filter(|&at| fields[at].as_ref().starts_with("--"))
        .collect();
    let ends = names.iter().skip(1).copied().chain([fields.len()]);
    names.iter().copied().zip(ends).map(|(a, b)| a..b).collect()
}

/// 欄の並びをオプションに分ける。最初の `--` より前の欄は含めない。
pub(crate) fn option_words(fields: &[String]) -> Vec<OptionWord> {
    option_ranges(fields)
        .into_iter()
        .map(|range| OptionWord {
            name: fields[range.start].clone(),
            values: fields[range.start + 1..range.end].to_vec(),
        })
        .collect()
}

/// element定義の行の座標より後ろの欄のうち、キーフレームのオプションに属する欄の範囲（登場順）。
pub(crate) fn element_keyframe_spans<S: AsRef<str>>(fields: &[S]) -> Vec<Range<usize>> {
    let is_in = |range: &Range<usize>, names: &[&str]| {
        let written = fields[range.start].as_ref();
        names.iter().any(|name| written.eq_ignore_ascii_case(name))
    };
    let mut ranges = option_ranges(fields);
    if !ranges.iter().any(|range| is_in(range, &TRIGGERS)) {
        return Vec::new();
    }
    let mut after_keyframe = false;
    ranges.retain(|range| {
        after_keyframe |= is_in(range, &[KEYFRAME]);
        is_in(range, &TRIGGERS)
            || is_in(range, &PLAY)
            || (after_keyframe && is_in(range, &DEFINITION_ONLY))
    });
    ranges
}

#[cfg(test)]
#[path = "keyframe_options_tests.rs"]
mod tests;
