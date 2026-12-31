//! リンクの上で始まった右ボタンの押下の控えと、離した所が同じリンクかの判定。

use areka_emo_text::actor::ChoiceHitRow;
use areka_emo_text::place::PlaceKey;
use areka_emo_text::state::SpanKind;
use areka_placement::seat::GhostSeatId;
use areka_runtime::link_text::copy_candidates;
use bevy_ecs::prelude::*;
use wintf::ecs::pointer::PointerState;

use crate::balloon::hit_choice_row;

/// 押したリンクの身元。題は再生中に伸びるので持たない。World に高々 1 つ。
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct PressedLink {
    seat: GhostSeatId,
    place: PlaceKey,
    kind: SpanKind,
    ordinal: usize,
    id: String,
    references: Vec<String>,
}

/// 点の下の、コピーの候補のあるリンク。
pub(crate) struct LinkAt {
    pub key: PressedLink,
    pub candidates: Vec<String>,
}

/// 右ボタンの離し 1 回の結論。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkRelease {
    /// リンクの上で始まった右クリックではない。
    NoLink,
    /// 押したリンクの外で離した。
    Left,
    /// 押したリンクの上で離した。候補は離した時のもの。
    Same {
        seat: GhostSeatId,
        scope: u32,
        candidates: Vec<String>,
    },
}

/// 当たりの行から引く。押せる範囲が無い・当たらない・候補が無いときは `None`。
pub(crate) fn link_at(
    seat: GhostSeatId,
    place: PlaceKey,
    active: bool,
    rows: &[ChoiceHitRow],
    x: f32,
    y: f32,
) -> Option<LinkAt> {
    if !active {
        return None;
    }
    let row = &rows[hit_choice_row(rows, x, y)?];
    let candidates = copy_candidates(row);
    (!candidates.is_empty()).then(|| LinkAt {
        key: PressedLink {
            seat,
            place,
            kind: row.kind,
            ordinal: row.ordinal,
            id: row.id.clone(),
            references: row.references.clone(),
        },
        candidates,
    })
}

/// 右の押下なら前の控えを消す。門を見るより前に呼ぶ。
pub(crate) fn forget_on_right_press(world: &mut World, state: &PointerState) {
    if state.right_down {
        world.remove_resource::<PressedLink>();
    }
}

/// 控えと、離した点の下のリンクを比べる。`scope` は離した窓のスコープ番号。
fn judge_release(pressed: &PressedLink, scope: u32, released: Option<LinkAt>) -> LinkRelease {
    match released {
        Some(link) if link.key == *pressed => LinkRelease::Same {
            seat: link.key.seat,
            scope,
            candidates: link.candidates,
        },
        _ => LinkRelease::Left,
    }
}

#[cfg(test)]
#[path = "link_press_balloon_tests.rs"]
mod balloon_tests;
#[cfg(test)]
#[path = "link_press_box_tests.rs"]
mod box_tests;
#[cfg(test)]
#[path = "link_press_tests.rs"]
mod tests;
