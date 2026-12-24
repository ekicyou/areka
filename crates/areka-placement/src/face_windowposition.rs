//! バルーンの面の `windowposition` を配置の材料へ入れ、標準の位置にあるバルーンだけを新しい面の
//! 標準の位置へ置き直す。
//!
//! 標準の位置は、シェルの切り替えの入れ直し（[`super::reseed::apply_shell_descript`]）・
//! バルーン位置初期化と同じ [`resolve_standard_scopes`] で解き、[`install_balloon`] で
//! 据え直す。窓の位置の記憶は書かない（面は台本の一時の状態）。
//! 拡大率の処理を待つスコープは面の値ごと預け、待ちの終わりに当てる（`waiting_balloon_ops`）。

use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;
use tracing::{info, warn};

use super::balloon_settled::record_settled;
use super::diag::PlacementRoute;
use super::display_scaling::write_standard_sizes;
use super::layout_basis::scope_waits;
use super::reseed::{StandardScope, install_balloon, resolve_standard_scopes};
use super::reset_pos::DefaultPlacementBasis;
use super::resolver::OffsetBase;
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{put_seat_state, seat_state, seat_windows};
use super::spawn::{BalloonLimit, GhostWindows};
use super::waiting_balloon_ops::{
    WaitingBalloonOp, defer_op, forget_basis_before_swap, has_waiting_ops, op_waits, waiting_face,
    waiting_ops,
};

/// 利用者がこのスコープのバルーンを標準の位置から動かした印（キャラ窓の entity に付ける）。
///
/// 付ける: ドラッグで追随の基準を据え直したとき（追随の `reestablish_balloon_follow`）・記憶から
/// 戻したずらしを使ったとき（[`mark_by_base`]）。外す: 標準の位置へ据え直したとき（`install_balloon` に標準を渡したとき）。
/// 値の比べで決めないのは、追随の換算と解き直しの丸めが食い違うから。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BalloonUserMoved;

/// 利用者のドラッグで追随の基準を据え直したキャラ窓 `c` に印を付ける（追随の持ち物が呼ぶ 1 行）。
pub(crate) fn mark_user_moved(world: &mut World, c: Entity) {
    world.entity_mut(c).insert(BalloonUserMoved);
}

/// 据えたずらしの基準 `base` で印を付け外しする。未係留の基準は記憶から戻したずらし
/// （`persist::merge_scope` の保存値の腕だけが作る・配置式の解は必ず係留済み）なので付け、
/// 係留済みの標準の基準なら外す。
pub(crate) fn mark_by_base(world: &mut World, c: Entity, base: OffsetBase) {
    if base.dpi.is_none() {
        mark_user_moved(world, c);
    } else {
        world.entity_mut(c).remove::<BalloonUserMoved>();
    }
}

/// `scope` の面の `windowposition` を材料（[`DefaultPlacementBasis`]）へ入れ、まだ動かしていない
/// バルーンを新しい面の標準の位置へ置き直す。置き直したか、待ちの終わりへ預けたら `true`。
///
/// - 拡大率の処理を待つ窓があれば、値が前と同じでも預ける（先に預けた別の面の値を戻すため）。
/// - 待っていなければ、値が前と同じなら何もしない（記録も無し）。
/// - 利用者が動かした印（[`BalloonUserMoved`]）の無いスコープだけを置き直す。ドラッグした・
///   記憶から戻したバルーンは位置を保ち、材料と画面の内に保つ指定（`BalloonLimit`）だけを替える。
/// - 材料・窓の一式が無ければ `warn!(event = "balloon_face_windowposition_skipped")` を出して
///   何もしない。変化 1 回につき `info!(event = "balloon_face_windowposition")` を 1 行。
pub fn apply_face_windowposition(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    wp: (WindowPosition, WindowPositionRaw),
) -> bool {
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return place_face_windowposition(world, seat, None, scope, wp);
    };
    if let Some(char_window) = windows.char_window(scope) {
        if defer_face(world, seat, &windows, scope, char_window, &wp) {
            return true;
        }
        forget_basis_before_swap(world, char_window);
    }
    let moved = place_face_windowposition(world, seat, Some(&windows), scope, wp);
    if moved
        && let (Some(char_window), Some(balloon_window)) =
            (windows.char_window(scope), windows.balloon_window(scope))
    {
        write_standard_sizes(world, char_window, balloon_window);
    }
    moved
}

/// 拡大率の処理を待つスコープなら面の値を預けて真を返す。
fn defer_face(
    world: &mut World,
    seat: GhostSeatId,
    windows: &GhostWindows,
    scope: usize,
    char_window: Entity,
    wp: &(WindowPosition, WindowPositionRaw),
) -> bool {
    let queued = has_waiting_ops(world, char_window);
    if !queued && !windows.scopes().any(|s| scope_waits(world, windows, s)) {
        return false;
    }
    let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat) else {
        return false;
    };
    // 新しい面が言葉の位置をやめると、左右が自動の側へ替わることがある。
    let mut balloon = basis.balloon.clone();
    balloon.windowpositions.insert(scope, wp.clone());
    let standard = resolve_standard_scopes(world, windows, &basis.source, &balloon)
        .into_iter()
        .find(|s| s.running.input.scope == scope);
    let side_auto = standard.as_ref().is_some_and(|s| s.settled.by_auto);
    if !queued && !op_waits(world, windows, scope, char_window, side_auto) {
        return false;
    }

    let queued_wp = waiting_face(world, char_window);
    if queued_wp == Some(wp) {
        return true;
    }
    let changed = queued_wp.or(basis.balloon.windowpositions.get(&scope)) != Some(wp);
    // 預けた初期化とシェルの切り替えは、当たると利用者が動かした印を付け外しする。
    let untouched = waiting_ops(world, char_window)
        .rev()
        .find_map(|op| match op {
            WaitingBalloonOp::Reset { .. } => Some(true),
            WaitingBalloonOp::Shell { restored, .. } => Some(restored.is_empty()),
            WaitingBalloonOp::Script { .. } | WaitingBalloonOp::Face { .. } => None,
        })
        .unwrap_or_else(|| !world.entity(char_window).contains::<BalloonUserMoved>());
    let op = WaitingBalloonOp::Face {
        wp: wp.clone(),
        side_auto,
    };
    defer_op(world, seat, scope, char_window, op);
    if changed
        && untouched
        && let Some(standard) = standard
    {
        write_standard_sizes(world, char_window, standard.running.balloon_window);
    }
    true
}

/// 面の値を材料へ入れ、動かしていないバルーンを据え直す。据え直したら真。
///
/// 標準の位置の材料（`StandardSizes`）は書かない。
fn place_face_windowposition(
    world: &mut World,
    seat: GhostSeatId,
    windows: Option<&GhostWindows>,
    scope: usize,
    wp: (WindowPosition, WindowPositionRaw),
) -> bool {
    let skipped = |reason: &str| {
        warn!(
            event = "balloon_face_windowposition_skipped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope, reason, "面の windowposition を配置へ入れる材料が無いので何もしない"
        );
        false
    };
    let Some(basis) = seat_state::<DefaultPlacementBasis>(world, seat) else {
        return skipped("no_default_basis");
    };
    if basis.balloon.windowpositions.get(&scope) == Some(&wp) {
        return false;
    }
    let Some(windows) = windows else {
        return skipped("no_ghost_windows");
    };
    let mut new = basis.clone();
    new.balloon.windowpositions.insert(scope, wp);
    put_seat_state(world, seat, new);
    place_by_face(world, seat, windows, scope)
}

/// 席の今の材料の面の値で、動かしていないバルーンを据え直す。据え直したら真。
///
/// 標準の位置の材料（`StandardSizes`）は書かない。
pub(crate) fn place_by_face(
    world: &mut World,
    seat: GhostSeatId,
    windows: &GhostWindows,
    scope: usize,
) -> bool {
    let standard = seat_state::<DefaultPlacementBasis>(world, seat).and_then(|basis| {
        resolve_standard_scopes(world, windows, &basis.source, &basis.balloon)
            .into_iter()
            .find(|s| s.running.input.scope == scope)
    });
    let moved = match standard {
        Some(StandardScope {
            running,
            placement,
            settled,
        }) => {
            let untouched = !world
                .entity(running.char_window)
                .contains::<BalloonUserMoved>();
            if untouched {
                install_balloon(
                    world,
                    &running,
                    &placement,
                    settled,
                    PlacementRoute::Restore,
                );
            } else {
                // 動かしたバルーンは置き直さないが、以後のずらしは新しい面の標準から測るので、
                // 側の控えと画面の内に保つ指定は新しい面の値にする。
                record_settled(world, running.char_window, settled);
                world
                    .entity_mut(running.balloon_window)
                    .insert(BalloonLimit(placement.balloon_limit));
            }
            untouched
        }
        // 解けなかった理由は resolve_standard_scopes が warn で残している。
        None => false,
    };
    info!(
        event = "balloon_face_windowposition",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope, moved, "面の windowposition を配置の材料へ入れた"
    );
    moved
}

#[cfg(test)]
#[path = "face_windowposition_tests.rs"]
mod tests;
