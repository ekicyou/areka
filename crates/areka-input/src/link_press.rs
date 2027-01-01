//! リンクの上で始まった右ボタンの押下の控えと、離した所が同じリンクかの判定。

use areka_emo_text::actor::ChoiceHitRow;
use areka_emo_text::place::PlaceKey;
use areka_emo_text::state::SpanKind;
use areka_placement::seat::GhostSeatId;
use areka_placement::spawn::BalloonWindowMarker;
use areka_runtime::link_text::copy_candidates;
use areka_runtime::target_map::window_scope;
use bevy_ecs::prelude::*;
use wintf::ecs::pointer::PointerState;

use crate::balloon::{balloon_link_under, hit_choice_row};
use crate::char_scope;
use crate::shell_box_handler::box_link_under;

/// 押したリンクの身元。題は再生中に伸びるので持たない。World に高々 1 つ。
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct PressedLink {
    pub(crate) seat: GhostSeatId,
    pub(crate) place: PlaceKey,
    pub(crate) kind: SpanKind,
    pub(crate) ordinal: usize,
    pub(crate) id: String,
    pub(crate) references: Vec<String>,
}

/// 点の下のリンク。
pub(crate) struct LinkAt {
    pub key: PressedLink,
    /// 当たった行の写し（題と、コピーの候補の元）。
    pub row: ChoiceHitRow,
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

/// 当たりの行から引く。押せる範囲が無い・当たらないときは `None`。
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
    Some(LinkAt {
        key: PressedLink {
            seat,
            place,
            kind: row.kind,
            ordinal: row.ordinal,
            id: row.id.clone(),
            references: row.references.clone(),
        },
        row: row.clone(),
    })
}

/// 右の押下で控える身元。コピーの候補が無いリンクは控えない。
pub(crate) fn copy_key(link: LinkAt) -> Option<PressedLink> {
    (!copy_candidates(&link.row).is_empty()).then_some(link.key)
}

/// 右の押下なら前の控えを消す。門を見るより前に呼ぶ。
pub(crate) fn forget_on_right_press(world: &mut World, state: &PointerState) {
    if state.right_down {
        world.remove_resource::<PressedLink>();
    }
}

/// 右の離し 1 回。控えを取り出し、離した点の下のリンクと比べる。
pub fn take_link_release(world: &mut World, window: Entity, state: &PointerState) -> LinkRelease {
    if !state.released.right {
        return LinkRelease::NoLink;
    }
    let Some(pressed) = world.remove_resource::<PressedLink>() else {
        return LinkRelease::NoLink;
    };
    let (scope, released) = match world.get::<BalloonWindowMarker>(window) {
        Some(marker) => (
            window_scope(marker.scope),
            balloon_link_under(world, window, state),
        ),
        None => (
            char_scope(world, window),
            box_link_under(world, window, state),
        ),
    };
    match scope {
        Some(scope) => judge_release(&pressed, scope, released),
        None => LinkRelease::Left,
    }
}

/// リンクの上で右ボタンが押された控えを World へ書く（テスト用）。どの窓で離しても `Left` になる。
#[cfg(any(test, feature = "test-support"))]
pub fn press_link_for_test(world: &mut World) {
    world.insert_resource(PressedLink {
        seat: GhostSeatId::FIRST,
        place: PlaceKey::balloon(&"0".into()),
        kind: SpanKind::Choice,
        ordinal: 0,
        id: "pressed-for-test".to_owned(),
        references: Vec::new(),
    });
}

/// 控えと、離した点の下のリンクを比べる。`scope` は離した窓のスコープ番号。
fn judge_release(pressed: &PressedLink, scope: u32, released: Option<LinkAt>) -> LinkRelease {
    let Some(link) = released.filter(|link| link.key == *pressed) else {
        return LinkRelease::Left;
    };
    let candidates = copy_candidates(&link.row);
    if candidates.is_empty() {
        return LinkRelease::Left;
    }
    LinkRelease::Same {
        seat: link.key.seat,
        scope,
        candidates,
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
