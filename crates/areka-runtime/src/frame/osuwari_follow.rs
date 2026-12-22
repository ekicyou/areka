//! お座りの窓が、相手の窓と表示中の面のお座り位置の変化に付いて行く相と、席の望む前後の順を出す相。

use areka_emo_present::TagScale;
use areka_emo_present::presenter::ShownOsuwariPoint;
use areka_placement::diag::PlacementRoute;
use areka_placement::dpi_sync::{self, HoldSite};
use areka_placement::follow::{Anchored, OsuwariSeat, SeatedOn, resit_osuwari};
use areka_placement::osuwari_args::OsuwariZOrder;
use areka_placement::resolver::Anchor;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::{GhostWindowMarker, GhostWindows};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::debug;
use wintf::ecs::window::{
    Beside, BesideSide, WindowBandQueue, WindowBesidePlan, WindowId, ZOrderChainPlan,
};
use wintf::ecs::{SizeI, WindowHandle, WindowPos};

use super::move_hold::ShownRatioSource;
use crate::target_map::window_scope;

/// 相手が変わった窓 `changed` のうち、席 `seat` のものを座り直させる。
///
/// 時間をかけて動いている窓（`in_flight` が真を返した窓）は着いたときに、DPI の整合待ちの窓は待ちが
/// 解けたフレームの拡大率の相が、部品に書かれた新しい相手で座り直させる。
pub(super) fn resit_retargeted(
    world: &mut World,
    seat: GhostSeatId,
    changed: &[Entity],
    in_flight: &mut dyn FnMut(Entity) -> bool,
) {
    for &window in changed {
        if world.get::<GhostWindowMarker>(window).map(|m| m.seat) != Some(seat) {
            continue;
        }
        if !resits_later(world, seat, window, in_flight) {
            resit_osuwari(world, window, false, PlacementRoute::Resnap);
        }
    }
}

/// 今は座り直させず、着いた後か DPI の整合待ちが解けた後に任せる窓か。
fn resits_later(
    world: &mut World,
    seat: GhostSeatId,
    window: Entity,
    in_flight: &mut dyn FnMut(Entity) -> bool,
) -> bool {
    if in_flight(window) {
        debug!(
            event = "osuwari_resit_after_move",
            seat = %seat,
            ?window,
            "動いている窓は着いた後に座り直す"
        );
        return true;
    }
    dpi_sync::defers_window_write(world, window, HoldSite::Resnap)
}

/// 席のキャラ窓へ、表示している面のお座り位置を写す。変わったお座りの窓は座り直させる。
///
/// 窓の大きさが表示の大きさと違う窓は、同じフレームの大きさの着地が新しい点で座り直させる。
pub(super) fn push_osuwari_points<S: ShownRatioSource + ?Sized>(
    source: &S,
    seat: GhostSeatId,
    world: &mut World,
    in_flight: &mut dyn FnMut(Entity) -> bool,
) {
    let Some(windows) = seat_windows(world, seat) else {
        return;
    };
    let changed: Vec<(u32, Entity, ShownOsuwariPoint)> = windows
        .scopes()
        .filter_map(|s| {
            let window = windows.char_window(s)?;
            let scope = window_scope(s)?;
            let point = source.osuwari_point(scope)?;
            let differs = match world.get::<ShownOsuwariPoint>(window) {
                Some(before) => *before != point,
                None => point.x.is_some() || point.y.is_some(),
            };
            differs.then_some((scope, window, point))
        })
        .collect();
    for (scope, window, point) in changed {
        let Ok(mut entity) = world.get_entity_mut(window) else {
            continue;
        };
        let osuwari = matches!(
            entity.insert(point).get::<Anchored>(),
            Some(Anchored(Anchor::Osuwari))
        );
        if !osuwari || resits_later(world, seat, window, in_flight) {
            continue;
        }
        let shown = source
            .physical_size(scope)
            .and_then(|(w, h)| Some(SizeI::new(i32::try_from(w).ok()?, i32::try_from(h).ok()?)));
        let size = world.get::<WindowPos>(window).and_then(|wp| wp.size);
        if shown.is_none() || shown == size {
            resit_osuwari(world, window, false, PlacementRoute::Resnap);
        }
    }
}

/// これから描くタグの倍率の裏返しを、窓のお座り位置へ先に写す。
///
/// 続けて窓をそろえる段が、大きさが同じでも新しい点で 1 回だけ座り直させる。表示層の照会は描き直すまで
/// 前の裏返しを答えるので、ここでは使わない。
pub(super) fn mirror_osuwari_point(
    world: &mut World,
    window: Entity,
    tag: TagScale,
    in_flight: &mut dyn FnMut(Entity) -> bool,
) {
    let (x, y) = tag.axes();
    let mirrored = (x < 0.0, y < 0.0);
    let Some(&before) = world.get::<ShownOsuwariPoint>(window) else {
        return;
    };
    // 点を書いていない面の部品は、裏返しても値を変えない（差し替えの後の写しと食い違わせない）。
    if before.mirrored == mirrored || (before.x.is_none() && before.y.is_none()) {
        return;
    }
    let mut entity = world.entity_mut(window);
    entity.insert(ShownOsuwariPoint { mirrored, ..before });
    if entity.get::<Anchored>() == Some(&Anchored(Anchor::Osuwari)) {
        in_flight(window);
    }
}

/// 席 `seat` の窓の望む前後の順を出し、順が変わりうるフレームでは確かめも頼む。
///
/// `noticed` は相手の事実を読み直したフレームか、`reordered` は重なりの変化の知らせがあったフレームか。
/// 帯の指令の列と鎖の計画の印は確定段が倒すので、それらを積む相の後・確定段の前に呼ぶ。
pub(super) fn publish_beside(world: &mut World, seat: GhostSeatId, noticed: bool, reordered: bool) {
    let key = seat.chain_key();
    let target = desired_beside(world, seat);
    let has_item = |plan: &WindowBesidePlan| plan.contains(key);
    if target.is_none() && !world.get_resource().is_some_and(has_item) {
        return;
    }
    let Some(windows) = seat_windows(world, seat).map(|w| ghost_windows(w).collect()) else {
        return;
    };
    let restacked = world
        .get_resource::<WindowBandQueue>()
        .is_some_and(|queue| !queue.is_empty())
        || world
            .get_resource::<ZOrderChainPlan>()
            .is_some_and(|plan| plan.dirty);
    let Some(mut plan) = world.get_resource_mut::<WindowBesidePlan>() else {
        return;
    };
    plan.publish(key, Beside { windows, target });
    if noticed || restacked {
        plan.request_check(key);
    } else if reordered {
        plan.request_order_check(key);
    }
}

/// 席の窓を隣に置く相手。無いか、互いに座り合うゴーストの中でこの席が譲るなら `None`。
fn desired_beside(world: &World, seat: GhostSeatId) -> Option<(WindowId, BesideSide)> {
    let (target, side) = adopted_target(world, seat)?;
    let mut passed = Vec::new();
    let mut next = owner_of(world, target);
    while let Some(ghost) = next {
        if ghost == seat {
            // 1 体だけが譲れば残りの順は両立するので、番号がいちばん大きい席が譲る。
            return passed.iter().any(|&p| p > seat).then_some((target, side));
        }
        if passed.contains(&ghost) {
            break;
        }
        passed.push(ghost);
        next = adopted_target(world, ghost).and_then(|(target, _)| owner_of(world, target));
    }
    Some((target, side))
}

/// ゴーストの前後の順を決める相手: 相手の窓に座っているいちばん小さいスコープのもの。
///
/// 窓の一式はまとめて動くので、同じゴーストの窓に座るスコープは飛ばす。
fn adopted_target(world: &World, seat: GhostSeatId) -> Option<(WindowId, BesideSide)> {
    let windows = seat_windows(world, seat)?;
    windows.scopes().find_map(|scope| {
        let sitting = world.get::<OsuwariSeat>(windows.char_window(scope)?)?;
        let target = sitting
            .target
            .filter(|_| sitting.seated == SeatedOn::Target)?;
        let side = match sitting.spec.zorder {
            OsuwariZOrder::Front => BesideSide::Front,
            OsuwariZOrder::Back => BesideSide::Back,
        };
        (owner_of(world, target.id) != Some(seat)).then_some((target.id, side))
    })
}

/// 窓がどのゴーストのものか（ゴーストの窓でなければ `None`）。
fn owner_of(world: &World, id: WindowId) -> Option<GhostSeatId> {
    let is_id = |window| {
        world
            .get::<WindowHandle>(window)
            .is_some_and(|handle| handle.as_raw() as isize == id.0)
    };
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .find(|&seat| seat_windows(world, seat).is_some_and(|w| ghost_windows(w).any(is_id)))
}

/// 全スコープのキャラクターとバルーンの窓。
fn ghost_windows(windows: &GhostWindows) -> impl Iterator<Item = Entity> + '_ {
    windows
        .scopes()
        .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        .flatten()
}

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "osuwari_follow_tests.rs"]
mod tests;
