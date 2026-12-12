//! 文字の領域の余白と字の矩形の切りとずらし。

use super::over_surface_limit;
use crate::choice::HitRectPx;
use crate::lookahead::TalkLookahead;
use crate::place::PlaceKey;
use crate::region::{ImagePx, ScaleContract, TextRegion};
use crate::reveal_fade::RevealMode;
use crate::state::TextLayerState;

/// 文字の領域の 4 辺の余白（物理 px）。
#[cfg_attr(not(test), expect(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Margin {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// 文字の領域の物理寸と位置（余白を含まない）と余白。
#[cfg_attr(not(test), expect(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextArea {
    pub region_size: (u32, u32),
    pub offset: (f32, f32),
    pub margin: Margin,
    /// 余白込みの大きさが上限を越えたので余白を 0 にした。
    pub over_limit: bool,
}

/// 場所に余白が要るか: 場所の既定 `default`・届いた字・今の区間の全文のどれかに動きが在るか。
#[cfg_attr(not(test), expect(dead_code))]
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

/// 文字の領域の物理寸・位置・余白を返す。`moves` が偽、または余白込みが上限を越えるときの余白は 0。
#[cfg_attr(not(test), expect(dead_code))]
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
    let flat = TextArea {
        region_size,
        offset: (
            contract.to_physical(ImagePx(origin.0 + left)).0,
            contract.to_physical(ImagePx(origin.1 + top)).0,
        ),
        margin: Margin::default(),
        over_limit: false,
    };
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
    let whole = (
        region_size
            .0
            .saturating_add(margin.left)
            .saturating_add(margin.right),
        region_size
            .1
            .saturating_add(margin.top)
            .saturating_add(margin.bottom),
    );
    if over_surface_limit(whole) {
        return TextArea {
            over_limit: true,
            ..flat
        };
    }
    TextArea { margin, ..flat }
}

/// 面の左上を原点とする字の矩形を文字の領域の大きさで切り、余白の分だけずらす（空になれば `None`）。
#[cfg_attr(not(test), expect(dead_code))]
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
