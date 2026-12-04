//! 起動の引数（`--test-extra-ghost`）の 2 体目以降と前回の並びの残りを、1 体目の起動の直後に 1 本ずつ起こす。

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

/// 前回の並びの残りを並びの順にふつうの席として起こす。断られた 1 体は飛ばして残りを起こす。
pub(crate) fn boot_restored(world: &mut World, ghost_dirs: &[PathBuf]) {
    use areka_session::ghost_seat_extra::ExtraSeatRefusal;
    for dir in ghost_dirs {
        let Err(refusal) = areka_session::ghost_seat_extra::boot_extra_seat(
            world,
            dir,
            areka_session::ghost_session::GhostSeatOrigin::Startup,
        ) else {
            continue;
        };
        let reason = match refusal {
            ExtraSeatRefusal::DuplicateGhost { .. } => "duplicate",
            ExtraSeatRefusal::NotFound => "not_found",
            ExtraSeatRefusal::Unreadable { .. } => "unreadable",
            ExtraSeatRefusal::BootFailed { .. } => "boot_failed",
        };
        tracing::warn!(
            event = "restore_skipped",
            ghost = %dir.file_name().unwrap_or_default().to_string_lossy(),
            reason,
            "前回の並びのゴーストを起こせないので、飛ばして残りを起こします"
        );
    }
}

#[cfg(test)]
#[path = "seat_extra_boot_tests.rs"]
mod tests;
