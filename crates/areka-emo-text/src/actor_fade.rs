//! 行ごとの字と不透明度の組・門の鍵の時刻・起こしの口。

use bevy_ecs::prelude::World;
use dola::TimePoint;
use wintf::ecs::Visual;

use super::super::TextLayerRuntime;
use super::whole::balloon_places;
use crate::layout::PositionedLine;
use crate::place::PlaceKey;
use crate::reveal_fade::RevealMode;
use crate::state::{ActorTextState, FadingGlyph};
use crate::viewbox::LineGlyphFade;

/// 薄れている途中の字を、配置の行ごとの（行の中の字の番号, 不透明度）の組へ直す。
pub(super) fn line_fades(
    state: &ActorTextState,
    default: RevealMode,
    frame_now: TimePoint,
    lines: &[PositionedLine],
) -> Vec<LineGlyphFade> {
    // 配置は見えている字を項目の順に置き、行を閉じた順に出すので、序数は行の字を行の順に並べた位置に等しい。
    let mut out: Vec<LineGlyphFade> = Vec::new();
    let (mut line, mut start) = (0, 0);
    // 動きだけが残る字は、今の描き方では落ち着いた字と同じ絵なので渡さない。
    let fading = state
        .reveal()
        .fading(frame_now, default)
        .filter(|g| g.opacity < 1.0);
    for FadingGlyph {
        ordinal, opacity, ..
    } in fading
    {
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
                moving: Vec::new(),
            }),
        }
    }
    out
}

/// 場所の差し込み口が見えるか（結びつきの無い場所・`Visual` の無い差し込み口は `None`）。
pub(super) fn slot_visible(
    runtime: &TextLayerRuntime,
    world: &World,
    place: &PlaceKey,
) -> Option<bool> {
    let binding = runtime.routing.get(place)?;
    world.get::<Visual>(binding.slot).map(|v| v.is_visible)
}

/// 場所の門の鍵の時刻。描き手を持ち、差し込み口が見えていて、途中の字（動きだけの字を含む）か、消去の要求の無いときに押し出されて薄れている途中の行があれば `frame_now`。
pub(super) fn gate_time(
    runtime: &TextLayerRuntime,
    place: &PlaceKey,
    slot_visible: Option<bool>,
    frame_now: TimePoint,
) -> Option<TimePoint> {
    if slot_visible != Some(true) || !runtime.surfaces.contains_key(place) {
        return None;
    }
    let default = runtime.layout_input.get(place)?.reveal;
    let state = runtime.state.place_state(place)?;
    let scrolled_out = || {
        runtime.surfaces.get(place).is_some_and(|render| {
            !render.executor.clear_requested() && render.surface.lines().is_fading()
        })
    };
    (state.reveal().has_fading(frame_now, default) || scrolled_out()).then_some(frame_now)
}

impl TextLayerRuntime {
    /// 時間で変わる見た目が今あるか（真のあいだ、文字の相が次の画面の更新を予約する）。
    pub fn wants_next_frame(&self, world: &World, frame_now: TimePoint) -> bool {
        let gated = |place: &PlaceKey| {
            gate_time(self, place, slot_visible(self, world, place), frame_now).is_some()
        };
        balloon_places(self).any(|place| gated(&place)) || self.box_sites.keys().any(gated)
    }

    /// 今までに届いた字を即座に不透明にして動きも止める（[`TextLayerState::finish_fades`](crate::state::TextLayerState::finish_fades) へ渡す）。
    pub fn finish_fades(&mut self) {
        self.state.finish_fades();
    }
}
