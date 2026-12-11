//! 押し出された行の薄れの純粋層（キーの解釈・不透明度・送りの段の型）

use areka_parsers::balloon::BalloonModel;
use dola::time::{TimePoint, TimeSpan};

use crate::reveal_fade::{RevealMode, parse_reveal};
use crate::viewbox::{PxRect, block_axis_vector};
use crate::writing::WritingMode;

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

/// 1 フレームに現れた字の、現れる時刻の同じ塊 1 つと、その塊が現れた直後の送りの位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PushStep {
    /// 塊の先頭の字の序数（時刻は毎フレーム `RevealSchedule::times` から引き直す）。
    pub ordinal: usize,
    /// 塊の現れる時刻（引き取りのフレームの不透明度に使う）。
    pub at: TimePoint,
    /// 塊が現れた直後の送りの位置（整数の物理ピクセル・ブロック軸のスカラ）。
    pub committed: i32,
}

/// 押し出された行を薄れさせてよいフレームの材料。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PushPermit {
    /// このフレームの見える窓の先頭の行（これより小さい番号の外れた行だけを引き取る）。
    pub first_visible_line: usize,
    /// 前のフレームの確定した送りの位置。
    pub before: i32,
    /// 送りの位置が変わった段だけを、現れる時刻の昇順に並べたもの（空にならない）。
    pub steps: Vec<PushStep>,
    /// 押し出しの時刻のその場所の薄れの長さ（0 より大きい）。
    pub length: TimeSpan,
}

/// 行の節の同期へ渡す 1 フレームの入力（その場所の押し出しの薄れが有効か、台帳に行が残っているときだけ作る）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScrollOutFrame {
    pub frame_now: TimePoint,
    pub mode: WritingMode,
    /// 文字の描画面の物理寸。
    pub size: (u32, u32),
    /// 台帳の行を全部そのフレームで消す（消去の要求・手動の位置）。
    pub drop_all: bool,
    pub push: Option<PushPermit>,
}

/// 範囲 `range` の行を押し出した段の添字と、その直前の送りの位置。どの段でも面と交わるなら `None`。
pub(crate) fn push_cause(
    range: PxRect,
    mode: WritingMode,
    size: (u32, u32),
    permit: &PushPermit,
) -> Option<(usize, i32)> {
    let index = permit.steps.iter().position(|step| {
        let (dx, dy) = block_axis_vector(mode, step.committed);
        !range.translate(dx, dy).meets(size)
    })?;
    let before = match index {
        0 => permit.before,
        i => permit.steps[i - 1].committed,
    };
    Some((index, before))
}

#[cfg(test)]
#[path = "scroll_fade_tests.rs"]
mod tests;
