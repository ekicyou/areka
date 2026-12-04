//! 起動の引数（`--test-extra-ghost`）の 2 体目以降を、1 体目の起動の直後に 1 本ずつ起こす。

use std::path::PathBuf;

use bevy_ecs::world::World;

/// 書いた順に検査用の入口へ渡す。断られても次へ進む（理由は入口が記録済み）。
pub(crate) fn boot_extras(world: &mut World, ghost_dirs: &[PathBuf]) {
    for dir in ghost_dirs {
        let _ = areka_session::ghost_seat_extra::boot_extra_seat(
            world,
            dir,
            areka_session::ghost_session::GhostSeatOrigin::TestEntry,
        );
    }
}
