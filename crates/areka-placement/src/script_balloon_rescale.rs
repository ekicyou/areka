//! 拡大率の変わりで、台本のバルーンを標準の位置と利用者のずらしから組み直す。
//!
//! 窓の大きさを変える前に [`capture_script_shifts`] で標準とずらしを求め、変え終えた後に
//! [`rebuild_script_balloons`] で新しい標準へ、比を掛けたずらしを足す。位置の差の全体に比を掛けると、
//! 標準の側に入っている大きさの違いを二重に数えるか取りこぼす。

use std::collections::BTreeSet;

use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;
use tracing::{debug, info, warn};

use super::balloon_lock::balloon_dragged;
use super::balloon_settled::record_settled;
use super::diag::PlacementRoute;
use super::display_scaling::write_standard_sizes;
use super::face_windowposition::{BalloonUserMoved, mark_user_moved};
use super::follow::{BalloonFollow, OffsetRescale, rescale_follow_offset};
use super::reseed::{StandardScope, install_balloon, resolve_standard_scopes};
use super::reset_pos::DefaultPlacementBasis;
use super::resolver::{OffsetBase, PointPx, ScopeInput};
use super::script_balloon::{ScriptBalloonUnsettled, is_script_placed};
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{seat_state, seat_windows};
use super::spawn::{BalloonKeywordBase, GhostWindowMarker};
use super::waiting_balloon_ops::BasisBeforeSwap;

/// 拡大率の相の前に求めた、席の台本のバルーンの標準とずらし。
#[derive(Debug, Default)]
pub struct ScriptShifts(Vec<ScriptShift>);

#[derive(Debug)]
struct ScriptShift {
    /// 進む窓を持つスコープか。偽なら、ほかのスコープの幅で標準が替わったときだけ据え直す。
    proceeds: bool,
    user_moved: bool,
    keyword_pending: bool,
    standard: PointPx,
    /// 利用者のずらしと、それを測った拡大率・表示倍率。
    shift: OffsetBase,
    input: ScopeInput,
}

/// 比を掛ける元のずらしと、それを掛けて据えたずらし（キャラクターの窓の控え）。
///
/// 丸めた値に次の比を掛け続けると往復で元へ戻らないので、丸める前の値を残す。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct UserShiftOrigin {
    origin: OffsetBase,
    placed: OffsetBase,
}

/// 窓の今の状態で、席の台本のバルーンの標準と利用者のずらしを求める。
///
/// `proceed` は拡大率の変わりを反映するスコープ。反映ずみの拡大率を控える前・窓の大きさを変える前に呼ぶ。
/// 利用者がドラッグしているバルーンは外す（動かせない指定で効かないドラッグは外さない）。
pub fn capture_script_shifts(
    world: &World,
    seat: GhostSeatId,
    proceed: &BTreeSet<usize>,
) -> ScriptShifts {
    let Some(windows) = seat_windows(world, seat) else {
        debug!(
            event = "script_balloon_shifts_uncaptured",
            seat = %seat,
            reason = "no_ghost_windows",
            "席に窓が無いので台本のバルーンのずらしを求めない"
        );
        return ScriptShifts::default();
    };
    let scopes: Vec<usize> = windows
        .scopes()
        .filter(|&scope| {
            windows
                .char_window(scope)
                .is_some_and(|c| is_script_placed(world, c))
        })
        .filter(|&scope| {
            let dragged = windows
                .balloon_window(scope)
                .is_some_and(|b| balloon_dragged(world, b));
            if dragged && proceed.contains(&scope) {
                info!(
                    event = "script_balloon_reanchor_skipped",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    scope,
                    reason = "balloon_dragging",
                    "ドラッグ中のバルーンは拡大率の変わりで置き直さない"
                );
            }
            !dragged
        })
        .collect();
    if scopes.is_empty() {
        return ScriptShifts::default();
    }
    let solved = solve(world, seat);
    let shifts = scopes.into_iter().filter_map(|scope| {
        let captured = standard_of(&solved, scope).and_then(|standard| {
            capture_one(world, standard, proceed.contains(&scope)).ok_or("no_balloon_follow")
        });
        captured
            .inspect_err(|reason| warn_skipped(world, seat, scope, reason))
            .ok()
    });
    ScriptShifts(shifts.collect())
}

fn capture_one(world: &World, standard: &StandardScope, proceeds: bool) -> Option<ScriptShift> {
    let StandardScope {
        running, placement, ..
    } = standard;
    let char_window = world.entity(running.char_window);
    let at = char_window.get::<BalloonFollow>()?.offset();
    let standard = placement.balloon_offset;
    Some(ScriptShift {
        proceeds,
        user_moved: char_window.contains::<BalloonUserMoved>(),
        keyword_pending: char_window.contains::<BalloonKeywordBase>(),
        standard,
        shift: OffsetBase {
            offset: PointPx {
                x: at.x.saturating_sub(standard.x),
                y: at.y.saturating_sub(standard.y),
            },
            dpi: Some(running.dpi),
            zoom: running.zooms.shell,
        },
        input: running.input,
    })
}

/// 窓の処理を終えた後の状態で標準を解き直し、利用者のずらしに比を掛けて足した位置へ据える。
///
/// 標準を解けないスコープは、窓の処理が比だけを掛けた値のまま残す。
pub fn rebuild_script_balloons(
    world: &mut World,
    seat: GhostSeatId,
    shifts: ScriptShifts,
    route: PlacementRoute,
) {
    if shifts.0.is_empty() {
        return;
    }
    let solved = solve(world, seat);
    for before in shifts.0 {
        let scope = before.input.scope;
        let rebuilt = standard_of(&solved, scope)
            .and_then(|after| rebuild_one(world, seat, &before, after, route));
        if let Err(reason) = rebuilt {
            warn_skipped(world, seat, scope, reason);
        }
    }
}

fn rebuild_one(
    world: &mut World,
    seat: GhostSeatId,
    before: &ScriptShift,
    after: &StandardScope,
    route: PlacementRoute,
) -> Result<(), &'static str> {
    let StandardScope {
        running,
        placement,
        settled,
    } = after;
    let standard = placement.balloon_offset;
    let changed = before.shift.dpi != Some(running.dpi) || before.input != running.input;
    if !(before.proceeds && changed) && (before.user_moved || before.standard == standard) {
        return Ok(());
    }
    let char_window = running.char_window;
    let mut placement = *placement;
    if before.user_moved {
        let shift = scale_user_shift(world, char_window, before.shift, after)?;
        placement.balloon_offset = PointPx {
            x: standard.x.saturating_add(shift.offset.x),
            y: standard.y.saturating_add(shift.offset.y),
        };
        placement.balloon_offset_base = OffsetBase {
            offset: placement.balloon_offset,
            ..shift
        };
    }
    if before.user_moved || !before.keyword_pending {
        placement.balloon_keyword_base = None;
    }
    install_balloon(world, running, &placement, *settled, route);
    write_standard_sizes(world, char_window, running.balloon_window);
    if before.user_moved {
        // 基準に DPI が付くと据え直しが印を外すので付け直す。
        mark_user_moved(world, char_window);
    }
    if let Some(mut marker) = world.get_mut::<ScriptBalloonUnsettled>(char_window) {
        marker.provisional = standard;
    }
    info!(
        event = "script_balloon_reanchored",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope = running.input.scope,
        before_w = before.input.balloon_size.w,
        before_h = before.input.balloon_size.h,
        after_w = running.input.balloon_size.w,
        after_h = running.input.balloon_size.h,
        before_dpi = before.shift.dpi.map(|dpi| dpi.dpi_x),
        after_dpi = running.dpi.dpi_x,
        user_moved = before.user_moved,
        "拡大率の変わりで台本のバルーン位置を据え直した"
    );
    Ok(())
}

/// ずらし `shift` を `after` の描く倍率に直し、元のずらしと一緒に控える。
fn scale_user_shift(
    world: &mut World,
    char_window: Entity,
    shift: OffsetBase,
    after: &StandardScope,
) -> Result<OffsetBase, &'static str> {
    let origin = world
        .get::<UserShiftOrigin>(char_window)
        .filter(|note| note.placed == shift)
        .map_or(shift, |note| note.origin);
    let (dpi, zoom) = (after.running.dpi, after.running.zooms.shell);
    let offset = match rescale_follow_offset(&origin, dpi, zoom) {
        OffsetRescale::Unchanged => origin.offset,
        OffsetRescale::Anchored {
            offset, saturated, ..
        }
        | OffsetRescale::Rescaled { offset, saturated } => {
            if saturated {
                warn!(
                    event = "script_balloon_shift_saturated",
                    entity = ?char_window,
                    origin = ?origin.offset,
                    ?offset,
                    "利用者のずらしの換算が i32 域を超えたので飽和値を採る"
                );
            }
            offset
        }
        OffsetRescale::Unresolved { .. } => return Err("shift_ratio_unresolved"),
    };
    let placed = OffsetBase {
        offset,
        dpi: Some(dpi),
        zoom,
    };
    world
        .entity_mut(char_window)
        .insert(UserShiftOrigin { origin, placed });
    Ok(placed)
}

/// 利用者がバルーンを動かして追従の基準が替わったので、丸める前のずらしの控えを外す。
pub(crate) fn forget_shift_origin(world: &mut World, char_window: Entity) {
    world.entity_mut(char_window).remove::<UserShiftOrigin>();
}

/// 離したバルーンの側を今の材料で控え直し、着地の前なら仮の標準も今の標準にする。
///
/// ドラッグ中は、台本の値・大きさ・拡大率が替わってもどちらも直さない。仮の標準を古いまま残すと、
/// 着地の時にその差が離した位置へ足される。
pub(crate) fn note_released_standard(world: &mut World, char_window: Entity) {
    match solve_window(world, char_window) {
        Ok(StandardScope {
            placement, settled, ..
        }) => {
            record_settled(world, char_window, settled);
            if let Some(mut marker) = world.get_mut::<ScriptBalloonUnsettled>(char_window) {
                marker.provisional = placement.balloon_offset;
            }
        }
        Err(reason) => warn!(
            event = "balloon_release_unnoted",
            entity = ?char_window,
            reason,
            "標準を解けないので、離したバルーンの側と着地の前の仮の標準を直さない"
        ),
    }
}

fn solve_window(world: &World, char_window: Entity) -> Result<StandardScope, &'static str> {
    let seat = world
        .get::<GhostWindowMarker>(char_window)
        .ok_or("no_ghost_window_marker")?
        .seat;
    solve(world, seat)?
        .into_iter()
        .find(|s| s.running.char_window == char_window)
        .ok_or("not_resolved")
}

/// 席の材料が待ちの間に入れ替わったスコープは、入れ替わる前の材料で解く。
fn solve(world: &World, seat: GhostSeatId) -> Result<Vec<StandardScope>, &'static str> {
    let windows = seat_windows(world, seat).ok_or("no_ghost_windows")?;
    let basis = seat_state::<DefaultPlacementBasis>(world, seat).ok_or("no_default_basis")?;
    let resolve = |basis: &DefaultPlacementBasis| {
        resolve_standard_scopes(world, windows, &basis.source, &basis.balloon)
    };
    let solved = resolve(basis).into_iter().filter_map(|standard| {
        match world.get::<BasisBeforeSwap>(standard.running.char_window) {
            Some(BasisBeforeSwap(before)) => resolve(before)
                .into_iter()
                .find(|s| s.running.char_window == standard.running.char_window),
            None => Some(standard),
        }
    });
    Ok(solved.collect())
}

fn standard_of<'a>(
    solved: &'a Result<Vec<StandardScope>, &'static str>,
    scope: usize,
) -> Result<&'a StandardScope, &'static str> {
    solved
        .as_ref()
        .map_err(|reason| *reason)?
        .iter()
        .find(|s| s.placement.scope == scope)
        .ok_or("not_resolved")
}

fn warn_skipped(world: &World, seat: GhostSeatId, scope: usize, reason: &str) {
    warn!(
        event = "script_balloon_reanchor_skipped",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        reason,
        "拡大率の変わりで台本のバルーン位置を据え直せない（比だけを掛けた位置のまま）"
    );
}

#[cfg(test)]
#[path = "script_balloon_rescale_tests.rs"]
mod tests;
