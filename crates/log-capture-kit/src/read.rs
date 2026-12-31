//! 捕捉した記録を `event` 欄や水準で読む関数（[`events_named`]・[`warn_or_worse`]・[`levels_of`] ほか）と、行で捕まえる [`capture_logs`]。

use crate::{CapturedEvent, LineFormat, capture_lines};

/// `event` の記録（`event` 欄で引く）。
pub fn events_named<'a>(events: &'a [CapturedEvent], event: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(event))
        .collect()
}

/// warn 以上の記録。
pub fn warn_or_worse(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.level <= tracing::Level::WARN)
        .collect()
}

/// `warn!` の記録の `event` 欄（届いた順）。
pub fn warns(events: &[CapturedEvent]) -> Vec<Option<&str>> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .map(|e| e.field_str("event"))
        .collect()
}

/// `event` の記録の水準（届いた順）。
pub fn levels_of(events: &[CapturedEvent], event: &str) -> Vec<tracing::Level> {
    events_named(events, event)
        .into_iter()
        .map(|e| e.level)
        .collect()
}

/// `event` の記録が最初に現れた位置。
pub fn position_of(events: &[CapturedEvent], event: &str) -> Option<usize> {
    events
        .iter()
        .position(|e| e.field_str("event") == Some(event))
}

/// `event` の記録のうち水準が `level` の件数。
pub fn count(events: &[CapturedEvent], event: &str, level: tracing::Level) -> usize {
    events_named(events, event)
        .iter()
        .filter(|e| e.level == level)
        .count()
}

/// 水準が `level` の記録の件数。
pub fn level_count(events: &[CapturedEvent], level: tracing::Level) -> usize {
    events.iter().filter(|e| e.level == level).count()
}

/// 台本の再生が残した `raw_ignored` の記録が `tag` を名指すことを確かめる。
#[track_caller]
pub fn assert_ignored_warning(event: &CapturedEvent, tag: &str) {
    assert_eq!(event.field_str("event"), Some("raw_ignored"), "{tag}");
    // 記録の `head` は命令の名前（英数字と `.`・`_`・`-`）までで、引数を持たない。
    let name = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let head = tag.split_at(3 + tag[3..].find(|c| !name(c)).unwrap_or(0)).0;
    assert_eq!(event.field("head"), Some(head), "{tag}");
}

/// `event` の記録の (水準, `reason` の生値, `ghost` の Debug 表現)（届いた順・欠けた欄は空）。
pub fn refusals(events: &[CapturedEvent], event: &str) -> Vec<(tracing::Level, String, String)> {
    events_named(events, event)
        .into_iter()
        .map(|e| {
            (
                e.level,
                e.field_str("reason").unwrap_or_default().to_owned(),
                e.field("ghost").unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// `f` の間に今のスレッドで出た記録を、1 件 1 行（[`LineFormat::LevelTargetFields`]）で返す。
pub fn capture_logs<F: FnOnce()>(f: F) -> Vec<String> {
    let ((), lines) = capture_lines(LineFormat::LevelTargetFields, f);
    lines
}
