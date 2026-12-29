//! 本体の口の束の中身と据え付け。

use areka_runtime::session_hooks::SessionHooks;
use bevy_ecs::world::World;

/// 口を World へ据える（`ghost_session::register_systems` の先頭から・何度呼んでも同じ）。
pub fn install(world: &mut World) {
    world.insert_resource(SessionHooks);
}
