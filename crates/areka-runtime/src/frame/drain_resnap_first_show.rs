//! 窓の初めての表示の詰め直し（確定の前のスコープ 0・確定の後のスコープ 2 以降）と、鎖の確定が
//! 動かした窓の既定の位置の書き直し。

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::{debug, info};
use wintf::ecs::WindowPos;

use areka_placement::chain_finalize::{
    ChainFinalized, KeepReason, PairDecision, ScopeChainState, mark_non_positive_widths,
};
use areka_placement::chain_realign::ChainRealignPending;
use areka_placement::chain_rule::{BootChain, boot_chain};
use areka_placement::first_show::{FIRST_UNWAITED_SCOPE, ShownOnce, awaits_first_show};
use areka_placement::follow::{
    ChainPlacement, ClampScene, move_window_to, place_chain_in_work_area,
};
use areka_placement::persist::persist_unremembered_char_positions;
use areka_placement::resolver::PointPx;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::{seat_state, seat_windows, seat_windows_mut};
use areka_placement::shiori_defaults;

use super::{PhysicalSizeSource, shell_target};
use crate::target_map::window_scope;

/// 初めて絵が出たスコープ 2 以降の窓に [`ShownOnce`] を付け、鎖の確定の後ならその窓から番号の大きい
/// 側を詰め直す（鎖の確定の相の頭で毎巡呼ぶ）。
///
/// 確定の前は印を付けるだけで、確定がその窓を鎖に入れる。確定の後は窓の大きさが絵の大きさに
/// 揃った巡に印を付け、初めて表示した窓のうち一番小さい番号から詰め直し、記憶に位置の無い窓の
/// 位置を保存する。拡大率の後の詰め直しの武装中は、それが済むまで待つ。
pub(super) fn note_first_shows<S: PhysicalSizeSource + ?Sized>(
    source: &S,
    seat: GhostSeatId,
    world: &mut World,
) {
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return;
    };
    let fresh: Vec<(usize, Entity, (i32, i32))> = ghost_windows
        .scopes()
        .filter(|&scope| scope >= FIRST_UNWAITED_SCOPE)
        .filter_map(|scope| {
            let window = ghost_windows.char_window(scope)?;
            if !awaits_first_show(world, scope, window) {
                return None;
            }
            Some((scope, window, shown_size(source, scope)?))
        })
        .collect();
    if fresh.is_empty() {
        return;
    }
    let finalized = seat_state::<ChainFinalized>(world, seat).is_some();
    if finalized && seat_state::<ChainRealignPending>(world, seat).is_some() {
        return;
    }
    let landed: Vec<(usize, Entity)> = fresh
        .into_iter()
        .filter(|&(_, window, size)| !finalized || window_size(world, window) == Some(size))
        .map(|(scope, window, _)| (scope, window))
        .collect();
    let Some(&(first, _)) = landed.first() else {
        return;
    };
    for &(scope, window) in &landed {
        world.entity_mut(window).insert(ShownOnce);
        debug!(
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            finalized,
            "chain_first_show: スコープ 2 以降の窓を初めて表示した"
        );
    }
    if finalized {
        repack_from(world, seat, first);
        persist_unremembered_char_positions(world, seat);
    }
}

/// スコープ 1 の初めての表示を待つ間に絵が出たスコープ 0 の既定位置を、出ている大きさで一度だけ解き直し、
/// [`ShownOnce`] を付ける。動かす条件と式は起動の確定と同じ（[`boot_chain`]）。
///
/// `states`・`targets` は打ち切られた走査の積み残し（スコープ 0 がまだなら空・出ていればスコープ 0 だけ）。
pub(super) fn settle_shown_head(
    world: &mut World,
    seat: GhostSeatId,
    states: &[ScopeChainState],
    targets: &[(usize, Entity, PointPx)],
) {
    let Some(&(scope, window, _)) = targets.first() else {
        return;
    };
    if world.get::<ShownOnce>(window).is_some() {
        return;
    }
    world.entity_mut(window).insert(ShownOnce);
    let moves = boot_chain(world, seat, states, targets, 0).resolved;
    for m in &moves {
        info!(
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            from_x = m.from.x,
            to_x = m.to.x,
            "chain_first_show: 相方の表示を待たずに本体の既定位置を実表示寸で解き直した"
        );
        move_window_to(world, window, m.to.x, m.to.y);
    }
    carry_moves_to_defaults(world, seat, &moves);
}

/// 起動の確定が既定位置を解き直す番号の下限。[`settle_shown_head`] が済ませたスコープ 0 は解き直さない。
pub(super) fn first_unsettled_scope(world: &World, targets: &[(usize, Entity, PointPx)]) -> usize {
    let settled = targets
        .first()
        .is_some_and(|&(scope, window, _)| scope == 0 && world.get::<ShownOnce>(window).is_some());
    usize::from(settled)
}

/// 席の SHIORI の既定位置の預かりを材料へ合流させる。絵が 1 つでも出ていれば窓は動かさない。
pub(in crate::frame) fn merge_shiori_defaults<S: PhysicalSizeSource + ?Sized>(
    source: &S,
    seat: GhostSeatId,
    world: &mut World,
) {
    shiori_defaults::apply_pending(world, seat, &|scope| shown_size(source, scope).is_some());
}

/// 出ている絵の物理寸（正の値のときだけ）。
fn shown_size<S: PhysicalSizeSource + ?Sized>(source: &S, scope: usize) -> Option<(i32, i32)> {
    let (w, h) = source.physical_size(shell_target(window_scope(scope)?))?;
    let (w, h) = (i32::try_from(w).ok()?, i32::try_from(h).ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

fn window_size(world: &World, window: Entity) -> Option<(i32, i32)> {
    let size = world.get::<WindowPos>(window)?.size?;
    Some((size.width, size.height))
}

/// 番号の小さい側で `first` の直前の表示済みの窓（鎖に無ければ鎖の頭）を基準に、`first` から番号の
/// 大きい表示済みの窓を、今の位置と大きさで起動の確定と同じ決めで詰め直す。記憶から戻した窓は動かさない。
fn repack_from(world: &mut World, seat: GhostSeatId, first: usize) {
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return;
    };
    let mut states: Vec<ScopeChainState> = Vec::new();
    let mut targets: Vec<(usize, Entity, PointPx)> = Vec::new();
    for scope in ghost_windows.scopes() {
        let Some(window) = ghost_windows.char_window(scope) else {
            continue;
        };
        if awaits_first_show(world, scope, window) {
            continue;
        }
        let Some((pos, size)) = world
            .get::<WindowPos>(window)
            .and_then(|wp| wp.position.zip(wp.size))
        else {
            debug!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                "chain_first_show: 位置か大きさの無い窓は詰め直しの鎖に入れない"
            );
            continue;
        };
        states.push(ScopeChainState {
            scope,
            current_x: pos.x,
            width: size.width,
            default_x: ghost_windows.default_char_pos(scope).map(|p| p.x),
        });
        targets.push((scope, window, PointPx { x: pos.x, y: pos.y }));
    }
    let BootChain {
        mut slots,
        states,
        targets,
        resolved,
    } = boot_chain(world, seat, &states, &targets, first);
    let start = slots.iter().rposition(|s| s.scope < first).unwrap_or(0);
    let (slots, states, targets) = (&mut slots[start..], &states[start..], &targets[start..]);
    let Some(base) = slots.first().map(|s| s.scope) else {
        return;
    };
    for (slot, state) in slots.iter_mut().zip(states) {
        if state.default_x.is_none() {
            slot.decision = PairDecision::Keep(KeepReason::ExplicitlyPlaced);
        }
    }
    mark_non_positive_widths(slots);
    let placed = place_chain_in_work_area(world, slots, targets, |_| ClampScene::BootRepack);
    let moves: Vec<ChainPlacement> = resolved
        .into_iter()
        .chain(placed)
        .filter(|p| p.to != p.from)
        .collect();
    info!(
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope = first,
        base_scope = base,
        moved = moves.len(),
        "chain_first_show: 初めて表示した窓から番号の大きい側を詰め直した"
    );
    for m in &moves {
        if let Some(&(_, entity, _)) = targets.iter().find(|(s, _, _)| *s == m.scope) {
            move_window_to(world, entity, m.to.x, m.to.y);
        }
    }
    carry_moves_to_defaults(world, seat, &moves);
}

/// 鎖の並べ直しで動かした窓の既定の位置を、置いた位置へ揃える（以後の「既定配置のまま」の判定と
/// 並べ終えた時点の保存が置いた後を基準に働く）。
///
/// 動かすのは `move_window_to`＝明示操作の経路なので、単一の窓書込口は既定の位置を運ばない。
/// Y は元の既定の Y を残し、寄せが縦に収めたときだけ寄せた後の Y を載せる（今の Y を載せると、
/// 既定と違う Y が既定へ入り得て、保存の「動かされていない」の判定を化かす）。
pub(super) fn carry_moves_to_defaults(
    world: &mut World,
    seat: GhostSeatId,
    moves: &[ChainPlacement],
) {
    if moves.is_empty() {
        return;
    }
    let ghost = seat_ghost_name(world, seat).to_owned();
    let Some(mut ghost_windows) = seat_windows_mut(world, seat) else {
        return;
    };
    for m in moves {
        // 既定の位置が無いのは記憶から戻した窓を覚えた印で隣り合わせた組。既定の位置を
        // 付けないので、並べ終えた時点の保存はこの窓の位置を書かない。
        let Some(old_default) = ghost_windows.default_char_pos(m.scope) else {
            debug!(
                seat = %seat,
                ghost = ghost.as_str(),
                scope = m.scope,
                "chain_finalize: 記憶から戻した窓を隣り合わせたので既定の位置を付けない（記憶に書かない・6.6）"
            );
            continue;
        };
        let y = if m.to.y != m.from.y {
            m.to.y
        } else {
            old_default.y
        };
        ghost_windows.set_default_char_pos(m.scope, PointPx { x: m.to.x, y });
    }
}
