//! CSS の数・単位・時間・範囲・割合・回数の読み手。

use std::num::NonZeroU32;

use dola::runtime::{FillMode, IterationCount, IterationDelay};
use dola::{CssEasing, TimeDelta, TimeScale, TimeSpan};

/// 読めない値。理由は記録で行ごと示すので持たない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

/// 単位の付いた数の字句。
#[derive(Clone, Copy, Debug)]
pub(super) struct Number<'a> {
    mantissa: &'a str,
    exponent: i32,
    /// ASCII の英字の並びか `%`。無ければ空。
    pub(super) unit: &'a str,
}

impl Number<'_> {
    /// 10 の `shift` 乗を掛けた値。
    pub(super) fn value(&self, shift: i32) -> Result<f64, Unreadable> {
        let exponent = self.exponent.checked_add(shift).ok_or(Unreadable)?;
        // 読んでから 100 で割ると `33.3%` と `0.333` が違う数になるので、文字の指数で掛ける。
        format!("{}e{exponent}", self.mantissa)
            .parse()
            .ok()
            .filter(|value: &f64| value.is_finite())
            .ok_or(Unreadable)
    }

    fn secs(&self) -> Result<f64, Unreadable> {
        match self.unit.to_ascii_lowercase().as_str() {
            "" | "ms" => self.value(-3),
            "s" => self.value(0),
            _ => Err(Unreadable),
        }
    }

    fn span(&self) -> Result<TimeSpan, Unreadable> {
        TimeSpan::try_from_secs_f64(self.secs()?).map_err(|_| Unreadable)
    }
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

fn sign(text: &str) -> usize {
    usize::from(text.starts_with(['+', '-']))
}

/// 頭の数と単位を切り出し、残りと並べて返す。
pub(super) fn scan_number(text: &str) -> Result<(Number<'_>, &str), Unreadable> {
    let start = sign(text);
    let mut end = start + digits(&text[start..]);
    if let Some(fraction) = text[end..].strip_prefix('.') {
        let count = digits(fraction);
        if count > 0 {
            end += 1 + count;
        }
    }
    if end == start {
        return Err(Unreadable);
    }
    let (mantissa, mut rest) = text.split_at(end);

    let mut exponent = 0;
    if let Some(after) = rest.strip_prefix(['e', 'E']) {
        let start = sign(after);
        let count = digits(&after[start..]);
        if count > 0 {
            let (written, left) = after.split_at(start + count);
            exponent = written.parse().map_err(|_| Unreadable)?;
            rest = left;
        }
    }

    let unit = if rest.starts_with('%') {
        1
    } else {
        rest.bytes().take_while(u8::is_ascii_alphabetic).count()
    };
    let (unit, rest) = rest.split_at(unit);
    let number = Number {
        mantissa,
        exponent,
        unit,
    };
    Ok((number, rest))
}

/// 残りの無い、数と単位 1 つ。
pub(super) fn read_number(text: &str) -> Result<Number<'_>, Unreadable> {
    match scan_number(text)? {
        (number, "") => Ok(number),
        _ => Err(Unreadable),
    }
}

/// 割合。`50%` と `0.5` は同じ数。
pub(super) fn read_ratio(text: &str) -> Result<f64, Unreadable> {
    let number = read_number(text)?;
    match number.unit {
        "" => number.value(0),
        "%" => number.value(-2),
        _ => Err(Unreadable),
    }
}

/// 0 以上の時間。単位が無ければミリ秒。
pub fn read_time(text: &str) -> Result<TimeSpan, Unreadable> {
    read_number(text)?.span()
}

/// 負も受ける時間。単位が無ければミリ秒。
pub fn read_delay(text: &str) -> Result<TimeDelta, Unreadable> {
    TimeDelta::try_from_secs_f64(read_number(text)?.secs()?).map_err(|_| Unreadable)
}

/// 回と回の間。1 つの時間か `最小-最大`。
pub fn read_iteration_delay(text: &str) -> Result<IterationDelay, Unreadable> {
    let (mut first, rest) = scan_number(text)?;
    let (min, max) = if rest.is_empty() {
        let span = first.span()?;
        (span, span)
    } else {
        let last = read_number(rest.strip_prefix('-').ok_or(Unreadable)?)?;
        if first.unit.is_empty() {
            first.unit = last.unit;
        } else if last.unit.is_empty() {
            return Err(Unreadable);
        }
        (first.span()?, last.span()?)
    };
    if min > max {
        Err(Unreadable)
    } else if max == TimeSpan::ZERO {
        Ok(IterationDelay::None)
    } else if rest.is_empty() {
        Ok(IterationDelay::Fixed(max))
    } else {
        Ok(IterationDelay::Range { min, max })
    }
}

/// 0 より大きい速さの割合。
pub fn read_rate(text: &str) -> Result<TimeScale, Unreadable> {
    TimeScale::new(read_ratio(text)?).ok_or(Unreadable)
}

/// 1 以上の整数か `infinite`。
pub fn read_iteration_count(text: &str) -> Result<IterationCount, Unreadable> {
    if text.eq_ignore_ascii_case("infinite") {
        return Ok(IterationCount::Infinite);
    }
    text.parse::<NonZeroU32>()
        .map(IterationCount::Finite)
        .map_err(|_| Unreadable)
}

/// 動いていない間の値の当て方。
pub fn read_fill_mode(text: &str) -> Result<FillMode, Unreadable> {
    match text.to_ascii_lowercase().as_str() {
        "none" => Ok(FillMode::None),
        "forwards" => Ok(FillMode::Forwards),
        "backwards" => Ok(FillMode::Backwards),
        "both" => Ok(FillMode::Both),
        _ => Err(Unreadable),
    }
}

/// CSS のイージング関数の形。
pub fn read_easing(text: &str) -> Result<CssEasing, Unreadable> {
    text.parse().map_err(|_| Unreadable)
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;
