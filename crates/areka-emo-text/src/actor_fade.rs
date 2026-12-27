//! 行ごとの途中の字（不透明度と姿）・門の鍵の時刻・起こしの口。

use bevy_ecs::prelude::World;
use dola::TimePoint;
use wintf::ecs::Visual;

use super::super::{ResolvedBalloonText, TextLayerRuntime};
use super::whole::balloon_places;
use crate::layout::{PositionedGlyph, PositionedLine};
use crate::place::PlaceKey;
use crate::reveal_motion::{Pose, pose};
use crate::state::ActorTextState;
use crate::viewbox::{GlyphPose, LineGlyphFade, PosedGlyph};
use crate::writing::WritingMode;

/// 途中の字を、配置の行ごとの薄れているだけの字（行の中の字の番号と不透明度）と動いている字（姿つき）へ直す。表示しない空白（空文字の字）は入れない。
pub(super) fn line_fades(
    state: &ActorTextState,
    resolved: &ResolvedBalloonText,
    frame_now: TimePoint,
    lines: &[PositionedLine],
) -> Vec<LineGlyphFade> {
    // 配置は見えている字を項目の順に置き、行を閉じた順に出すので、序数は行の字を行の順に並べた位置に等しい。
    let mut out: Vec<LineGlyphFade> = Vec::new();
    let (mut line, mut start) = (0, 0);
    for fading in state.reveal().fading(frame_now, resolved.reveal) {
        while let Some(positioned) = lines.get(line)
            && fading.ordinal >= start + positioned.glyphs.len()
        {
            start += positioned.glyphs.len();
            line += 1;
        }
        let Some(positioned) = lines.get(line) else {
            break;
        };
        let glyph = fading.ordinal - start;
        if positioned.glyphs[glyph].text.is_empty() {
            continue;
        }
        if out.last().is_none_or(|last| last.line != line) {
            out.push(LineGlyphFade {
                line,
                glyphs: Vec::new(),
                moving: Vec::new(),
            });
        }
        let Some(row) = out.last_mut() else {
            break;
        };
        match fading.motion {
            None => row.glyphs.push((glyph, fading.opacity)),
            Some(motion) => row.moving.push(PosedGlyph {
                glyph: glyph as u32,
                opacity: fading.opacity,
                pose: glyph_pose(
                    pose(motion, fading.elapsed),
                    positioned,
                    &positioned.glyphs[glyph],
                    state,
                    resolved,
                ),
            }),
        }
    }
    out
}

/// 字の大きさに対する割合の姿を、行の配置から image px のずれと、文字の領域の左上を原点とする中心へ直す。
fn glyph_pose(
    pose: Pose,
    line: &PositionedLine,
    glyph: &PositionedGlyph,
    state: &ActorTextState,
    resolved: &ResolvedBalloonText,
) -> GlyphPose {
    let size = state
        .styles()
        .resolve(glyph.style, &resolved.font.looks.default)
        .height;
    let inline = glyph.inline_pos + glyph.advance / 2.0;
    let (x, y) = match resolved.mode {
        // 違う大きさの字は下端がほぼそろうので、行の真ん中では小さい字の軸が字から外れる。
        WritingMode::HorizontalTb => (inline, line.rect.bottom - size / 2.0),
        WritingMode::VerticalRl | WritingMode::VerticalLr => {
            ((line.rect.left + line.rect.right) / 2.0, inline)
        }
    };
    let posed = GlyphPose {
        offset: (pose.dx * size, pose.dy * size),
        tilt: pose.tilt,
        center: (x - resolved.region.left(), y - resolved.region.top()),
    };
    let values = [
        posed.offset.0,
        posed.offset.1,
        posed.center.0,
        posed.center.1,
    ];
    if values.iter().all(|v| v.is_finite()) {
        return posed;
    }
    tracing::debug!(?posed, "字の姿が有限の値でないため、動かさずに置く");
    GlyphPose {
        offset: (0.0, 0.0),
        tilt: 0.0,
        center: (0.0, 0.0),
    }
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
