//! `\![set,scaling]`・`\![set,alpha]` の引数の読み。
//!
//! 倍率の 3 つの形（1 つ・横縦・横縦と時間）と透明度の値をここで読み、時間・速さの形・`--wait` は
//! `areka_sakura::timed_directive_of` の結果を使う。読めない値は「変えない」に置き換え、置き換えたことを
//! [`LookNote`] として返す（記録は受け口が出す）。純粋・決定論・panic しない。
//!
//! `args` は字句の読み手が返した形（先頭が `scaling`／`alpha`）。値の欄は先頭の後ろの `--` で始まらない引数。

use areka_sakura::{EasingChoice, TimedNote, timed_directive_of};
use dola::TimeSpan;

use crate::move_cue::MotionSpec;

/// 読んだ値。`Keep` はその値を変えない。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LookValue {
    Keep,
    Percent(f64),
}

/// `\![set,scaling]` の 1 件の意味。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScalingDirective {
    pub scope: u32,
    pub x: LookValue,
    pub y: LookValue,
}

/// `\![set,alpha]` の 1 件の意味。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlphaDirective {
    pub scope: u32,
    pub value: LookValue,
}

/// 読みで置き換えた・無視した点の記録の種。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookNote {
    /// 数に読めない値を「変えない」にした。`field` は `x`・`y`・`alpha`。
    UnparsableValue { field: &'static str, token: String },
    /// 知らない `--キー` を無視した。
    UnknownKey { key: String },
    /// `--option` の知らない値を無視した。
    UnknownOption { value: String },
    /// 値が 1 つも書かれていないので「変えない」にした。
    MissingValue,
}

/// 読みの結果。`timing_notes` は時間の読み手の記録。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedLook<D> {
    pub directive: D,
    pub motion: MotionSpec,
    pub notes: Vec<LookNote>,
    pub timing_notes: Vec<TimedNote>,
}

/// `\![set,scaling,…]` の引数列を読む。
pub fn parse_scaling_directive(scope: u32, args: &[String]) -> ParsedLook<ScalingDirective> {
    let mut notes = Vec::new();
    let values = values_of(args, &mut notes);
    let x = match values.first() {
        Some(t) => read_value(t, "x", false, &mut notes),
        None => {
            notes.push(LookNote::MissingValue);
            LookValue::Keep
        }
    };
    let y = match values.get(1) {
        Some(t) => read_value(t, "y", false, &mut notes),
        None => x,
    };
    finish(ScalingDirective { scope, x, y }, args, notes)
}

/// `\![set,alpha,…]` の引数列を読む。
pub fn parse_alpha_directive(scope: u32, args: &[String]) -> ParsedLook<AlphaDirective> {
    let mut notes = Vec::new();
    let values = values_of(args, &mut notes);
    let value = match values.first() {
        Some(t) => read_value(t, "alpha", true, &mut notes),
        None => {
            notes.push(LookNote::MissingValue);
            LookValue::Keep
        }
    };
    finish(AlphaDirective { scope, value }, args, notes)
}

fn finish<D>(directive: D, args: &[String], notes: Vec<LookNote>) -> ParsedLook<D> {
    let (motion, timing_notes) = match timed_directive_of("set", args) {
        Some(t) => (
            MotionSpec {
                duration: t.duration,
                easing: t.easing,
            },
            t.notes,
        ),
        None => (
            MotionSpec {
                duration: TimeSpan::ZERO,
                easing: EasingChoice::Linear,
            },
            Vec::new(),
        ),
    };
    ParsedLook {
        directive,
        motion,
        notes,
        timing_notes,
    }
}

fn values_of<'a>(args: &'a [String], notes: &mut Vec<LookNote>) -> Vec<&'a str> {
    let mut values = Vec::new();
    for arg in args.iter().skip(1) {
        let Some(kv) = arg.strip_prefix("--") else {
            values.push(arg.as_str());
            continue;
        };
        let (key, value) = kv.split_once('=').unwrap_or((kv, ""));
        match key.to_ascii_lowercase().as_str() {
            "time" | "easing" | "wait" => {}
            "option" => {
                if !value.is_empty() {
                    notes.push(LookNote::UnknownOption {
                        value: value.to_string(),
                    });
                }
            }
            _ => notes.push(LookNote::UnknownKey {
                key: key.to_string(),
            }),
        }
    }
    values
}

/// `cap` は不透明度用：100 を越えたら 100、負は記録なしで `Keep`。
fn read_value(token: &str, field: &'static str, cap: bool, notes: &mut Vec<LookNote>) -> LookValue {
    match token.trim().parse::<f64>() {
        Ok(v) if v.is_finite() => {
            if cap && v < 0.0 {
                LookValue::Keep
            } else if cap {
                LookValue::Percent(v.min(100.0))
            } else {
                LookValue::Percent(v)
            }
        }
        _ => {
            notes.push(LookNote::UnparsableValue {
                field,
                token: token.to_string(),
            });
            LookValue::Keep
        }
    }
}

#[cfg(test)]
#[path = "look_cue_args_tests.rs"]
mod tests;
