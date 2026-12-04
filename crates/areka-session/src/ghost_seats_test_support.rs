//! テストがゴーストの席を組む唯一の入口。

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use bevy_ecs::world::World;

use crate::boot_config::BootContext;
use crate::ghost_session::{GhostSeatCurrent, GhostSeatOrigin, GhostSeats, GhostSession};

/// 席に `session` を据える（1 体の World は席 1 つ）。
pub fn seat_for_test(world: &mut World, session: GhostSession) {
    seat_slot_for_test(world, Some(session));
}

/// 1 体の World の席を据える（2 度目からは同じ席の中身を替える）。`None` は降ろした後（ゴーストが居ない）の席。
pub fn seat_slot_for_test(world: &mut World, session: Option<GhostSession>) {
    let seat = first_seat(world).unwrap_or_else(|| {
        let names = session
            .as_ref()
            .map(crate::ghost_session::ghost_seats::seat_names)
            .unwrap_or(GhostSeatNames {
                name: String::new(),
                sakura_name: String::new(),
            });
        let (seat, entity) = GhostSeatIndex::allocate(world, names);
        let current = world
            .get_resource::<BootContext>()
            .map(|ctx| GhostSeatCurrent(ctx.current.clone()));
        let mut e = world.entity_mut(entity);
        e.insert(GhostSeatOrigin::Startup);
        if let Some(current) = current {
            e.insert(current);
        }
        seat
    });
    if !world.contains_non_send::<GhostSeats>() {
        world.insert_non_send(GhostSeats::default());
    }
    let mut seats = world.non_send_mut::<GhostSeats>();
    match session {
        Some(session) => seats.put(seat, session),
        None => drop(seats.take(seat)),
    }
}

/// 最初の席のセッション（1 体の World の読み口）。
pub fn session_for_test(world: &World) -> Option<&GhostSession> {
    world.get_non_send::<GhostSeats>()?.get(first_seat(world)?)
}

/// 最初の席のセッション（書き換える読み口）。
pub fn session_for_test_mut(world: &mut World) -> Option<&mut GhostSession> {
    let seat = first_seat(world)?;
    world
        .get_non_send_mut::<GhostSeats>()?
        .into_inner()
        .get_mut(seat)
}

/// 最初の席からセッションを取り出す（席は残る）。
pub fn take_session_for_test(world: &mut World) -> Option<GhostSession> {
    let seat = first_seat(world)?;
    world.get_non_send_mut::<GhostSeats>()?.take(seat)
}

/// 最初の席の識別子（1 体の World の席）。
pub fn first_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .next()
}
