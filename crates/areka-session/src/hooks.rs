//! 本体の口の束の中身と据え付け。
//!
//! 各関数は `areka-input` が口（`SessionHooks`）から引く本体の読み。記録は持たない（記録は
//! `areka-input` の呼び手に残る）。

use areka_interface::seat_ghost::seat_seriko;
use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;

use crate::ghost_switch::switch_in_flight;
use areka_runtime::session_hooks::SessionHooks;

const HOOKS: SessionHooks = SessionHooks {
    seriko_sink: seat_seriko,
    ghost_switch_in_flight,
    seat_leaving: crate::seat_closing::seat_leaving,
};

/// 口を World へ据える（`ghost_session::register_systems` の先頭から・何度呼んでも同じ）。
pub fn install(world: &mut World) {
    world.insert_resource(HOOKS);
}

fn ghost_switch_in_flight(world: &World, seat: GhostSeatId) -> bool {
    switch_in_flight(world, seat).is_some()
}
