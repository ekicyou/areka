//! balloon の子: 窓の外へ出たときのホバー解除（`clear_balloon_hover_on_leave`・離脱の排他システム）。

use std::cell::Cell;
use std::rc::Rc;

use areka_emo_text::place::PlaceKey;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use wintf::ecs::common::{CachedQuery, with_cached_query};
use wintf::ecs::find_owner_window;
use wintf::ecs::pointer::PointerLeave;

use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut, seat_ghost_name};
use areka_placement::spawn::BalloonWindowMarker;
use areka_runtime::balloon_hover::BalloonHover;

use super::{BalloonWiring, apply_hover, hover_action};

// ---------------------------------------------------------------------------
// clear_balloon_hover_on_leave 排他システム
//
// 窓外離脱（WM_MOUSELEAVE）では `dispatch_pointer_events` が OnPointerExited/Entered を配送しないため、
// `PointerLeave` マーカーを読む排他システムが hover を解除する。
// ---------------------------------------------------------------------------

/// バルーン窓外離脱時の hover 解除（排他システム）。
///
/// `PointerLeave` を持つ entity のうちバルーン窓の所有のものだけを対象に scope を解決し、
/// `hover_action(active, None, last_injected)` で選択肢・アンカーの強調を解除する（ポインタが窓外へ出た
/// 高速離脱ゆえ hit は `None`）。併せて当該 scope の**バルーン滞在**（`BalloonHover::clear_balloon_hover`）を
/// 解除する。滞在は選択肢行の追跡とは独立の軸で、解除は `RuntimeWiring` の可否より前・選択肢機構の縮退に
/// 依らず行う（本文のコメント参照）。
///
/// `RuntimeWiring` 不在は正常縮退（`debug!`＋no-op）、窓の席の `BalloonWiring` が引けなければ
/// [`crate::seat_route::seat_wiring`] が記録してその窓を飛ばす。`RefCell` の借用失敗は `error!`＋skip（panic しない）。`PointerLeave` の除去は FrameFinalize の
/// 責務でここでは行わない。対象の無いフレームは完全 no-op。
///
/// 登録は `register_balloon_leave_system`（`areka_session::ghost_session::register_systems` からプロセスに 1 回）が
/// Input スケジュールの `dispatch_pointer_events` の後へ行う。
pub(crate) fn clear_balloon_hover_on_leave(world: &mut World) {
    thread_local! {
        static LEAVING: CachedQuery<Entity, With<PointerLeave>> = const { Cell::new(None) };
    }
    let leaving: Vec<Entity> =
        with_cached_query(&LEAVING, world, |q, world| q.iter(world).collect());

    // 非バルーン窓（marker 不在）・所有窓不在の leave は無視する。
    // 複数 entity が同一バルーン窓へ写る場合は窓で dedup（1 窓につき高々 1 回処理）。
    let mut windows: Vec<Entity> = Vec::new();
    for e in leaving {
        if let Some(win) = find_owner_window(world, e)
            && world.get::<BalloonWindowMarker>(win).is_some()
            && !windows.contains(&win)
        {
            windows.push(win);
        }
    }
    let targets: Vec<(GhostSeatId, usize, Entity)> = windows
        .into_iter()
        .filter_map(|win| {
            crate::seat_route::seat_wiring::<BalloonWiring>(world, win)
                .map(|(seat, scope, _)| (seat, scope, win))
        })
        .collect();
    if targets.is_empty() {
        return;
    }

    // 解除は RuntimeWiring の可否より前に行う（記録は RuntimeWiring が揃うときだけ）。滞在が真のまま
    // 残ると抑止が恒久に固着するため、解く側は縮退に依らない。
    // 滞在の集合は `BalloonWiring` と同じ時に席の表へ置かれる runtime の型（不在は可視性の相が error! を 1 回出す）。
    for &(seat, scope, _) in &targets {
        if let Some(balloon_hover) =
            areka_placement::seat::in_seat_map_mut::<BalloonHover>(world, seat)
        {
            balloon_hover.clear_balloon_hover(scope);
        }
    }

    for (seat, scope, window) in targets {
        // 窓の席の RuntimeWiring 不在（boot 前／失敗）は正常縮退＝debug!＋no-op。
        let Some(runtime) =
            crate::window_runtime_wiring(world, window).map(|w| Rc::clone(w.runtime()))
        else {
            tracing::debug!(
                event = "choice_leave_no_runtime",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                "RuntimeWiring 不在（boot 前／失敗）: バルーン離脱 hover 解除を no-op 縮退"
            );
            continue;
        };
        let actor = ActorKey::from(scope.to_string());

        let last_injected = in_seat_map::<BalloonWiring>(world, seat)
            .expect("BalloonWiring は頭で存在確認済み")
            .hover(scope);

        // 押せる範囲（選択肢かアンカー）があるかを見る——アンカーの強調もここで外す。
        // try_borrow 失敗（理論上不到達の構成異常）は error!＋skip（panic しない）。
        let action = match runtime.try_borrow() {
            Ok(rt) => hover_action(rt.hit_active(&actor), None, last_injected),
            Err(_) => {
                tracing::error!(
                    event = "balloon_runtime_borrow_failed",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    scope,
                    "runtime try_borrow 失敗（離脱・active スナップショット）: no-op 縮退"
                );
                continue;
            }
        };

        if let Some(value) = apply_hover(&runtime, &PlaceKey::balloon(&actor), scope, action) {
            in_seat_map_mut::<BalloonWiring>(world, seat)
                .expect("BalloonWiring は頭で存在確認済み")
                .set_hover(scope, value);
        }
    }
}
