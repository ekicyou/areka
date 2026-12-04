//! テストがゴーストの置き場を組む唯一の入口。

use bevy_ecs::world::World;

use crate::ghost_session::{GhostSession, GhostSlot};

/// 置き場を `session` で据える（1 体の World は席 1 つ）。
pub fn seat_for_test(world: &mut World, session: GhostSession) {
    seat_slot_for_test(world, Some(session));
}

/// 置き場を据える。`None` は降ろした後（ゴーストが居ない）の置き場。
pub fn seat_slot_for_test(world: &mut World, session: Option<GhostSession>) {
    world.insert_non_send(GhostSlot(session));
}
