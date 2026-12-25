//! 席の entity の窓の正本と窓の側の状態の引き口と、窓を作った席の entity へ正本を付ける手続き。

use bevy_ecs::component::Mutable;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;

use std::collections::{BTreeMap, BTreeSet};

use crate::balloon_settled::{BalloonSettled, record_settled};
use crate::chain_finalize::AdjacencyMark;
use crate::display_scaling::DisplayScalingSeed;
use crate::persist::RestoredPositionsClamped;
use crate::raise_on_talk::RaiseOnTalkSetting;
use crate::reset_pos::DefaultPlacementBasis;
use crate::seat::{GhostSeatId, GhostSeatIndex};
use crate::spawn::{GhostWindowMarker, GhostWindows};

fn seat_entity(world: &World, seat: GhostSeatId) -> Option<Entity> {
    world.get_resource::<GhostSeatIndex>()?.entity(seat)
}

/// 席の entity に付いた窓の側の状態（台帳・印）を読む。
pub fn seat_state<T: Component>(world: &World, seat: GhostSeatId) -> Option<&T> {
    world.get::<T>(seat_entity(world, seat)?)
}

/// 席の entity に付いた窓の側の状態を書き換える口。
pub fn seat_state_mut<T: Component<Mutability = Mutable>>(
    world: &mut World,
    seat: GhostSeatId,
) -> Option<Mut<'_, T>> {
    let entity = seat_entity(world, seat)?;
    world.get_mut::<T>(entity)
}

/// 席の entity の状態を書き換える口。無ければ既定の値を付けてから返す（席の entity が無ければ `None`）。
pub fn seat_state_or_default<T: Component<Mutability = Mutable> + Default>(
    world: &mut World,
    seat: GhostSeatId,
) -> Option<Mut<'_, T>> {
    let entity = seat_entity(world, seat)?;
    let mut seat_entity = world.entity_mut(entity);
    if !seat_entity.contains::<T>() {
        seat_entity.insert(T::default());
    }
    world.get_mut::<T>(entity)
}

/// 席の entity に窓の側の状態を付ける（同じ型があれば上書き）。席の entity が無ければ記録して何もしない。
pub fn put_seat_state<B: Bundle>(world: &mut World, seat: GhostSeatId, state: B) {
    match seat_entity(world, seat) {
        Some(entity) => {
            world.entity_mut(entity).insert(state);
        }
        None => tracing::error!(
            seat = %seat,
            state = std::any::type_name::<B>(),
            "placement: 席の entity が無いので窓の側の状態を付けられない"
        ),
    }
}

/// 席の entity から窓の側の状態を外して返す。
pub fn take_seat_state<T: Component>(world: &mut World, seat: GhostSeatId) -> Option<T> {
    let entity = seat_entity(world, seat)?;
    world.entity_mut(entity).take::<T>()
}

/// 席の窓の正本（席の entity の [`GhostWindows`]）。
pub fn seat_windows(world: &World, seat: GhostSeatId) -> Option<&GhostWindows> {
    seat_state(world, seat)
}

/// 席の窓の正本を書き換える口。
pub fn seat_windows_mut(world: &mut World, seat: GhostSeatId) -> Option<Mut<'_, GhostWindows>> {
    seat_state_mut(world, seat)
}

/// 窓を作った席の entity に窓の正本を付ける。
pub(crate) fn put_seat_windows(world: &mut World, seat: GhostSeatId, windows: GhostWindows) {
    put_seat_state(world, seat, windows);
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

/// 席の entity から窓の側の状態を外す。
pub fn remove_seat_state<B: Bundle>(world: &mut World, seat: GhostSeatId) {
    if let Some(entity) = seat_entity(world, seat) {
        world.entity_mut(entity).remove::<B>();
    }
}

/// 席の窓を閉じた回数（席の entity の Component・無ければ 0 とみなす）。
///
/// 窓を作る閉包は投函したときの値を控え、着いたときに値が進んでいれば窓を作らない。
#[derive(Component, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatWindowsEpoch(pub u64);

/// 席の窓を閉じた回数。席の entity が無ければ `None`。
pub fn seat_windows_epoch(world: &World, seat: GhostSeatId) -> Option<u64> {
    let entity = seat_entity(world, seat)?;
    Some(world.get::<SeatWindowsEpoch>(entity).map_or(0, |e| e.0))
}

/// 席の窓を閉じた回数を 1 進める（席の entity が無ければ何もしない）。
pub fn advance_seat_windows_epoch(world: &mut World, seat: GhostSeatId) {
    if let Some(mut epoch) = seat_state_or_default::<SeatWindowsEpoch>(world, seat) {
        epoch.0 += 1;
    }
}

/// 窓を作る閉包が据える、窓の一式ごとの席の状態の材料。
pub struct SeatWindowsSeed<'a> {
    pub clamped: bool,
    pub default_basis: DefaultPlacementBasis,
    pub sticky_window_raw: Option<&'a str>,
    pub balloon_dontmove: &'a BTreeSet<u32>,
    pub restored_scopes: &'a BTreeMap<usize, Option<AdjacencyMark>>,
    pub scaling: DisplayScalingSeed,
    pub raise_on_talk: bool,
    pub balloon_settled: &'a BTreeMap<usize, BalloonSettled>,
}

/// 窓を作った直後に、窓の一式ごとの状態を席の entity へ上書きで据える（切り替えで古い値を残さない）。
pub fn seed_seat_windows_state(world: &mut World, seat: GhostSeatId, seed: SeatWindowsSeed<'_>) {
    put_seat_state(
        world,
        seat,
        (
            RestoredPositionsClamped(seed.clamped),
            seed.default_basis,
            RaiseOnTalkSetting::new(seed.raise_on_talk),
        ),
    );
    crate::display_scaling::seed_display_scaling(world, seat, seed.scaling);
    // 帳簿は窓を作った後に据える（据える前に作った窓へ書き手が届く）。
    crate::sticky_group_ledger::seed_sticky_descript(world, seat, seed.sticky_window_raw);
    crate::balloon_lock::seed_balloon_lock(world, seat, seed.balloon_dontmove);
    // 記憶から戻したスコープは既定位置を外して覚えた印を据える。既定位置を残すと、起動の並べ直しが
    // 利用者のドラッグ位置を隣接位置へ引き戻す。
    if !seed.restored_scopes.is_empty()
        && let Some(mut gw) = seat_windows_mut(world, seat)
    {
        for (&scope, &mark) in seed.restored_scopes {
            gw.clear_default_char_pos(scope);
            gw.set_remembered_adjacency(scope, mark);
        }
    }
    for (&scope, &settled) in seed.balloon_settled {
        if let Some(c) = seat_windows(world, seat).and_then(|gw| gw.char_window(scope)) {
            record_settled(world, c, settled);
        }
    }
    crate::follow::begin_descript_osuwari(world, seat);
}

/// 席の窓のうち印 `M` の付いた窓（ハンドラを付ける手続きを、閉包を作った席の窓に絞る）。
pub fn seat_window_entities<M: Component>(world: &mut World, seat: GhostSeatId) -> Vec<Entity> {
    world
        .query_filtered::<(Entity, &GhostWindowMarker), With<M>>()
        .iter(world)
        .filter(|(_, marker)| marker.seat == seat)
        .map(|(entity, _)| entity)
        .collect()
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

/// テストの World の最初の席の窓の側の状態を読み書きする口（席が無ければ書く口が最初の席を据える）。
#[cfg(any(test, feature = "test-support"))]
pub trait SeatStateForTest {
    fn first_seat_state<T: Component>(&self) -> Option<&T>;
    fn first_seat_state_mut<T: Component<Mutability = Mutable>>(&mut self) -> Option<Mut<'_, T>>;
    fn put_first_seat_state<B: Bundle>(&mut self, state: B);
    fn take_first_seat_state<T: Component>(&mut self) -> Option<T>;
}

#[cfg(any(test, feature = "test-support"))]
fn first_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .next()
}

#[cfg(any(test, feature = "test-support"))]
impl SeatStateForTest for World {
    fn first_seat_state<T: Component>(&self) -> Option<&T> {
        seat_state(self, first_seat(self)?)
    }

    fn first_seat_state_mut<T: Component<Mutability = Mutable>>(&mut self) -> Option<Mut<'_, T>> {
        let seat = first_seat(self)?;
        seat_state_mut(self, seat)
    }

    fn put_first_seat_state<B: Bundle>(&mut self, state: B) {
        let seat = match first_seat(self) {
            Some(seat) => seat,
            None => crate::test_support::ensure_first_seat(self),
        };
        put_seat_state(self, seat, state);
    }

    fn take_first_seat_state<T: Component>(&mut self) -> Option<T> {
        let seat = first_seat(self)?;
        take_seat_state(self, seat)
    }
}

#[cfg(test)]
#[path = "seat_windows_tests.rs"]
mod tests;
