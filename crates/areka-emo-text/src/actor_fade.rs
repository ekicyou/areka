//! 行ごとの字と不透明度の組・門の鍵の時刻・起こしの口。

use dola::TimePoint;

use crate::layout::PositionedLine;
use crate::reveal_fade::RevealMode;
use crate::state::ActorTextState;
use crate::viewbox::LineGlyphFade;

/// 薄れている途中の字を、配置の行ごとの（行の中の字の番号, 不透明度）の組へ直す。
#[cfg_attr(not(test), expect(dead_code, reason = "提示がまだ呼ばない"))]
pub(super) fn line_fades(
    state: &ActorTextState,
    default: RevealMode,
    frame_now: TimePoint,
    lines: &[PositionedLine],
) -> Vec<LineGlyphFade> {
    // 配置は見えている字を項目の順に置き、行を閉じた順に出すので、序数は行の字を行の順に並べた位置に等しい。
    let mut out: Vec<LineGlyphFade> = Vec::new();
    let (mut line, mut start) = (0, 0);
    for (ordinal, opacity) in state.reveal().fading(frame_now, default) {
        while let Some(positioned) = lines.get(line)
            && ordinal >= start + positioned.glyphs.len()
        {
            start += positioned.glyphs.len();
            line += 1;
        }
        if line == lines.len() {
            break;
        }
        let glyph = (ordinal - start, opacity);
        match out.last_mut() {
            Some(last) if last.line == line => last.glyphs.push(glyph),
            _ => out.push(LineGlyphFade {
                line,
                glyphs: vec![glyph],
            }),
        }
    }
    out
}
