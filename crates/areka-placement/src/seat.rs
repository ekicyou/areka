//! ゴーストの席の識別子・席の entity・席の表の器・消し方の登録。

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;

use crate::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};

/// ゴーストの席の識別子（プロセスの中で 1 から増やし、使い回さない）。
///
/// `Entity` の番号は despawn の後に使い回されるので、席の識別子にはしない。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct GhostSeatId(u32);

impl GhostSeatId {
    /// 新しい World で最初に振られる席の識別子（テストの窓の組み立てが使う）。
    #[cfg(any(test, feature = "test-support"))]
    pub const FIRST: GhostSeatId = GhostSeatId(1);

    pub fn get(self) -> u32 {
        self.0
    }

    /// 席の重なりの鎖を wintf の受け口で見分ける鍵。
    pub fn chain_key(self) -> wintf::ecs::window::ZOrderChainKey {
        wintf::ecs::window::ZOrderChainKey(u64::from(self.0))
    }
}

impl std::fmt::Display for GhostSeatId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// 席の entity に付く印。
#[derive(Component, Clone, Copy, Debug)]
pub struct GhostSeat {
    pub id: GhostSeatId,
}

/// 席の名前（ゴーストの名前と本体側の名前）。
#[derive(Component, Clone, Debug)]
pub struct GhostSeatNames {
    pub name: String,
    pub sakura_name: String,
}

/// 席の識別子から席の entity を引く索引（識別子の順＝起きた順）。
#[derive(Resource, Default, Debug)]
pub struct GhostSeatIndex {
    next: u32,
    seats: BTreeMap<GhostSeatId, Entity>,
}

impl GhostSeatIndex {
    /// 新しい識別子を振り、席の entity を作って索引に載せる。
    pub fn allocate(world: &mut World, names: GhostSeatNames) -> (GhostSeatId, Entity) {
        let mut index = world.get_resource_or_init::<GhostSeatIndex>();
        index.next += 1;
        let seat = GhostSeatId(index.next);
        let entity = world.spawn((GhostSeat { id: seat }, names)).id();
        world
            .resource_mut::<GhostSeatIndex>()
            .seats
            .insert(seat, entity);
        (seat, entity)
    }

    pub fn entity(&self, seat: GhostSeatId) -> Option<Entity> {
        self.seats.get(&seat).copied()
    }

    pub fn in_boot_order(&self) -> impl Iterator<Item = GhostSeatId> + '_ {
        self.seats.keys().copied()
    }

    pub fn len(&self) -> usize {
        self.seats.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    /// 一度でも席を振ったか（テストの窓の組み立てが最初の席を据えるかを決める）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn has_allocated(&self) -> bool {
        self.next > 0
    }
}

/// 席を降ろす。席の entity を消し、登録された消し方を全部呼ぶ。
pub fn forget_seat(world: &mut World, seat: GhostSeatId) {
    let entity = world
        .get_resource_mut::<GhostSeatIndex>()
        .and_then(|mut index| index.seats.remove(&seat));
    if let Some(entity) = entity {
        world.despawn(entity);
    }
    let forgetters = world
        .get_resource::<GhostSeatForgetters>()
        .map(|f| f.0.clone())
        .unwrap_or_default();
    for forget in forgetters {
        forget(world, seat);
    }
}

/// 席のゴーストの名前（記録の `ghost` の欄）。席の entity か名前が無ければ空。
pub fn seat_ghost_name(world: &World, seat: GhostSeatId) -> &str {
    world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
        .and_then(|entity| world.get::<GhostSeatNames>(entity))
        .map_or("", |names| names.name.as_str())
}

/// 窓の entity から（席・スコープ）を引く。席とスコープの印が揃ったゴーストの窓でなければ `None`。
pub fn seat_scope(world: &World, window: Entity) -> Option<(GhostSeatId, usize)> {
    let window = world.get_entity(window).ok()?;
    let seat = window.get::<GhostWindowMarker>()?.seat;
    let scope = window
        .get::<CharWindowMarker>()
        .map(|m| m.scope)
        .or_else(|| window.get::<BalloonWindowMarker>().map(|m| m.scope))?;
    Some((seat, scope))
}

/// `!Send` の結線を席ごとに持つ器（NonSend として World に置く）。
pub struct GhostSeatMap<T>(BTreeMap<GhostSeatId, T>);

impl<T> Default for GhostSeatMap<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> GhostSeatMap<T> {
    pub fn get(&self, seat: GhostSeatId) -> Option<&T> {
        self.0.get(&seat)
    }

    pub fn get_mut(&mut self, seat: GhostSeatId) -> Option<&mut T> {
        self.0.get_mut(&seat)
    }

    pub fn insert(&mut self, seat: GhostSeatId, value: T) -> Option<T> {
        self.0.insert(seat, value)
    }

    pub fn remove(&mut self, seat: GhostSeatId) -> Option<T> {
        self.0.remove(&seat)
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (GhostSeatId, &T)> {
        self.0.iter().map(|(seat, value)| (*seat, value))
    }
}

/// 席の表（`GhostSeatMap<T>`）の席の値を入れ替える。表が無ければ作る。
pub fn put_in_seat_map<T: 'static>(world: &mut World, seat: GhostSeatId, value: T) {
    if !world.contains_non_send::<GhostSeatMap<T>>() {
        world.insert_non_send(GhostSeatMap::<T>::default());
    }
    world.non_send_mut::<GhostSeatMap<T>>().insert(seat, value);
}

/// 席の表の席の値（表か席の値が無ければ `None`）。
pub fn in_seat_map<T: 'static>(world: &World, seat: GhostSeatId) -> Option<&T> {
    world.get_non_send::<GhostSeatMap<T>>()?.get(seat)
}

/// 席の表の席の値を書き換える口（表か席の値が無ければ `None`）。
pub fn in_seat_map_mut<T: 'static>(world: &mut World, seat: GhostSeatId) -> Option<&mut T> {
    world
        .get_non_send_mut::<GhostSeatMap<T>>()?
        .into_inner()
        .get_mut(seat)
}

/// 席の表から席の値を取り出す（席は表から外れる）。
pub fn take_from_seat_map<T: 'static>(world: &mut World, seat: GhostSeatId) -> Option<T> {
    world.get_non_send_mut::<GhostSeatMap<T>>()?.remove(seat)
}

/// 席の表に値の在る席（識別子の順＝起きた順）。
pub fn seats_in_map<T: 'static>(world: &World) -> SeatIds {
    let mut ids = SeatIds::default();
    if let Some(map) = world.get_non_send::<GhostSeatMap<T>>() {
        let mut seats = map.iter().map(|(seat, _)| seat);
        for seat in seats.by_ref().take(SEAT_IDS_INLINE) {
            ids.head[ids.len] = seat;
            ids.len += 1;
        }
        let rest: Vec<GhostSeatId> = seats.collect();
        ids.rest = rest.into_iter();
    }
    ids
}

const SEAT_IDS_INLINE: usize = 8;

/// 席の識別子の写し（[`seats_in_map`] の戻り）。席が 8 つまでならヒープを使わない。
#[derive(Debug)]
pub struct SeatIds {
    head: [GhostSeatId; SEAT_IDS_INLINE],
    len: usize,
    next: usize,
    rest: std::vec::IntoIter<GhostSeatId>,
}

impl Default for SeatIds {
    fn default() -> Self {
        Self {
            head: [GhostSeatId(0); SEAT_IDS_INLINE],
            len: 0,
            next: 0,
            rest: Vec::new().into_iter(),
        }
    }
}

impl SeatIds {
    pub fn is_empty(&self) -> bool {
        self.next == self.len && self.rest.len() == 0
    }
}

impl Iterator for SeatIds {
    type Item = GhostSeatId;

    fn next(&mut self) -> Option<GhostSeatId> {
        if self.next < self.len {
            self.next += 1;
            return Some(self.head[self.next - 1]);
        }
        self.rest.next()
    }
}

/// 席の表から席を消す（[`GhostSeatForgetters`] へ登録する消し方）。
pub fn forget_in_seat_map<T: 'static>(world: &mut World, seat: GhostSeatId) {
    if let Some(mut map) = world.get_non_send_mut::<GhostSeatMap<T>>() {
        map.remove(seat);
    }
}

/// テストの World の最初の席（[`GhostSeatId::FIRST`]）の席の表の値を読み書きする口。
#[cfg(any(test, feature = "test-support"))]
pub trait SeatMapForTest {
    fn put_first_seat_map<T: 'static>(&mut self, value: T);
    fn first_seat_map<T: 'static>(&self) -> Option<&T>;
    fn first_seat_map_mut<T: 'static>(&mut self) -> Option<&mut T>;
    fn take_first_seat_map<T: 'static>(&mut self) -> Option<T>;
}

#[cfg(any(test, feature = "test-support"))]
impl SeatMapForTest for World {
    fn put_first_seat_map<T: 'static>(&mut self, value: T) {
        put_in_seat_map(self, GhostSeatId::FIRST, value);
    }

    fn first_seat_map<T: 'static>(&self) -> Option<&T> {
        in_seat_map(self, GhostSeatId::FIRST)
    }

    fn first_seat_map_mut<T: 'static>(&mut self) -> Option<&mut T> {
        in_seat_map_mut(self, GhostSeatId::FIRST)
    }

    fn take_first_seat_map<T: 'static>(&mut self) -> Option<T> {
        take_from_seat_map(self, GhostSeatId::FIRST)
    }
}

/// 各クレートが自分の器の消し方を登録する表（系の登録のときに 1 回）。
#[derive(Resource, Default)]
pub struct GhostSeatForgetters(Vec<fn(&mut World, GhostSeatId)>);

impl GhostSeatForgetters {
    pub fn register(&mut self, forget: fn(&mut World, GhostSeatId)) {
        self.0.push(forget);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
#[path = "seat_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "seat_alloc_tests.rs"]
mod seat_alloc_tests;
