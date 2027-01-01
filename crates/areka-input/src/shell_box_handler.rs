//! シェルの窓のハンドラの箱の前段。
//!
//! crate の根の `on_char_pointer_moved` の先頭と `on_char_pointer_pressed` の強制退避の判定の後から
//! 呼ばれ、「処理した」（`true`）なら呼び手は既存の道へ落とさない。判断は `shell_box.rs` の純関数に
//! あり、ここは借用と送り出しだけを行う（借用の順は `balloon_pressed.rs` と同じ: `RuntimeWiring` から
//! 文字の層の `Rc` を複製して world の借用を解く → 文字の層の不変借用で写しを取って解く →
//! 持ち物へ書く・送る）。
//!
//! - 移動: 選択肢の行の上は強調だけでシェルへ送らない。箱の中で行の上でない移動は滞在を記録して
//!   から既存の道へ落とす。
//! - 押下: 箱の中の押下はすべて中断の入口（`user_break.rs` の `on_box_press`）を通す。左押下が
//!   選択の確定なら既存の選択の送り口で送り、結論がシェルへの操作なら既存の道へ。右押下がリンクの
//!   上なら `PressedLink` に控え、シェルへは送らない。
//! - シェルの窓から出たら滞在を無しにし、強調も外す（`balloon_exit.rs` と同じ後始末）。
//!
//! 箱の外（`shown_boxes` の四角の外）は何もしない＝箱が無いときと同じ通知。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use areka_emo_compose::BoxName;
use areka_emo_text::actor::{ChoiceHitRow, ShownBox, TextLayerRuntime};
use areka_emo_text::place::{PlaceKey, TextPlace};
use areka_emo_text::scroll_marker::ARROW_STEP_LINES;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use wintf::ecs::common::{CachedQuery, with_cached_query};
use wintf::ecs::pointer::{PointerLeave, PointerState, dispatch_pointer_events};
use wintf::ecs::{Input, find_owner_window};

use super::balloon::{
    BalloonWiring, ChoiceSelection, HoverAction, apply_hover, dispatch_selection, finished_talking,
    hover_action,
};
use super::shell_box::{
    BoxMove, BoxPressVerdict, ShellBoxHover, box_under_point, judge_box_click, judge_box_move,
    next_box_hover,
};
use super::user_break::on_box_press;
use crate::link_press::{LinkAt, copy_key, link_at};
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut, seat_ghost_name};
use areka_placement::spawn::CharWindowMarker;
use areka_runtime::frame::RuntimeWiring;

/// 届いた座標の写し（文字の層の借用を解いた後に判断と送り出しへ渡す）。
#[derive(Debug, Clone, Default)]
pub(super) struct BoxPoint {
    /// 座標の下の、文字の出ている箱（手前の 1 つ・無ければ箱の外）。
    pub(super) hit: Option<ShownBox>,
    /// 当たった箱の当たり行（選択肢とアンカー・シェルの窓の物理 px）。
    pub(super) rows: Vec<ChoiceHitRow>,
    /// スコープに押せる範囲（選択肢かアンカー）が出ているか（`hit_active`）。
    pub(super) active: bool,
    /// 座標が、話し終えた後の箱の矢印の画素か（左クリックが矢印になり、リンクに当たらない所）。
    pub(super) on_marker: bool,
}

/// 箱の場所の鍵。
pub(super) fn box_place(scope: usize, name: &BoxName) -> PlaceKey {
    PlaceKey {
        actor: ActorKey::from(scope.to_string()),
        place: TextPlace::Box(name.clone()),
    }
}

/// 席の文字の層の `Rc` を複製する（席の `RuntimeWiring` 不在＝結線前は `None`・箱は無い）。
fn runtime_of(world: &World, seat: GhostSeatId) -> Option<Rc<RefCell<TextLayerRuntime>>> {
    in_seat_map::<RuntimeWiring>(world, seat).map(|w| Rc::clone(w.runtime()))
}

/// 文字の層の不変借用で写しを取る。借りられなければ記録して `None`（呼び手は既存の道へ）。
fn read_point(
    runtime: &Rc<RefCell<TextLayerRuntime>>,
    scope: usize,
    x: f32,
    y: f32,
) -> Option<BoxPoint> {
    let Ok(rt) = runtime.try_borrow() else {
        tracing::error!(
            event = "balloon_runtime_borrow_failed",
            scope,
            "runtime try_borrow 失敗（箱の写し）: 箱が無いものとして扱う"
        );
        return None;
    };
    let actor = ActorKey::from(scope.to_string());
    let hit = box_under_point(rt.shown_boxes(&actor), x, y).cloned();
    let rows = hit.as_ref().map_or_else(Vec::new, |b| {
        rt.choice_hit_rows_at(&box_place(scope, &b.name)).to_vec()
    });
    Some(BoxPoint {
        hit,
        rows,
        active: rt.hit_active(&actor),
        on_marker: false,
    })
}

/// 窓の席とスコープと、座標の写しを取る（シェルの窓・席の RuntimeWiring・文字の層が揃うときだけ）。
fn locate(
    world: &World,
    entity: Entity,
    state: &PointerState,
) -> Option<(GhostSeatId, usize, Rc<RefCell<TextLayerRuntime>>, BoxPoint)> {
    let scope = super::char_scope(world, entity)? as usize;
    let seat = super::window_seat(world, entity)?;
    let runtime = runtime_of(world, seat)?;
    let x = state.client_point.x as f32;
    let y = state.client_point.y as f32;
    let point = read_point(&runtime, scope, x, y)?;
    Some((seat, scope, runtime, point))
}

/// 移動の前段。`true` なら選択肢の行の上で、シェルへは送らない。
pub(super) fn on_box_pointer_moved(
    world: &mut World,
    entity: Entity,
    state: &PointerState,
) -> bool {
    let Some((seat, scope, runtime, point)) = locate(world, entity, state) else {
        return false;
    };
    let x = state.client_point.x as f32;
    let y = state.client_point.y as f32;
    move_with_point(world, &runtime, seat, scope, point, x, y)
}

/// 移動 1 回の本体（写しを引数に取るのは、箱の四角と当たり行が提示（GPU）でしか埋まらないため）。
pub(super) fn move_with_point(
    world: &mut World,
    runtime: &Rc<RefCell<TextLayerRuntime>>,
    seat: GhostSeatId,
    scope: usize,
    point: BoxPoint,
    x: f32,
    y: f32,
) -> bool {
    let mv = judge_box_move(point.hit.as_ref(), &point.rows, x, y);
    let Some(hover) = in_seat_map::<ShellBoxHover>(world, seat) else {
        if mv != BoxMove::Outside {
            tracing::error!(
                event = "shell_box_hover_missing",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                "箱の上の滞在の記録が無い（結線漏れ）: 箱の前段を素通り"
            );
        }
        return false;
    };
    let prev = hover.get(scope).cloned();
    let last = hover.injected(scope);
    let (next, clear) = next_box_hover(prev.as_ref(), &mv);
    if next != prev {
        tracing::debug!(
            event = "box_hover_changed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            from = prev.as_ref().map(BoxName::as_str),
            to = next.as_ref().map(BoxName::as_str),
            x,
            y,
            "ポインタの居る箱が替わった"
        );
    }
    // 前の箱から出た・行から外れた: 強調していれば外す（していなければ Keep で何もしない）。
    if let Some(old) = clear {
        apply_highlight(
            world,
            runtime,
            seat,
            scope,
            &old,
            hover_action(point.active, None, last),
        );
    }
    let hover =
        in_seat_map_mut::<ShellBoxHover>(world, seat).expect("ShellBoxHover は直上で存在確認済み");
    hover.set(scope, next);
    let last = hover.injected(scope);
    match mv {
        BoxMove::OverChoice { name, ordinal } => {
            apply_highlight(
                world,
                runtime,
                seat,
                scope,
                &name,
                hover_action(point.active, Some(ordinal), last),
            );
            true
        }
        BoxMove::OverBody { .. } | BoxMove::Outside => false,
    }
}

fn apply_highlight(
    world: &mut World,
    runtime: &Rc<RefCell<TextLayerRuntime>>,
    seat: GhostSeatId,
    scope: usize,
    name: &BoxName,
    action: HoverAction,
) {
    let Some(value) = apply_hover(runtime, &box_place(scope, name), scope, action) else {
        return;
    };
    if let Some(hover) = in_seat_map_mut::<ShellBoxHover>(world, seat) {
        hover.set_injected(scope, value);
    }
}

/// 押下の前段。`true` なら箱の選択肢の確定か箱での中断（またはその抑止）かリンクの右の押下で、
/// シェルへは送らない。
pub(super) fn on_box_pointer_pressed(
    world: &mut World,
    entity: Entity,
    state: &PointerState,
) -> bool {
    let Some((seat, scope, runtime, mut point)) = locate(world, entity, state) else {
        return false;
    };
    // 矢印: 話し終えた後の左押下が押された箱の矢印に当たれば、
    // 送りだけをして消費する（中断・選択・`OnMouseClick` へ流さない）。矢印かどうかは送り手でなく点で決める。
    let at = (state.client_point.x as f32, state.client_point.y as f32);
    let finished = finished_talking(world, seat);
    if state.left_down
        && finished
        && press_box_arrow(world, &runtime, scope, point.hit.as_ref(), at)
    {
        return true;
    }
    point.on_marker = state.right_down
        && finished
        && on_box_arrow(world, &runtime, scope, point.hit.as_ref(), at);
    press_with_point(world, seat, scope, state, point)
}

/// シェルの窓の、ポインタの点の下の箱のリンク。
pub(crate) fn box_link_under(
    world: &World,
    window: Entity,
    state: &PointerState,
) -> Option<LinkAt> {
    let (seat, scope, runtime, mut point) = locate(world, window, state)?;
    let at = (state.client_point.x as f32, state.client_point.y as f32);
    point.on_marker = finished_talking(world, seat)
        && on_box_arrow(world, &runtime, scope, point.hit.as_ref(), at);
    link_in_point(seat, scope, &point, at)
}

/// 写しの点の下のリンク。
fn link_in_point(
    seat: GhostSeatId,
    scope: usize,
    point: &BoxPoint,
    (x, y): (f32, f32),
) -> Option<LinkAt> {
    let hit = point.hit.as_ref().filter(|_| !point.on_marker)?;
    let place = box_place(scope, &hit.name);
    link_at(seat, place, point.active, &point.rows, x, y)
}

/// 点（シェルの窓のクライアント物理 px）が箱の矢印の画素か。文字の層を借りられなければ `true`
/// （リンクとして扱わない）。
fn on_box_arrow(
    world: &World,
    runtime: &RefCell<TextLayerRuntime>,
    scope: usize,
    hit: Option<&ShownBox>,
    at: (f32, f32),
) -> bool {
    let Some(hit) = hit else {
        return false;
    };
    let Ok(rt) = runtime.try_borrow() else {
        tracing::error!(
            event = "balloon_runtime_borrow_failed",
            scope,
            "runtime try_borrow 失敗（箱の矢印の下のリンク）: リンクとして扱わない"
        );
        return true;
    };
    rt.marker_at_point(world, &box_place(scope, &hit.name), at)
        .is_some()
}

/// 点（シェルの窓のクライアント物理 px）が押された箱の矢印に当たれば、その向きへ
/// [`ARROW_STEP_LINES`] 行送って `true`。箱の外・矢印が無い・透けた画素なら `false`。
fn press_box_arrow(
    world: &World,
    runtime: &RefCell<TextLayerRuntime>,
    scope: usize,
    hit: Option<&ShownBox>,
    at: (f32, f32),
) -> bool {
    let Some(hit) = hit else {
        return false;
    };
    let Ok(mut rt) = runtime.try_borrow_mut() else {
        tracing::error!(
            event = "balloon_runtime_borrow_failed",
            scope,
            "runtime try_borrow_mut 失敗（箱の矢印の押下）: 矢印として扱わない"
        );
        return false;
    };
    let place = box_place(scope, &hit.name);
    let Some(kind) = rt.marker_at_point(world, &place, at) else {
        return false;
    };
    let change = rt.scroll_manual_at(&place, kind.dir(), ARROW_STEP_LINES);
    tracing::trace!(
        event = "box_arrow_pressed",
        scope,
        r#box = hit.name.as_str(),
        ?kind,
        ?change,
        "箱の矢印の押下: 送りだけをしてクリックにしない"
    );
    true
}

/// 押下 1 回の本体。箱の中の押下はすべて中断の入口を通す（直前の押下の記憶を普通のバルーンの
/// 窓と共有しているため・左ダブルクリックに限らない）。右の押下は、その後で下のリンクを控える。
pub(super) fn press_with_point(
    world: &mut World,
    seat: GhostSeatId,
    scope: usize,
    state: &PointerState,
    point: BoxPoint,
) -> bool {
    let Some(hit) = point.hit.as_ref() else {
        return false;
    };
    let x = state.client_point.x as f32;
    let y = state.client_point.y as f32;
    let selection = if state.left_down {
        judge_box_click(Some(hit), point.active, &point.rows, x, y, scope)
    } else {
        None
    };
    let selected_now = selection.is_some_and(|sel| send_selection(world, seat, hit, sel));
    let verdict = on_box_press(world, seat, scope, state.double_click, selected_now);
    tracing::debug!(
        event = "box_press",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        r#box = hit.name.as_str(),
        x,
        y,
        double_click = ?state.double_click,
        selected_now,
        verdict = ?verdict,
        "箱の中の押下の結論"
    );
    let key = state
        .right_down
        .then(|| link_in_point(seat, scope, &point, (x, y)))
        .flatten()
        .and_then(copy_key);
    let recorded = key.is_some();
    if let Some(key) = key {
        world.insert_resource(key);
    }
    recorded || verdict != BoxPressVerdict::ShellOp
}

/// 選択の確定を送る。`BalloonWiring` が無ければ記録して `false`。
fn send_selection(world: &World, seat: GhostSeatId, hit: &ShownBox, sel: ChoiceSelection) -> bool {
    let scope = sel.scope;
    let Some(wiring) = in_seat_map::<BalloonWiring>(world, seat) else {
        tracing::error!(
            event = "balloon_wiring_missing",
            scope,
            seat = %seat,
            "BalloonWiring 不在（結線漏れ）: 箱の選択の確定を no-op 縮退"
        );
        return false;
    };
    dispatch_selection(
        wiring,
        runtime_of(world, seat).as_ref(),
        &box_place(scope, &hit.name),
        sel,
    )
}

/// シェルの窓から出たときの後始末（排他システム・`clear_balloon_hover_on_leave` の鏡写し）。
///
/// `PointerLeave` を持つ entity のうち、所有窓がシェルの窓（`CharWindowMarker`）のスコープの
/// 滞在を無しにし、強調していれば外す。滞在の記録が無い（結線前・LogSink の起動）は何もしない。
pub(crate) fn clear_box_hover_on_leave(world: &mut World) {
    thread_local! {
        static LEAVING: CachedQuery<Entity, With<PointerLeave>> = const { Cell::new(None) };
    }
    let leaving: Vec<Entity> =
        with_cached_query(&LEAVING, world, |q, world| q.iter(world).collect());
    let mut targets: Vec<(GhostSeatId, usize)> = Vec::new();
    for e in leaving {
        let Some(window) = find_owner_window(world, e) else {
            continue;
        };
        let scope = world.get::<CharWindowMarker>(window).map(|m| m.scope);
        let seat = super::window_seat(world, window);
        if let Some(target) = seat.zip(scope).filter(|t| !targets.contains(t)) {
            targets.push(target);
        }
    }
    let entries: Vec<(GhostSeatId, usize, BoxName, Option<usize>)> = targets
        .into_iter()
        .filter_map(|(seat, s)| {
            let Some(hover) = in_seat_map::<ShellBoxHover>(world, seat) else {
                tracing::trace!(
                    event = "shell_box_leave_no_wiring",
                    ?seat,
                    "箱の上の滞在の記録が無い（結線前）: 何もしない"
                );
                return None;
            };
            hover
                .get(s)
                .map(|n| (seat, s, n.clone(), hover.injected(s)))
        })
        .collect();
    for (seat, scope, name, last) in entries {
        if let Some(runtime) = &runtime_of(world, seat) {
            let actor = ActorKey::from(scope.to_string());
            // 押せる範囲（選択肢かアンカー）があるか——箱のアンカーの強調もここで外す。
            match runtime.try_borrow().map(|rt| rt.hit_active(&actor)) {
                Ok(active) => apply_highlight(
                    world,
                    runtime,
                    seat,
                    scope,
                    &name,
                    hover_action(active, None, last),
                ),
                Err(_) => tracing::error!(
                    event = "balloon_runtime_borrow_failed",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    scope,
                    "runtime try_borrow 失敗（シェルの窓の離脱）: 強調は外さず滞在だけ消す"
                ),
            }
        }
        in_seat_map_mut::<ShellBoxHover>(world, seat)
            .expect("ShellBoxHover は直上で存在確認済み")
            .set(scope, None);
    }
}

/// `clear_box_hover_on_leave` を入力の段（`dispatch_pointer_events` の後）へ登録する。
/// 呼び手は `areka_session::ghost_session::register_systems`（プロセスに 1 回）。
pub fn register_box_leave_system(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        clear_box_hover_on_leave.after(dispatch_pointer_events),
    );
}

#[cfg(test)]
#[path = "shell_box_handler_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
#[path = "shell_box_margin_tests.rs"]
pub(super) mod margin_tests;
