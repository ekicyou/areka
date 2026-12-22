//! お座りの窓が、相手の窓の変化に付いて行く相。

use areka_placement::diag::PlacementRoute;
use areka_placement::dpi_sync::{self, HoldSite};
use areka_placement::follow::resit_osuwari;
use areka_placement::seat::GhostSeatId;
use areka_placement::spawn::GhostWindowMarker;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::debug;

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
        if in_flight(window) {
            debug!(
                event = "osuwari_resit_after_move",
                seat = %seat,
                ?window,
                "動いている窓は着いた後に座り直す"
            );
            continue;
        }
        if dpi_sync::defers_window_write(world, window, HoldSite::Resnap) {
            continue;
        }
        resit_osuwari(world, window, false, PlacementRoute::Resnap);
    }
}

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "osuwari_follow_tests.rs"]
mod tests;
