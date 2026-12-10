//! 現れ方の語彙・引数の読み取り・バルーンのキーの解釈・不透明度の純関数。

use areka_parsers::balloon::BalloonModel;
use dola::time::{TimePoint, TimeSpan};

/// `\![text,…]` の命令の名前。
pub const TEXT_COMMAND: &str = "text";
/// `\![text,…]` の、現れ方を切り替える第 1 引数。
pub const REVEAL_ARG: &str = "reveal";
/// 長さを書かない `fade` のフェードの長さ。
pub const DEFAULT_FADE: TimeSpan = TimeSpan::from_millis(150);

const NAME_FADE: &str = "fade";
const NAME_NONE: &str = "none";

/// 字の現れ方。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealMode {
    #[default]
    Instant,
    /// 長さは 0 より大きい。
    Fade(TimeSpan),
}

/// 現れ方の引数を読めなかった理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealParseError {
    Missing,
    UnknownName,
    BadLength,
    ExtraArgs,
}

/// 現れ方の名前から後ろの引数（`["fade", "150"]` など）を読む。
pub fn parse_reveal(args: &[&str]) -> Result<RevealMode, RevealParseError> {
    match args {
        [] => Err(RevealParseError::Missing),
        [NAME_NONE] => Ok(RevealMode::Instant),
        [NAME_FADE] => Ok(RevealMode::Fade(DEFAULT_FADE)),
        [NAME_FADE, length] => match parse_millis(length)? {
            0 => Ok(RevealMode::Instant),
            millis => Ok(RevealMode::Fade(TimeSpan::from_millis(millis))),
        },
        [NAME_NONE | NAME_FADE, ..] => Err(RevealParseError::ExtraArgs),
        _ => Err(RevealParseError::UnknownName),
    }
}

fn parse_millis(text: &str) -> Result<u32, RevealParseError> {
    // `u32::from_str` は先頭の `+` を受けるので、数字だけの並びかを先に見る。
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(RevealParseError::BadLength);
    }
    text.parse().map_err(|_| RevealParseError::BadLength)
}

impl RevealMode {
    /// バルーンのキー `text_reveal` の生文字列（`fade,150` など）を `,` で分けて読む。
    pub fn resolve(model: &BalloonModel) -> RevealMode {
        let Some(raw) = model.text_reveal_raw() else {
            return RevealMode::Instant;
        };
        let args: Vec<&str> = raw.split(',').collect();
        parse_reveal(&args).unwrap_or_else(|reason| {
            tracing::warn!(
                value = raw,
                ?reason,
                "text_reveal の値を読めないため、いきなり現す（受け付ける形: fade / fade,ミリ秒 / none）"
            );
            RevealMode::Instant
        })
    }
}

/// フェードの途中の字の不透明度。`None` はまだ現れていない。
pub fn fade_opacity(frame_now: TimePoint, reveal_at: TimePoint, mode: RevealMode) -> Option<f32> {
    let elapsed = (frame_now - reveal_at).as_ticks();
    if elapsed < 0 {
        return None;
    }
    match mode {
        RevealMode::Fade(length) if elapsed < length.as_ticks() => {
            Some((elapsed as f64 / length.as_ticks() as f64) as f32)
        }
        _ => Some(1.0),
    }
}

#[cfg(test)]
#[path = "reveal_fade_tests.rs"]
mod tests;
