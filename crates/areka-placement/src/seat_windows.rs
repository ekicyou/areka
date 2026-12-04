//! 席の entity の窓の正本の引き口と、窓を作った席の entity へ正本を付ける手続き。

use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;

use crate::seat::{GhostSeatId, GhostSeatIndex};
use crate::spawn::{GhostWindowMarker, GhostWindows};

/// 席の窓の正本（席の entity の [`GhostWindows`]）。
pub fn seat_windows(world: &World, seat: GhostSeatId) -> Option<&GhostWindows> {
    world.get::<GhostWindows>(world.get_resource::<GhostSeatIndex>()?.entity(seat)?)
}

/// 席の窓の正本を書き換える口。
pub fn seat_windows_mut(world: &mut World, seat: GhostSeatId) -> Option<Mut<'_, GhostWindows>> {
    let entity = world.get_resource::<GhostSeatIndex>()?.entity(seat)?;
    world.get_mut::<GhostWindows>(entity)
}

/// 窓を作った席の entity に窓の正本を付ける。
pub(crate) fn put_seat_windows(world: &mut World, seat: GhostSeatId, windows: GhostWindows) {
    match world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
    {
        Some(entity) => {
            world.entity_mut(entity).insert(windows);
        }
        None => tracing::error!(
            seat = %seat,
            "placement: 窓を作った席の entity が無いので窓の正本を付けられない"
        ),
    }
}

/// 窓の印の席の窓の正本（印の外れの hook が書く）。
pub(crate) fn marker_seat_windows_mut<'w>(
    world: &'w mut DeferredWorld,
    window: Entity,
) -> Option<Mut<'w, GhostWindows>> {
    let seat = world.get::<GhostWindowMarker>(window)?.seat;
    let entity = world.get_resource::<GhostSeatIndex>()?.entity(seat)?;
    world.get_mut::<GhostWindows>(entity)
}

/// 全部の席の entity から窓の正本を外す。
pub fn remove_all_seat_windows(world: &mut World) {
    let seats: Vec<Entity> = world
        .get_resource::<GhostSeatIndex>()
        .map(|index| {
            index
                .in_boot_order()
                .filter_map(|seat| index.entity(seat))
                .collect()
        })
        .unwrap_or_default();
    for entity in seats {
        world.entity_mut(entity).remove::<GhostWindows>();
    }
}

/// テストの World の最初の席（1 体の World の席）の窓の正本を読み書きする口。
#[cfg(any(test, feature = "test-support"))]
pub trait SeatWindowsForTest {
    fn get_first_seat_windows(&self) -> Option<&GhostWindows>;
    fn get_first_seat_windows_mut(&mut self) -> Option<Mut<'_, GhostWindows>>;
    fn remove_first_seat_windows(&mut self) -> Option<GhostWindows>;
    fn insert_first_seat_windows(&mut self, windows: GhostWindows);

    fn first_seat_windows(&self) -> &GhostWindows {
        self.get_first_seat_windows()
            .expect("最初の席に窓の正本が無い")
    }

    fn first_seat_windows_mut(&mut self) -> Mut<'_, GhostWindows> {
        self.get_first_seat_windows_mut()
            .expect("最初の席に窓の正本が無い")
    }

    fn has_first_seat_windows(&self) -> bool {
        self.get_first_seat_windows().is_some()
    }
}

#[cfg(any(test, feature = "test-support"))]
impl SeatWindowsForTest for World {
    fn get_first_seat_windows(&self) -> Option<&GhostWindows> {
        let seat = self
            .get_resource::<GhostSeatIndex>()?
            .in_boot_order()
            .next()?;
        seat_windows(self, seat)
    }

    fn get_first_seat_windows_mut(&mut self) -> Option<Mut<'_, GhostWindows>> {
        let seat = self
            .get_resource::<GhostSeatIndex>()?
            .in_boot_order()
            .next()?;
        seat_windows_mut(self, seat)
    }

    fn remove_first_seat_windows(&mut self) -> Option<GhostWindows> {
        let index = self.get_resource::<GhostSeatIndex>()?;
        let entity = index.entity(index.in_boot_order().next()?)?;
        self.entity_mut(entity).take::<GhostWindows>()
    }

    fn insert_first_seat_windows(&mut self, windows: GhostWindows) {
        let index = self.resource::<GhostSeatIndex>();
        let first = index.in_boot_order().next().expect("最初の席が無い");
        let entity = index.entity(first).expect("最初の席の entity が無い");
        self.entity_mut(entity).insert(windows);
    }
}

#[cfg(test)]
#[path = "seat_windows_tests.rs"]
mod tests;
