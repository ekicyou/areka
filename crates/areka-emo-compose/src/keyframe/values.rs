//! キーフレームの対象・長さ・値と、値の読み手。

use super::number::{Unreadable, read_number, read_ratio};

/// 動かす軸。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axes {
    Both,
    X,
    Y,
}

/// キーフレームが動かす対象。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum KeyframeTarget {
    Translate(Axes),
    Scaling(Axes),
    Alpha,
    Rotate,
    Skew(Axes),
    Clipping,
    Image,
}

/// 長さの単位。`Ratio` は相手の幅か高さに対する割合で、`Length::value` は 1 が全部。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthUnit {
    Px,
    Em,
    Ratio,
}

/// 単位の付いた長さ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub value: f64,
    pub unit: LengthUnit,
}

/// 点の値。`Default` のほかの種類は `KeyframeTarget` で 1 つに決まる。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum KeyframeValue {
    /// 当てていないときの値。
    Default,
    Length(Length),
    LengthPair([Length; 2]),
    Ratio(f64),
    RatioPair([f64; 2]),
    Degrees(f64),
    DegreesPair([f64; 2]),
    /// 左・上・右・下。
    Edges([Length; 4]),
    /// 書かれた綴りのまま。
    Image(String),
}

/// `target` を使えない理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetFault {
    NotYetUsable,
    Unknown,
}

/// `target` の行を読む。`fields` は `target` の後ろの欄の全部。2 つ目の答えは使わなかった欄が在るか。
pub fn read_target(fields: &[&str]) -> Result<(KeyframeTarget, bool), TargetFault> {
    let (name, rest) = fields.split_first().ok_or(TargetFault::Unknown)?;
    let target = match name.to_ascii_lowercase().as_str() {
        "translate" => KeyframeTarget::Translate(Axes::Both),
        "translate-x" => KeyframeTarget::Translate(Axes::X),
        "translate-y" => KeyframeTarget::Translate(Axes::Y),
        "scaling" => KeyframeTarget::Scaling(Axes::Both),
        "scaling-x" => KeyframeTarget::Scaling(Axes::X),
        "scaling-y" => KeyframeTarget::Scaling(Axes::Y),
        "alpha" => KeyframeTarget::Alpha,
        "rotate" => KeyframeTarget::Rotate,
        "skew" => KeyframeTarget::Skew(Axes::Both),
        "skew-x" => KeyframeTarget::Skew(Axes::X),
        "skew-y" => KeyframeTarget::Skew(Axes::Y),
        "clipping" => KeyframeTarget::Clipping,
        "image" => KeyframeTarget::Image,
        "offset-distance" | "offset-distance-rotate" => return Err(TargetFault::NotYetUsable),
        _ => return Err(TargetFault::Unknown),
    };
    Ok((target, !rest.is_empty()))
}

/// 点の値を、`target` の決まりで読む。
pub fn read_value(target: &KeyframeTarget, text: &str) -> Result<KeyframeValue, Unreadable> {
    if text.eq_ignore_ascii_case("default") {
        return Ok(KeyframeValue::Default);
    }
    let length = |text: &str| read_length(text, true);
    match target {
        KeyframeTarget::Translate(Axes::Both) => {
            let zero = Length {
                value: 0.0,
                unit: LengthUnit::Px,
            };
            read_pair(text, length, |_| zero).map(KeyframeValue::LengthPair)
        }
        KeyframeTarget::Translate(_) => length(text).map(KeyframeValue::Length),
        KeyframeTarget::Scaling(Axes::Both) => {
            read_pair(text, read_ratio, |first| first).map(KeyframeValue::RatioPair)
        }
        KeyframeTarget::Scaling(_) => read_ratio(text).map(KeyframeValue::Ratio),
        KeyframeTarget::Alpha => match read_ratio(text)? {
            value if value > 1.0 && !text.ends_with('%') => Err(Unreadable),
            value => Ok(KeyframeValue::Ratio(value)),
        },
        KeyframeTarget::Skew(Axes::Both) => {
            read_pair(text, read_degrees, |_| 0.0).map(KeyframeValue::DegreesPair)
        }
        KeyframeTarget::Rotate | KeyframeTarget::Skew(_) => {
            read_degrees(text).map(KeyframeValue::Degrees)
        }
        KeyframeTarget::Clipping => text
            .split_ascii_whitespace()
            .map(|word| read_length(word, false))
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map(KeyframeValue::Edges)
            .map_err(|_| Unreadable),
        KeyframeTarget::Image if text.is_empty() => Err(Unreadable),
        KeyframeTarget::Image => Ok(KeyframeValue::Image(text.to_owned())),
    }
}

/// 長さ。単位が無ければ `px`。`em` は `em` が真のときだけ受ける。
pub fn read_length(text: &str, em: bool) -> Result<Length, Unreadable> {
    let number = read_number(text)?;
    let (unit, shift) = match number.unit.to_ascii_lowercase().as_str() {
        "" | "px" => (LengthUnit::Px, 0),
        "em" if em => (LengthUnit::Em, 0),
        "%" => (LengthUnit::Ratio, -2),
        _ => return Err(Unreadable),
    };
    let value = number.value(shift)?;
    Ok(Length { value, unit })
}

fn read_degrees(text: &str) -> Result<f64, Unreadable> {
    let number = read_number(text)?;
    let value = number.value(0)?;
    if number.unit.eq_ignore_ascii_case("deg") || (number.unit.is_empty() && value == 0.0) {
        Ok(value)
    } else {
        Err(Unreadable)
    }
}

/// 空白で分けた 2 つの値。2 つ目が無ければ、1 つ目から `missing` で作る。
fn read_pair<T: Copy>(
    text: &str,
    read: impl Fn(&str) -> Result<T, Unreadable>,
    missing: impl Fn(T) -> T,
) -> Result<[T; 2], Unreadable> {
    let mut words = text.split_ascii_whitespace();
    let first = read(words.next().ok_or(Unreadable)?)?;
    let second = match words.next() {
        Some(word) => read(word)?,
        None => missing(first),
    };
    match words.next() {
        None => Ok([first, second]),
        Some(_) => Err(Unreadable),
    }
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
