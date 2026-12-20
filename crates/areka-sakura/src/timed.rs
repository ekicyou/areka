//! 時間つきの 4 つの指令の時間・待ち方・速さの形・知らせの ID の読み手。
//!
//! compile（台本を待たせる長さ）と受け口（窓を動かす長さ）の両方がここを呼ぶので、2 つの長さは
//! 食い違わない。座標・基準・倍率・透明度の値は読まない。読めない値は失敗にせず既定へ置き換え、
//! 記録の種（[`TimedNote`]）を返す。記録を書くのは受け口だけ（同じ警告が 2 行出ないように）。
//!
//! | 指令 | 位置の欄の時間 | 読むオプション |
//! |---|---|---|
//! | `\![move]`・`\![moveasync]` | 旧い位置の形の 3 つ目 | `time`・`easing`・`ease`・`event`・`async` |
//! | `\![set,scaling]` | 2 つの値の形の 3 つ目 | `time`・`wait`・`easing` |
//! | `\![set,alpha]` | 2 つ目 | `time`・`wait`・`easing` |

use dola::CssEasing;

use crate::contract::TimeSpan;
use crate::duration::ms_to_span;

/// 時間つきの指令の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimedKind {
    Move,
    MoveAsync,
    MoveCancel,
    SetScaling,
    SetAlpha,
}

/// 速さの形。
#[derive(Debug, Clone, PartialEq)]
pub enum EasingChoice {
    Linear,
    Css(CssEasing),
}

/// 1 つの指令の時間の部分。
#[derive(Debug, Clone, PartialEq)]
pub struct TimedTiming {
    pub kind: TimedKind,
    pub duration: TimeSpan,
    pub wait_flag: bool,
    pub easing: EasingChoice,
    pub event: Option<String>,
    pub notes: Vec<TimedNote>,
}

impl TimedTiming {
    /// 台本を待たせる長さ。時間つきの `\![move]` と、`--wait` つきの時間つきの `\![set,*]` だけが 0 より長い。
    pub fn script_wait(&self) -> TimeSpan {
        match self.kind {
            TimedKind::Move => self.duration,
            TimedKind::SetScaling | TimedKind::SetAlpha if self.wait_flag => self.duration,
            _ => TimeSpan::ZERO,
        }
    }

    /// 同期の `\![move]` に知らせの ID があり、知らせの処理まで台本を止める。
    pub fn holds_for_release(&self) -> bool {
        self.kind == TimedKind::Move && self.event.is_some()
    }
}

/// 読みで置き換えた値の記録の種。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimedNote {
    /// 時間が整数として読めない（`\![move]` 系では負も）ので 0 にした。
    UnparsableDuration { token: String },
    /// `--time` と位置の欄の両方に時間があり `--time` を使った。
    DuplicateTime { named: String, positional: String },
    /// `--easing` を読めず等速にした。`position` は値の中の読めなかったバイトの位置。
    UnreadableEasing { value: String, position: usize },
    /// `--ease` の知らない語を等速にした。
    UnknownEase { value: String },
    /// `--ease` と `--easing` の両方があり `--easing` を使った。
    EaseOverridden { ease: String, easing: String },
}

/// 4 つの指令（と `\![moveasync,cancel]`）の時間の部分を読む。ほかの指令は `None`。
///
/// `name` と `raw_args` は字句の読み手が返した形（`\![set,scaling,…]` は `name = "set"`・`raw_args[0] = "scaling"`）。
pub fn timed_directive_of(name: &str, raw_args: &[String]) -> Option<TimedTiming> {
    let first = raw_args.first().map(String::as_str);
    let kind = match (name, first) {
        ("moveasync", Some("cancel")) => TimedKind::MoveCancel,
        ("moveasync", _) => TimedKind::MoveAsync,
        ("move", _) => TimedKind::Move,
        ("set", Some("scaling")) => TimedKind::SetScaling,
        ("set", Some("alpha")) => TimedKind::SetAlpha,
        _ => return None,
    };
    let mut notes = Vec::new();
    let is_move = matches!(kind, TimedKind::Move | TimedKind::MoveAsync);
    let mut named = Named::default();
    // `\![move]` 系は `--` の引数が 1 つでもあれば名前付きの形で、位置の欄を読まない（MoveArgs と同じ判定）。
    let positional_time = match kind {
        TimedKind::MoveCancel => "",
        _ if is_move && raw_args.iter().any(|a| a.starts_with("--")) => {
            named.read(raw_args, true);
            ""
        }
        _ if is_move => raw_args.get(2).map_or("", String::as_str),
        _ => {
            named.read(&raw_args[1..], false);
            let mut values = raw_args[1..].iter().filter(|a| !a.starts_with("--"));
            let field = if kind == TimedKind::SetScaling { 2 } else { 1 };
            values.nth(field).map_or("", String::as_str)
        }
    };

    let time_token = match (named.time, positional_time) {
        (Some(n), p) if !p.is_empty() => {
            notes.push(TimedNote::DuplicateTime {
                named: n.to_string(),
                positional: p.to_string(),
            });
            n
        }
        (Some(n), _) => n,
        (None, p) => p,
    };
    let duration = read_duration(time_token, is_move, &mut notes);
    let easing = read_easing(named.easing, named.ease, &mut notes);
    Some(TimedTiming {
        kind,
        duration,
        wait_flag: named.wait,
        easing,
        event: named.event.map(str::to_string),
        notes,
    })
}

/// 名前付きの引数のうち時間の部分（空の値は書かなかったものとする・同じキーは後が勝つ）。
#[derive(Default)]
struct Named<'a> {
    time: Option<&'a str>,
    wait: bool,
    easing: Option<&'a str>,
    ease: Option<&'a str>,
    event: Option<&'a str>,
}

impl<'a> Named<'a> {
    fn read(&mut self, args: &'a [String], is_move: bool) {
        for arg in args {
            let Some(kv) = arg.strip_prefix("--") else {
                continue;
            };
            let (key, value) = kv.split_once('=').unwrap_or((kv, ""));
            let key = key.to_ascii_lowercase();
            if !is_move && key == "wait" {
                self.wait = true;
                continue;
            }
            let slot = match key.as_str() {
                "time" => &mut self.time,
                "easing" => &mut self.easing,
                "ease" | "event" | "async" if !is_move => continue,
                "ease" => &mut self.ease,
                "event" | "async" => &mut self.event,
                _ => continue,
            };
            if !value.is_empty() {
                *slot = Some(value);
            }
        }
    }
}

/// 空は 0。負は `\![set,*]` では 0（正典の「負値は 0」）、`\![move]` 系では読めない値。
fn read_duration(token: &str, is_move: bool, notes: &mut Vec<TimedNote>) -> TimeSpan {
    if token.is_empty() {
        return TimeSpan::ZERO;
    }
    match token.parse::<i64>() {
        Ok(ms) if ms >= 0 => ms_to_span(ms as u64),
        Ok(_) if !is_move => TimeSpan::ZERO,
        _ => {
            notes.push(TimedNote::UnparsableDuration {
                token: token.to_string(),
            });
            TimeSpan::ZERO
        }
    }
}

fn read_easing(
    easing: Option<&str>,
    ease: Option<&str>,
    notes: &mut Vec<TimedNote>,
) -> EasingChoice {
    if let Some(value) = easing {
        if let Some(ease) = ease {
            notes.push(TimedNote::EaseOverridden {
                ease: ease.to_string(),
                easing: value.to_string(),
            });
        }
        return match value.parse::<CssEasing>() {
            Ok(css) => EasingChoice::Css(css),
            Err(e) => {
                notes.push(TimedNote::UnreadableEasing {
                    value: value.to_string(),
                    position: e.position,
                });
                EasingChoice::Linear
            }
        };
    }
    let Some(word) = ease else {
        return EasingChoice::Linear;
    };
    let form = match word.to_ascii_lowercase().as_str() {
        "linear" => "linear",
        "in" => "ease-in",
        "out" => "ease-out",
        "inout" => "ease-in-out",
        _ => {
            notes.push(TimedNote::UnknownEase {
                value: word.to_string(),
            });
            return EasingChoice::Linear;
        }
    };
    form.parse().map_or(EasingChoice::Linear, EasingChoice::Css)
}

#[cfg(test)]
#[path = "timed_tests.rs"]
mod tests;
