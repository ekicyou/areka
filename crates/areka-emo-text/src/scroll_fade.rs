//! 押し出された行の薄れの純粋層（キーの解釈・不透明度・送りの段の型）

use areka_parsers::balloon::BalloonModel;
use dola::time::{TimePoint, TimeSpan};

use crate::reveal_fade::{RevealMode, parse_reveal};

/// バルーンのキーの名前。
pub(crate) const SCROLL_OUT_KEY: &str = "text_scroll_out";

/// バルーンのキー `text_scroll_out` の生文字列（`fade,300` など）を読む。キーが無ければ記録なしで `Instant`、読めなければ警告して `Instant`。
pub(crate) fn resolve_scroll_out_raw(raw: Option<&str>) -> RevealMode {
    let Some(raw) = raw else {
        return RevealMode::Instant;
    };
    let args: Vec<&str> = raw.split(',').collect();
    parse_reveal(&args).unwrap_or_else(|reason| {
        tracing::warn!(
            key = SCROLL_OUT_KEY,
            value = raw,
            ?reason,
            "text_scroll_out の値を読めないため、押し出された行を薄れさせない（受け付ける形: fade / fade,ミリ秒 / none）"
        );
        RevealMode::Instant
    })
}

/// バルーンのキー `text_scroll_out` を読む。読めなければ警告して `Instant`。
pub(crate) fn resolve_scroll_out(model: &BalloonModel) -> RevealMode {
    resolve_scroll_out_raw(model.text_scroll_out_raw())
}

/// 押し出された行の不透明度。`None` は薄れ切った（描かない）。
pub(crate) fn scroll_out_opacity(
    frame_now: TimePoint,
    pushed_at: TimePoint,
    length: TimeSpan,
) -> Option<f32> {
    let elapsed = (frame_now - pushed_at).as_ticks();
    if elapsed < 0 {
        return Some(1.0);
    }
    let length = length.as_ticks();
    if elapsed >= length {
        return None;
    }
    Some((1.0 - elapsed as f64 / length as f64) as f32)
}

#[cfg(test)]
#[path = "scroll_fade_tests.rs"]
mod tests;
