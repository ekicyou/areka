//! 毎フレームの相を席ごとに回す繰り返し（席の結線の取り出しと戻し）。

use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, in_seat_map, put_in_seat_map, seats_in_map, take_from_seat_map,
};
use bevy_ecs::world::World;

use super::RuntimeWiring;

/// 結線の在る席が 1 つでもあるか。
pub(super) fn any_seat_wired(world: &World) -> bool {
    !seats_in_map::<RuntimeWiring>(world).is_empty()
}

/// 結線の在る席を起きた順に 1 つずつ席の表から取り出して `phases` を回し、同じ席へ戻す。
///
/// 取り出している間に同じ席の結線を読む所は無い（入力のハンドラは別の段で走る）。相の間に同じ席へ
/// 新しい結線が据わったときは新しい方を残し、相の間に席が降りたときは戻さずに、取り出した結線を落とす。
pub(super) fn for_each_wired_seat(
    world: &mut World,
    mut phases: impl FnMut(&mut RuntimeWiring, GhostSeatId, &mut World),
) {
    for seat in seats_in_map::<RuntimeWiring>(world) {
        let Some(mut wiring) = take_from_seat_map::<RuntimeWiring>(world, seat) else {
            continue;
        };
        phases(&mut wiring, seat, world);
        if in_seat_map::<RuntimeWiring>(world, seat).is_some() {
            tracing::debug!(
                event = "seat_wiring_replaced_during_phases",
                seat = %seat,
                "相の間に席へ新しい結線が据わった——取り出した結線は戻さない"
            );
            continue;
        }
        if seat_forgotten(world, seat) {
            tracing::debug!(
                event = "seat_forgotten_during_phases",
                seat = %seat,
                "相の間に席が降りた——取り出した結線は戻さない"
            );
            continue;
        }
        put_in_seat_map(world, seat, wiring);
    }
}

/// 席の索引が在り、その席が索引に居ない（索引の無い World は席を降ろせないので降りていない）。
fn seat_forgotten(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<GhostSeatIndex>()
        .is_some_and(|index| index.entity(seat).is_none())
}

#[cfg(test)]
#[path = "seat_loop_tests.rs"]
mod tests;
