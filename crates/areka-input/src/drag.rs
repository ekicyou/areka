//! キャラクター窓のドラッグの開始・終了を kanade へ知らせる配線。
//!
//! 3 つの部品を置く:
//!
//! - [`on_char_drag_start`]: `OnDragStart` の受け手。Bubble の相でだけ開始を 1 回知らせる。
//! - [`on_char_drag_end_and_notify`]: `OnDragEnd` の包み。`areka_placement::spawn` が付けた位置の保存
//!   （[`on_char_drag_end`]）を**先に**同じ引数で呼び、その後 Bubble の相でだけ終了を 1 回知らせる。
//! - [`notify_drag`]: 画面の物理 px から、スコープ・SHIORI へ渡す座標・当たり判定を引いて
//!   `KanadeMsg::Mouse` を送る。送らないと決めたときは理由を 1 件記録する。
//!
//! 受け手の付け方は親モジュールの [`super::attach_char_pointer_handlers`]（キャラクター窓だけ）。
//! 「開始を送った」印は持たない。2 相の呼び出しは Bubble だけを扱えば 1 回になる。

use areka_kanade::{MouseEventKind, MouseInput};
use bevy_ecs::prelude::*;
use wintf::ecs::WindowPos;
use wintf::ecs::drag::{DragEndEvent, DragStartEvent};
use wintf::ecs::pointer::{Phase, PhysicalPoint};

use super::{MouseWiring, char_scope, mouse_wiring_mut, resolve_hit_owned, seat_route};
use areka_placement::follow::{begin_char_drag, on_char_drag_end};
use areka_placement::seat::seat_ghost_name;

/// キャラクター窓のドラッグの開始を kanade へ 1 回知らせる。
///
/// Tunnel の相は何もしない（同じ知らせの前半であり、後半の Bubble で 1 回だけ送る）。
/// wintf が開始を配る時点で窓はまだ動いていないので、`ev.position − WindowPos.position` が
/// 押した位置の窓の中の物理 px になる。伝播は止めない（常に false）。
pub(super) fn on_char_drag_start(
    world: &mut World,
    _sender: Entity,
    entity: Entity,
    ev: &Phase<DragStartEvent>,
) -> bool {
    if let Phase::Bubble(ev) = ev {
        // 組の連れ動きの控え（wintf が `move_window` を控えたのと同じ回）。
        if ev.target == entity {
            begin_char_drag(world, entity);
        }
        notify_drag(
            world,
            entity,
            ev.target,
            ev.position,
            MouseEventKind::DragStart,
            "drag_start",
        );
    }
    false
}

/// 位置の保存を行い、その後でドラッグの終了を kanade へ 1 回知らせる。
///
/// どの相でも先に [`on_char_drag_end`] を受けた引数のまま呼び、戻り値を控えて返す。保存は
/// 知らせの結果に左右されない（送り先が無い・送出に失敗した・送らないと決めた、のどれでも
/// 保存は済んでいる）。
///
/// `ev.cancelled` は見ない（取り消しでも同じに送る）。座標は保存を呼んだ**後**の
/// `WindowPos.position` から引く: 取り消しでは保存が窓を開始の位置へ戻すので、
/// 押した位置（開始と同じ値）になる。
pub(super) fn on_char_drag_end_and_notify(
    world: &mut World,
    sender: Entity,
    entity: Entity,
    ev: &Phase<DragEndEvent>,
) -> bool {
    let handled = on_char_drag_end(world, sender, entity, ev);
    if let Phase::Bubble(ev) = ev {
        notify_drag(
            world,
            entity,
            ev.target,
            ev.position,
            MouseEventKind::DragEnd,
            "drag_end",
        );
    }
    handled
}

/// 画面の物理 px から、スコープ・SHIORI へ渡す座標・当たり判定を引いて `KanadeMsg::Mouse` を送る。
///
/// 判断の順（上から。送らないときは 1 件記録して戻る）:
///
/// 1. `target != entity` → warn `mouse_drag_dropped`（`reason = "target_mismatch"`）。
/// 2. 窓の席の [`MouseWiring`] が引けない（起動に失敗したゴースト・結線の前）→
///    [`seat_route::seat_wiring`] が warn を記録する。
/// 3. [`char_scope`] が `None` → warn（`reason = "no_scope"`）。
/// 4. `WindowPos.position` 不在 → warn（`reason = "no_window_pos"`）。
/// 5. 窓の中の物理 px ＝ `screen − WindowPos.position` を [`resolve_hit_owned`] へ渡し、返った
///    `surface_point` と当たり判定で送る。送出失敗は warn `mouse_send_failed`。
///
/// 当たり判定の有無では分けない。移動の間引き（`plan_and_send_move`）は通らず、
/// その状態にも触れない。
fn notify_drag(
    world: &mut World,
    entity: Entity,
    target: Entity,
    screen: PhysicalPoint,
    kind: MouseEventKind,
    kind_name: &'static str,
) {
    if target != entity {
        tracing::warn!(
            event = "mouse_drag_dropped",
            reason = "target_mismatch",
            kind = kind_name,
            ?entity,
            ?target,
            "ドラッグの対象が受け手の窓と違う: 送らない"
        );
        return;
    }
    let Some((seat, _, _)) = seat_route::seat_wiring::<MouseWiring>(world, entity) else {
        return;
    };
    let Some(scope) = char_scope(world, entity) else {
        tracing::warn!(
            event = "mouse_drag_dropped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "no_scope",
            kind = kind_name,
            ?entity,
            "CharWindowMarker 不在: 送らない"
        );
        return;
    };
    let Some(origin) = world.get::<WindowPos>(entity).and_then(|wp| wp.position) else {
        tracing::warn!(
            event = "mouse_drag_dropped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "no_window_pos",
            kind = kind_name,
            scope,
            "WindowPos.position 不在: 送らない"
        );
        return;
    };
    let x = i64::from(screen.x) - i64::from(origin.x);
    let y = i64::from(screen.y) - i64::from(origin.y);

    // presenter 借用を解いて解決結果を owned で取り出してから MouseWiring を取る。
    let hit = resolve_hit_owned(world, entity, scope, x, y);
    let wiring = mouse_wiring_mut(world, seat);
    let (x, y) = hit.surface_point;
    wiring.send_mouse(
        MouseInput {
            scope,
            x,
            y,
            region: hit.region,
            kind,
        },
        kind_name,
    );
}

#[cfg(test)]
#[path = "drag_sticky_tests.rs"]
mod sticky_tests;
#[cfg(test)]
#[path = "drag_test_support.rs"]
mod test_support;
#[cfg(test)]
#[path = "drag_tests.rs"]
mod tests;
