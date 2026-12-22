//! お座りの窓が、相手の窓と表示中の面のお座り位置の変化に付いて行く相。

use areka_emo_present::TagScale;
use areka_emo_present::presenter::ShownOsuwariPoint;
use areka_placement::diag::PlacementRoute;
use areka_placement::dpi_sync::{self, HoldSite};
use areka_placement::follow::{Anchored, resit_osuwari};
use areka_placement::resolver::Anchor;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::GhostWindowMarker;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::debug;
use wintf::ecs::{SizeI, WindowPos};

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

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "osuwari_follow_tests.rs"]
mod tests;
