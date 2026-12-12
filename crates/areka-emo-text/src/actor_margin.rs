//! 文字の領域の余白と字の矩形の切りとずらし。

use tracing::warn;

use super::super::{ActorRender, ResolvedBalloonText, TextLayerRuntime};
use super::{MAX_SURFACE_AREA, MAX_SURFACE_SIDE, over_surface_limit};
use crate::choice::HitRectPx;
use crate::lookahead::TalkLookahead;
use crate::place::PlaceKey;
use crate::region::{ImagePx, ScaleContract, TextRegion};
use crate::reveal_fade::RevealMode;
use crate::state::TextLayerState;

/// 余白込みの大きさが上限を越えるときの記録の文。
pub(crate) const MARGIN_LIMIT_MESSAGE: &str =
    "余白込みの文字の面の物理寸が上限を越える——余白を付けず、動く字を文字の領域の縁で切る";

/// 文字の領域の 4 辺の余白（物理 px）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Margin {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// 文字の領域の物理寸と位置（余白を含まない）と余白。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextArea {
    pub region_size: (u32, u32),
    pub offset: (f32, f32),
    pub margin: Margin,
    /// 余白込みの大きさが上限を越えたので余白を 0 にした。
    pub over_limit: bool,
}

impl TextArea {
    /// 余白の無い文字の領域。
    pub fn flat(region_size: (u32, u32), offset: (f32, f32)) -> Self {
        TextArea {
            region_size,
            offset,
            margin: Margin::default(),
            over_limit: false,
        }
    }

    /// 面の物理寸（文字の領域＋余白）。
    pub fn surface_size(&self) -> (u32, u32) {
        let Margin {
            left,
            top,
            right,
            bottom,
        } = self.margin;
        let (w, h) = self.region_size;
        (
            w.saturating_add(left).saturating_add(right),
            h.saturating_add(top).saturating_add(bottom),
        )
    }
}

/// 場所に余白が要るか: 場所の既定 `default`・届いた字・今の区間の全文のどれかに動きが在るか。
pub(crate) fn needs_margin(
    default: RevealMode,
    lookahead: &TalkLookahead,
    state: &TextLayerState,
    place: &PlaceKey,
) -> bool {
    default.motion.is_some()
        || state.place_state(place).is_some_and(|arrived| {
            arrived.reveal().has_motion(default) || lookahead.has_motion(place, arrived, default)
        })
}

/// 場所の今の文字の領域と余白。余白つきの面は、動きが要らなくなっても余白を保つ。
pub(super) fn place_area(
    runtime: &TextLayerRuntime,
    place: &PlaceKey,
    resolved: &ResolvedBalloonText,
    clip: (f32, f32),
    lim: (f32, f32),
    origin: (f32, f32),
    contract: &ScaleContract,
) -> TextArea {
    let margined = runtime
        .surfaces
        .get(place)
        .is_some_and(|render| render.surface.is_margined());
    let moves =
        margined || needs_margin(resolved.reveal, &runtime.lookahead, &runtime.state, place);
    text_area(&resolved.region, clip, lim, origin, contract, moves)
}

/// 余白が要るのに上限を越えて付けられないことを、面ごとに 1 度だけ警告する。
pub(super) fn warn_over_limit(render: &mut ActorRender, place: &PlaceKey, area: &TextArea) {
    if !area.over_limit || render.margin_limit_warned {
        return;
    }
    render.margin_limit_warned = true;
    warn!(
        actor = %place.actor,
        place = ?place.place,
        region_size = ?area.region_size,
        max_side = MAX_SURFACE_SIDE,
        max_area = MAX_SURFACE_AREA,
        "{MARGIN_LIMIT_MESSAGE}"
    );
}

/// 文字の領域の物理寸・位置・余白を返す。`moves` が偽、または余白込みが上限を越えるときの余白は 0。
pub(crate) fn text_area(
    region: &TextRegion,
    clip: (f32, f32),
    lim: (f32, f32),
    origin: (f32, f32),
    contract: &ScaleContract,
    moves: bool,
) -> TextArea {
    let (left, top) = (region.left(), region.top());
    let extent = |v: f32| contract.physical_extent(ImagePx(v));
    let region_size = (extent(clip.0 - left), extent(clip.1 - top));
    let flat = TextArea::flat(
        region_size,
        (
            contract.to_physical(ImagePx(origin.0 + left)).0,
            contract.to_physical(ImagePx(origin.1 + top)).0,
        ),
    );
    if !moves {
        return flat;
    }
    let near = |v: f32| contract.to_physical(ImagePx(v)).0.floor() as u32;
    let far =
        |lim: f32, clip: f32, near: f32| extent(lim - near).saturating_sub(extent(clip - near));
    let margin = Margin {
        left: near(left),
        top: near(top),
        right: far(lim.0, clip.0, left),
        bottom: far(lim.1, clip.1, top),
    };
    if margin == Margin::default() {
        return flat;
    }
    let area = TextArea { margin, ..flat };
    if over_surface_limit(area.surface_size()) {
        return TextArea {
            over_limit: true,
            ..flat
        };
    }
    area
}

/// 文字の領域の左上を原点とする字の矩形を文字の領域の大きさで切り、余白の分だけずらす（空になれば `None`）。
pub(crate) fn clip_shift(
    cell: HitRectPx,
    region_size: (u32, u32),
    margin: &Margin,
) -> Option<HitRectPx> {
    let span = |lo: f32, hi: f32, len: u32, shift: u32| {
        let (lo, hi) = (lo.max(0.0), hi.min(len as f32));
        (hi > lo).then_some((lo + shift as f32, hi + shift as f32))
    };
    let (left, right) = span(cell.left, cell.right, region_size.0, margin.left)?;
    let (top, bottom) = span(cell.top, cell.bottom, region_size.1, margin.top)?;
    Some(HitRectPx {
        left,
        top,
        right,
        bottom,
    })
}

#[cfg(test)]
#[path = "actor_margin_tests.rs"]
mod tests;
