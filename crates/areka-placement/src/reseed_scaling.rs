//! 表示倍率の変わりで、スコープのバルーンの標準の位置を解き直す。
//!
//! 起動は採寸した大きさで標準の位置を解き、後で表示した面の大きさが違っても解き直さない。
//! 窓の今の大きさから解くと起動と違う位置になるので、解いたときの元の大きさ（`StandardSizes`）
//! × 今の描く倍率から解き、材料は書き換えない。

use std::collections::BTreeSet;

use bevy_ecs::world::World;
use tracing::warn;
use wintf::ecs::WindowDragging;

use super::diag::PlacementRoute;
use super::face_windowposition::BalloonUserMoved;
use super::reseed::{Layer, SideRule, SizeSource, StandardScope, install_balloon, resolve_scopes};
use super::reset_pos::DefaultPlacementBasis;
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{seat_state, seat_windows};
use super::spawn::BalloonKeywordBase;

/// `scopes` のうち、表示倍率の変わりで標準の位置を解き直すスコープ（利用者がバルーンを動かしておらず、ドラッグの最中でもないもの）を返す。
pub fn scaling_reseed_scopes(
    world: &World,
    seat: GhostSeatId,
    scopes: &BTreeSet<usize>,
) -> BTreeSet<usize> {
    let Some(windows) = seat_windows(world, seat) else {
        return BTreeSet::new();
    };
    scopes
        .iter()
        .copied()
        .filter(|&scope| {
            windows
                .char_window(scope)
                .is_some_and(|c| !world.entity(c).contains::<BalloonUserMoved>())
                && windows
                    .balloon_window(scope)
                    .is_some_and(|b| !world.entity(b).contains::<WindowDragging>())
        })
        .collect()
}

/// 言葉で決めた位置の材料（`BalloonKeywordBase`）を `scopes` のキャラクターの窓から外し、在ったスコープを返す。
///
/// 材料は「キャラクターの最初の大きさの変わり」で 1 回だけ使われるので、表示倍率の変わりがそれを使い切らないよう、
/// 窓の大きさを変える前に外し、[`reseed_for_scaling`] に返したスコープを渡して戻す。
pub fn take_keyword_bases(
    world: &mut World,
    seat: GhostSeatId,
    scopes: &BTreeSet<usize>,
) -> BTreeSet<usize> {
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return BTreeSet::new();
    };
    scopes
        .iter()
        .copied()
        .filter(|&scope| {
            windows
                .char_window(scope)
                .is_some_and(|c| world.entity_mut(c).take::<BalloonKeywordBase>().is_some())
        })
        .collect()
}

/// 表示倍率の変わりの後に、`scopes` の標準の位置を解き直してバルーンを付け直す。
///
/// descript と台本の値の層で解き、`scopes` に入らないスコープのバルーンには触らない。
/// 言葉で決めた位置の材料は `keyword_pending`（まだ使われていなかったスコープ）にだけ新しい値で戻す。
/// 材料の無いスコープは `warn!`（`event = "reseed_skipped"`）を残して今の位置のまま。
pub fn reseed_for_scaling(
    world: &mut World,
    seat: GhostSeatId,
    scopes: &BTreeSet<usize>,
    keyword_pending: &BTreeSet<usize>,
) {
    let skipped = |world: &World, reason: &str| {
        warn!(
            event = "reseed_skipped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason,
            "reseed: 表示倍率の変わりで標準の位置を解き直す材料が無い（今の位置のまま）"
        );
    };
    let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat).cloned() else {
        return skipped(world, "no_default_basis");
    };
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return skipped(world, "no_ghost_windows");
    };
    let solved = resolve_scopes(
        world,
        &windows,
        &basis.source,
        &basis.balloon,
        Layer::Script,
        SizeSource::Standard,
        SideRule::Keep,
    );
    for StandardScope {
        running,
        mut placement,
        settled,
    } in solved
    {
        let scope = running.input.scope;
        if !scopes.contains(&scope) {
            continue;
        }
        if !keyword_pending.contains(&scope) {
            placement.balloon_keyword_base = None;
        }
        install_balloon(
            world,
            &running,
            &placement,
            settled,
            PlacementRoute::Restore,
        );
    }
}

#[cfg(test)]
#[path = "reseed_scaling_tests.rs"]
mod tests;
