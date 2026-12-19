//! 窓の組の連れ動き。
//!
//! - [`partner_target`] は組の相手の新しい位置（純）
//! - [`wintf_moves_window`]／[`sync_drag_writer`] はドラッグで窓を書くのが wintf か areka かの
//!   決め方と、その付け直し。`DragConfig.move_window` を書くのは
//!   窓を作るとき（`spawn.rs`）を除いて [`sync_drag_writer`] だけ
//! - [`CharDragSession`] はキャラクターの窓のドラッグの控え。始め（[`begin_char_drag`]）に
//!   ドラッグした窓と組の相手の始めの位置・始めの向き・書き手を控え、途中
//!   （[`follow_partners_on_drag`]）と終わり（[`finish_char_drag`]）は「始めからの量」で相手を
//!   動かす。wintf の `DraggingState` は読まない
//! - [`follow_sticky_move`]／[`log_sticky_ignored`] は `\![move]` の連れ動きと、
//!   `ignore-sticky-window` で連れ動かさなかったことの記録

use areka_sylphya::PersistKey;
use bevy_ecs::prelude::*;
use tracing::{debug, info, warn};
use wintf::ecs::drag::DragConfig;
use wintf::ecs::{Point, WindowHandle, WindowPos};

use super::super::chain_finalize::ScriptPlaced;
use super::super::persist::saved_form_anchor;
use super::super::seat::{GhostSeatId, seat_ghost_name};
use super::super::seat_windows::seat_state;
use super::super::spawn::GhostWindowMarker;
use super::super::sticky_group_ledger::StickyGroupLedger;
use super::osuwari_seat::write_unborn_position;
use super::work_area::frame_containing;
use super::{
    Anchor, Anchored, BalloonFollowTrigger, CharWindowMarker, MonitorDpiTable, MonitorSnapshot,
    OsuwariSeat, PlaceCause, PlacementRoute, PointPx, SizePx, char_pos_entries,
    char_pos_to_origin_x, commit_osuwari_move, enqueue_window_set_pos, follow_balloon,
    monitor_frames, move_window_to, origin_position, place_anchored, project_anchor,
    resize_window_to,
};

/// 相手の新しい位置（純）: 始めの位置＋量を、相手の向きで射影する。
///
/// 吸着した軸の量は捨ててから [`project_anchor`] で辺へ付ける。モニタの写しが無く射影が
/// 恒等に縮退しても、吸着した軸は始めの位置のまま動かない。お座りは `osuwari_moves`
/// （`--xmove`・`--ymove`）の向きの量だけを受ける。
pub fn partner_target(
    start: PointPx,
    delta: PointPx,
    anchor: Anchor,
    osuwari_moves: (bool, bool),
    size: SizePx,
    snapshot: Option<&MonitorSnapshot>,
) -> PointPx {
    let (dx, dy) = match anchor {
        Anchor::Top | Anchor::Bottom => (delta.x, 0),
        Anchor::Left | Anchor::Right => (0, delta.y),
        Anchor::Free => (delta.x, delta.y),
        Anchor::Osuwari => (
            if osuwari_moves.0 { delta.x } else { 0 },
            if osuwari_moves.1 { delta.y } else { 0 },
        ),
    };
    let raw = PointPx {
        x: start.x.saturating_add(dx),
        y: start.y.saturating_add(dy),
    };
    project_anchor(anchor, raw, size, snapshot)
}

/// このキャラクターの窓のドラッグで、wintf に窓を動かさせるか（純）。吸着なしで、しかも
/// 組に入っていない窓だけが真。組に入った窓は吸着なしでも areka が書く（相手と同じ回に書いて
/// ずらさないため）。
pub fn wintf_moves_window(anchor: Anchor, grouped: bool) -> bool {
    match anchor {
        Anchor::Free => !grouped,
        Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Osuwari => false,
    }
}

/// すべてのキャラクターの窓の `DragConfig.move_window` を、今の `Anchored` と窓の席の帳簿から付け直す。
///
/// 帳簿が無い（窓を作る閉包がまだ据えていない）ときは、どの窓も組なしとして付ける。
pub fn sync_drag_writer(world: &mut World) {
    let mut query = world.query::<(
        Entity,
        Option<&GhostWindowMarker>,
        &CharWindowMarker,
        &Anchored,
    )>();
    let writes: Vec<(Entity, bool)> = query
        .iter(world)
        .map(|(window, seat, marker, anchored)| {
            let in_group = !ledger_partners(world, seat.map(|m| m.seat), marker.scope).is_empty();
            (window, wintf_moves_window(anchored.0, in_group))
        })
        .collect();
    for (window, moves) in writes {
        if let Some(mut drag) = world.get_mut::<DragConfig>(window) {
            drag.move_window = moves;
        }
    }
}

/// 今のキャラクターの窓のドラッグの控え（1 つだけ・wintf も同時に 1 つしかドラッグしない）。
#[derive(Resource, Debug, Clone)]
pub struct CharDragSession {
    dragged: Entity,
    /// ドラッグした窓の席（席の印の無い窓なら `None`）。
    seat: Option<GhostSeatId>,
    /// ドラッグした窓の始めの位置（`OnDragStart` のときの `WindowPos`・量の起点）。
    dragged_start: PointPx,
    /// このドラッグで wintf が窓を動かすか（wintf が `move_window` を控えたのと同じ回に読む）。
    wintf_moves: bool,
    /// ドラッグを始めたときの向き（wintf が `move_window` を控えたのと同じ回に読む）。
    anchor: Anchor,
    /// 組の相手（窓の無い相手は入れない）とその始めの位置。
    partners: Vec<PartnerStart>,
}

impl CharDragSession {
    /// ドラッグしている窓の席。
    pub fn seat(&self) -> Option<GhostSeatId> {
        self.seat
    }
}

#[derive(Debug, Clone, Copy)]
struct PartnerStart {
    scope: usize,
    window: Entity,
    start: PointPx,
}

fn position_px(world: &World, window: Entity) -> Option<PointPx> {
    world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.position)
        .map(|p| PointPx { x: p.x, y: p.y })
}

/// 窓の大きさ。読めなければ 0（`project_anchor` が恒等へ縮退する）。
fn size_px(world: &World, window: Entity) -> SizePx {
    world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.size)
        .map(|s| SizePx {
            w: s.width,
            h: s.height,
        })
        .unwrap_or(SizePx { w: 0, h: 0 })
}

fn osuwari_moves(world: &World, window: Entity) -> (bool, bool) {
    world
        .get::<OsuwariSeat>(window)
        .map_or((false, false), |s| (s.spec.xmove, s.spec.ymove))
}

fn rect_center(at: PointPx, size: SizePx) -> PointPx {
    PointPx {
        x: at.x.saturating_add(size.w / 2),
        y: at.y.saturating_add(size.h / 2),
    }
}

/// 付いて動くお座りの親の基準のモニタを選ぶ点。動いた先の中心がどのモニタにも無ければ今の位置の中心
/// （主モニタへ落ちて飛ばず、今のモニタの端で止まる）。
fn follow_drag_point(world: &World, window: Entity, target: PointPx, size: SizePx) -> PointPx {
    let moved = rect_center(target, size);
    let frames = match (
        world.get_resource::<MonitorSnapshot>(),
        world.get_resource::<MonitorDpiTable>(),
    ) {
        (Some(snapshot), Some(table)) => monitor_frames(snapshot, table),
        _ => Vec::new(),
    };
    match frame_containing(&frames, moved) {
        Some(_) => moved,
        None => position_px(world, window).map_or(moved, |now| rect_center(now, size)),
    }
}

fn seat_of(world: &World, window: Entity) -> Option<GhostSeatId> {
    world.get::<GhostWindowMarker>(window).map(|m| m.seat)
}

fn scope_of(world: &World, window: Entity) -> Option<usize> {
    world.get::<CharWindowMarker>(window).map(|m| m.scope)
}

/// 席のキャラクターの窓のうちスコープ `scope` の窓（ほかの席の同じ番号の窓は見ない）。
fn seat_char_window(world: &mut World, seat: Option<GhostSeatId>, scope: u32) -> Option<Entity> {
    world
        .query::<(Entity, &CharWindowMarker, Option<&GhostWindowMarker>)>()
        .iter(world)
        .find(|(_, m, owner)| u32::try_from(m.scope) == Ok(scope) && owner.map(|o| o.seat) == seat)
        .map(|(e, _, _)| e)
}

/// 席の帳簿での組の相手のスコープ（帳簿が無い・組に無ければ空）。
fn ledger_partners(world: &World, seat: Option<GhostSeatId>, scope: usize) -> Vec<u32> {
    match (
        seat.and_then(|seat| seat_state::<StickyGroupLedger>(world, seat)),
        u32::try_from(scope),
    ) {
        (Some(ledger), Ok(scope)) => ledger.partners_of(scope),
        _ => Vec::new(),
    }
}

/// ドラッグの始めを控える。組に無い窓でも向きと書き手は控える。
pub fn begin_char_drag(world: &mut World, dragged: Entity) {
    let (Some(anchor), Some(dragged_start)) = (
        world.get::<Anchored>(dragged).map(|a| a.0),
        position_px(world, dragged),
    ) else {
        warn!(
            entity = ?dragged,
            "sticky: ドラッグした窓の向きか位置が読めないので控えを作らない"
        );
        // 前のドラッグの控えを使い回さない。
        world.remove_resource::<CharDragSession>();
        return;
    };
    let wintf_moves = world
        .get::<DragConfig>(dragged)
        .is_some_and(|d| d.move_window);
    let seat = seat_of(world, dragged);
    let wanted = scope_of(world, dragged)
        .map(|scope| ledger_partners(world, seat, scope))
        .unwrap_or_default();
    let mut partners = Vec::new();
    for want in wanted {
        let found = seat_char_window(world, seat, want);
        match found.and_then(|window| {
            position_px(world, window).map(|start| PartnerStart {
                scope: want as usize,
                window,
                start,
            })
        }) {
            Some(partner) => partners.push(partner),
            None => warn!(
                event = "sticky_member_absent",
                seat = seat.map(GhostSeatId::get),
                ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
                scope = want,
                when = "drag",
                "sticky: 組に窓の無いスコープがある（連れ動きから外す）"
            ),
        }
    }
    world.insert_resource(CharDragSession {
        dragged,
        seat,
        dragged_start,
        wintf_moves,
        anchor,
        partners,
    });
}

/// `window` が今ドラッグされている窓か（控えがその窓のものか）。
pub(crate) fn is_char_dragging(world: &World, window: Entity) -> bool {
    world
        .get_resource::<CharDragSession>()
        .is_some_and(|session| session.dragged == window)
}

/// `window` が今のドラッグの組の相手か（控えの相手に入っている・相手は `DraggingState` を持たない）。
pub(crate) fn is_char_drag_partner(world: &World, window: Entity) -> bool {
    world
        .get_resource::<CharDragSession>()
        .is_some_and(|session| session.partners.iter().any(|p| p.window == window))
}

/// ドラッグ中の窓の縛りの向き（控えがあれば始めの向き・無ければ `Anchored`）。
pub(crate) fn drag_anchor(world: &World, window: Entity) -> Option<Anchor> {
    match world.get_resource::<CharDragSession>() {
        Some(session) if session.dragged == window => Some(session.anchor),
        _ => world.get::<Anchored>(window).map(|a| a.0),
    }
}

/// 今のドラッグで wintf が窓を動かすか（`begin_char_drag` で控えた値。控えが無ければ今の
/// `DragConfig.move_window`）。
pub(crate) fn drag_wintf_moves(world: &World, window: Entity) -> bool {
    match world.get_resource::<CharDragSession>() {
        Some(session) if session.dragged == window => session.wintf_moves,
        _ => world
            .get::<DragConfig>(window)
            .is_some_and(|d| d.move_window),
    }
}

/// `dragged` の控えを返す。無い・別の窓のものなら、組の相手がいるときだけ記録する。
fn session_for(world: &World, dragged: Entity) -> Option<CharDragSession> {
    let reason = match world.get_resource::<CharDragSession>() {
        Some(session) if session.dragged == dragged => return Some(session.clone()),
        Some(_) => "other_window",
        None => "no_session",
    };
    if let Some(scope) = scope_of(world, dragged)
        && !ledger_partners(world, seat_of(world, dragged), scope).is_empty()
    {
        warn!(
            event = "sticky_follow_skipped",
            scope, reason, "sticky: ドラッグの控えが無いので組の相手を動かさない"
        );
    }
    None
}

/// 相手を始めの位置＋量へ書き、バルーンを付いて動かす（経路なし＝ドラッグと同じ）。
/// 書けた相手とその位置を返す。
fn move_partners(
    world: &mut World,
    session: &CharDragSession,
    delta: PointPx,
) -> Vec<(PartnerStart, PointPx)> {
    let mut moved = Vec::new();
    for partner in &session.partners {
        let Some(anchor) = world.get::<Anchored>(partner.window).map(|a| a.0) else {
            warn!(
                scope = partner.scope,
                entity = ?partner.window,
                "sticky: 組の相手の向きが読めないので動かさない"
            );
            continue;
        };
        let size = size_px(world, partner.window);
        let target = partner_target(
            partner.start,
            delta,
            anchor,
            osuwari_moves(world, partner.window),
            size,
            world.get_resource::<MonitorSnapshot>(),
        );
        let target = match anchor {
            Anchor::Osuwari => {
                let cursor = follow_drag_point(world, partner.window, target, size);
                let cause = PlaceCause::Drag { cursor };
                place_anchored(world, partner.window, anchor, target, size, cause).position
            }
            Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free => target,
        };
        if enqueue_window_set_pos(world, partner.window, target.x, target.y, None, None) {
            let pos = Point {
                x: target.x,
                y: target.y,
            };
            follow_balloon(world, partner.window, pos, BalloonFollowTrigger::Drag);
            moved.push((*partner, target));
        }
    }
    moved
}

fn delta_from(start: PointPx, pos: PointPx) -> PointPx {
    PointPx {
        x: pos.x.saturating_sub(start.x),
        y: pos.y.saturating_sub(start.y),
    }
}

/// ドラッグの途中: 始めからの量で組の相手を動かす。1 回ごとは記録しない。
pub(crate) fn follow_partners_on_drag(world: &mut World, dragged: Entity, pos: PointPx) {
    let Some(session) = session_for(world, dragged) else {
        return;
    };
    move_partners(world, &session, delta_from(session.dragged_start, pos));
}

/// ドラッグの終わり: 最終の量で相手を書き、相手の記憶の束を返し、控えを外す。
/// ドラッグ中に台本が向きを変えていれば、今の向きで当て直す。
/// 書くのは呼び手（`on_char_drag_end`）で、動かした窓の束と合わせて 1 回にする。
/// 控えが無い（組でない）ときは空。
pub(crate) fn finish_char_drag(
    world: &mut World,
    dragged: Entity,
    final_pos: PointPx,
) -> Vec<(PersistKey, String)> {
    let Some(session) = session_for(world, dragged) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    let delta = delta_from(session.dragged_start, final_pos);
    for (partner, pos) in move_partners(world, &session, delta) {
        // 次の起動は descript の向きで読み戻すので、記憶の形もそれにそろえる。
        // `Anchored` の無い相手は move_partners が先に外すので None は来ない（到達不能でも黙らない）。
        let Some(form) = saved_form_anchor(world, partner.window) else {
            warn!(
                scope = partner.scope,
                "sticky: 組の相手の記憶の形が決まらないので位置を記憶に書かない"
            );
            continue;
        };
        // 面の move のずれを引いた元の位置を書く。
        // 利用者が手で置いたのは動かした窓だけ・相手のずれはまだ相手の面のアニメーションのもの。
        let pos = origin_position(world, partner.window, pos);
        let saved = char_pos_to_origin_x(form, pos, size_px(world, partner.window));
        entries.extend(char_pos_entries(partner.scope as u32, saved));
    }
    if !session.partners.is_empty()
        && let Some(scope) = scope_of(world, dragged)
    {
        let partners: Vec<usize> = session.partners.iter().map(|p| p.scope).collect();
        info!(
            event = "sticky_follow",
            trigger = "drag",
            scope,
            partners = ?partners,
            dx = delta.x,
            dy = delta.y,
            "sticky: 組の相手をドラッグに連れ動かした"
        );
    }
    world.remove_resource::<CharDragSession>();
    if world
        .get::<Anchored>(dragged)
        .is_some_and(|now| now.0 != session.anchor)
    {
        let size = size_px(world, dragged);
        resize_window_to(world, dragged, size, PlacementRoute::MoveCue);
    }
    entries
}

/// 組の相手の連れ動きの記録の段。途中は `debug!`、最後は今までどおり `info!`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickyStep {
    Intermediate,
    Final,
}

/// `\![move]` の連れ動き: 動かした窓が実際に動いた量 `delta` で、組の相手を今の位置から
/// 動かす。経路は `MoveCue`（バルーンは付いて動き、記憶に書かない）。
/// 時間つきでも即時。量が 0・相手なしなら何もしない。
pub fn follow_sticky_move(
    world: &mut World,
    seat: GhostSeatId,
    target_scope: u32,
    delta: PointPx,
    step: StickyStep,
) {
    follow_sticky(world, seat, target_scope, delta, false, step);
}

/// まだ作られていないお座りの親を座らせたときの連れ動き。決まりは [`follow_sticky_move`] と同じで、
/// まだ作られていない相手は位置を作る前の初期値として直に書く（台本の印は付けない）。
pub(super) fn follow_sticky_seat_unborn(
    world: &mut World,
    seat: GhostSeatId,
    target_scope: u32,
    delta: PointPx,
) {
    follow_sticky(world, seat, target_scope, delta, true, StickyStep::Final);
}

fn follow_sticky(
    world: &mut World,
    seat: GhostSeatId,
    target_scope: u32,
    delta: PointPx,
    parent_unborn: bool,
    step: StickyStep,
) {
    if delta == (PointPx { x: 0, y: 0 }) {
        return;
    }
    let mut moved = Vec::new();
    for want in ledger_partners(world, Some(seat), target_scope as usize) {
        let Some(window) = seat_char_window(world, Some(seat), want) else {
            warn!(
                event = "sticky_member_absent",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope = want,
                when = "move",
                "sticky: 組に窓の無いスコープがある（連れ動きから外す）"
            );
            continue;
        };
        let (Some(anchor), Some(start)) = (
            world.get::<Anchored>(window).map(|a| a.0),
            position_px(world, window),
        ) else {
            warn!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope = want,
                entity = ?window,
                "sticky: 組の相手の向きか位置が読めないので動かさない"
            );
            continue;
        };
        let size = size_px(world, window);
        let target = partner_target(
            start,
            delta,
            anchor,
            osuwari_moves(world, window),
            size,
            world.get_resource::<MonitorSnapshot>(),
        );
        let (target, commit) = match anchor {
            Anchor::Osuwari => {
                let placed =
                    place_anchored(world, window, anchor, target, size, PlaceCause::Script);
                (placed.position, placed.commit)
            }
            Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free => {
                (target, None)
            }
        };
        let unborn = parent_unborn && world.get::<WindowHandle>(window).is_none();
        let wrote = match unborn {
            true => {
                write_unborn_position(world, window, target);
                true
            }
            false => move_window_to(world, window, target.x, target.y),
        };
        if wrote {
            if let Some(commit) = commit {
                commit_osuwari_move(world, window, commit);
            }
            if !unborn {
                // 連れ動いた相手も台本が置いた窓（起動時の確定が引き戻さない）。
                world.entity_mut(window).insert(ScriptPlaced);
            }
            moved.push(want);
        }
    }
    if !moved.is_empty() {
        let trigger = if parent_unborn { "seat" } else { "move" };
        let ghost = seat_ghost_name(world, seat);
        match step {
            StickyStep::Intermediate => debug!(
                event = "sticky_follow",
                seat = %seat,
                ghost,
                trigger,
                scope = target_scope,
                partners = ?moved,
                dx = delta.x,
                dy = delta.y,
                "sticky: 組の相手を連れ動かした"
            ),
            StickyStep::Final => info!(
                event = "sticky_follow",
                seat = %seat,
                ghost,
                trigger,
                scope = target_scope,
                partners = ?moved,
                dx = delta.x,
                dy = delta.y,
                "sticky: 組の相手を連れ動かした"
            ),
        }
    }
}

/// `ignore-sticky-window` で組の相手を動かさなかったことを、相手がいるときだけ記録する。
/// 組は解かない。
pub fn log_sticky_ignored(world: &World, seat: GhostSeatId, target_scope: u32) {
    let partners = ledger_partners(world, Some(seat), target_scope as usize);
    if !partners.is_empty() {
        info!(
            event = "sticky_follow_ignored",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope = target_scope,
            partners = ?partners,
            "sticky: ignore-sticky-window なので組の相手を動かさない（組は残す）"
        );
    }
}
