//! 現れ方の語彙・引数の読み取り・バルーンのキーの解釈・不透明度の純関数。

use areka_parsers::balloon::BalloonModel;
use dola::time::{TimePoint, TimeSpan};

use crate::reveal_motion::{Motion, MotionKind};

/// `\![text,…]` の命令の名前。
pub const TEXT_COMMAND: &str = "text";
/// `\![text,…]` の、現れ方を切り替える第 1 引数。
pub const REVEAL_ARG: &str = "reveal";
/// 長さを書かない `fade` のフェードの長さ。
pub const DEFAULT_FADE: TimeSpan = TimeSpan::from_millis(150);
/// 長さを書かない `hop` の長さ。
const DEFAULT_HOP: TimeSpan = TimeSpan::from_millis(200);
/// 長さを書かない `swing` の長さ。
const DEFAULT_SWING: TimeSpan = TimeSpan::from_millis(300);

const NAME_FADE: &str = "fade";
const NAME_NONE: &str = "none";
const NAME_HOP: &str = "hop";
const NAME_SWING: &str = "swing";

/// 字の現れ方（フェードと動きの組）。どちらも無ければいきなり現れる。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RevealMode {
    /// フェードの長さ（0 より大きい）。
    pub fade: Option<TimeSpan>,
    /// 動き（長さは 0 より大きい）。
    pub motion: Option<Motion>,
}

/// 現れ方の引数を読めなかった理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealParseError {
    Missing,
    UnknownName,
    BadLength,
    ExtraArgs,
}

/// 現れ方の名前から後ろの引数（`["fade", "150", "hop"]` など）を読む。
pub(crate) fn parse_reveal(args: &[&str]) -> Result<RevealMode, RevealParseError> {
    let Some((at, (kind, default_length))) = args
        .iter()
        .enumerate()
        .find_map(|(i, name)| Some((i, motion_kind(name)?)))
    else {
        return Ok(RevealMode {
            fade: parse_fade(args)?,
            motion: None,
        });
    };
    let fade = match &args[..at] {
        [] => None,
        [NAME_NONE] => return Err(RevealParseError::ExtraArgs),
        fade => parse_fade(fade)?,
    };
    let length = match &args[at + 1..] {
        [] => Some(default_length),
        [length] => parse_length(length)?,
        _ => return Err(RevealParseError::ExtraArgs),
    };
    Ok(RevealMode {
        fade,
        motion: length.map(|length| Motion { kind, length }),
    })
}

/// 動きの種類と、長さを書かないときの長さ。
fn motion_kind(name: &str) -> Option<(MotionKind, TimeSpan)> {
    match name {
        NAME_HOP => Some((MotionKind::Hop, DEFAULT_HOP)),
        NAME_SWING => Some((MotionKind::Swing, DEFAULT_SWING)),
        _ => None,
    }
}

/// フェードだけの引数（`none`・`fade`・`fade` と長さ）を読む。`none` と長さ 0 は `None`。
pub(crate) fn parse_fade(args: &[&str]) -> Result<Option<TimeSpan>, RevealParseError> {
    match args {
        [] => Err(RevealParseError::Missing),
        [NAME_NONE] => Ok(None),
        [NAME_FADE] => Ok(Some(DEFAULT_FADE)),
        [NAME_FADE, length] => parse_length(length),
        [NAME_NONE | NAME_FADE, ..] => Err(RevealParseError::ExtraArgs),
        _ => Err(RevealParseError::UnknownName),
    }
}

/// 長さのミリ秒を読む。0 は `None`。
fn parse_length(text: &str) -> Result<Option<TimeSpan>, RevealParseError> {
    let millis = parse_millis(text)?;
    Ok((millis > 0).then(|| TimeSpan::from_millis(millis)))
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
            return RevealMode::default();
        };
        let args: Vec<&str> = raw.split(',').collect();
        parse_reveal(&args).unwrap_or_else(|reason| {
            tracing::warn!(
                value = raw,
                ?reason,
                "text_reveal の値を読めないため、いきなり現す（受け付ける形: none / fade[,ミリ秒] / hop[,ミリ秒] / swing[,ミリ秒] / fade[,ミリ秒] の後に hop か swing[,ミリ秒]）"
            );
            RevealMode::default()
        })
    }
}

/// フェードの途中の字の不透明度。`None` はまだ現れていない。
pub fn fade_opacity(frame_now: TimePoint, reveal_at: TimePoint, mode: RevealMode) -> Option<f32> {
    let elapsed = (frame_now - reveal_at).as_ticks();
    if elapsed < 0 {
        return None;
    }
    match mode.fade {
        Some(length) if elapsed < length.as_ticks() => {
            Some((elapsed as f64 / length.as_ticks() as f64) as f32)
        }
        _ => Some(1.0),
    }
}

#[cfg(test)]
#[path = "reveal_fade_tests.rs"]
mod tests;
