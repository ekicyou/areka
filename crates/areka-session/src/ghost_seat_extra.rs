//! 検査用の入口: 指定したゴーストを 2 体目以降の席として起こす本番の関数と、その断り。

use std::path::Path;

use areka_kanade::BootOrigin;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use bevy_ecs::world::World;

use crate::boot_config::{
    BootContext, ConfigInputs, CurrentGhost, LastResort, resolve_balloon_or_last_resort,
};
use crate::boot_resolve::{GhostDecision, GhostRoute, pick_index};
use crate::ghost_session::{
    GhostBootInputsSource, GhostSeatOrigin, GhostSeats, boot_extra_strict, commit_ghost_windows,
    prepare_ghost_windows, seat_session,
};

/// 2 体目以降を起こさなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtraSeatRefusal {
    /// 同じゴーストのフォルダの席がもう在る。
    DuplicateGhost { seated: GhostSeatId },
    /// ゴーストのフォルダが無い（`ghost/master/descript.txt` が見つからない）。
    NotFound,
    /// ゴーストは在るが、バルーンか窓の配置を読めない。
    Unreadable { reason: String },
    /// 起こせなかった（起動の文脈が無いか、起動の結線が成立しない）。
    BootFailed { reason: String },
}

/// 指定したゴーストを 2 体目以降の席（由来は検査用の入口）として起こす。
///
/// すでに動いている席の窓・台本・SHIORI には触れない。断るときは理由を記録してから `Err` を返し、
/// 席も窓も残さない。起動のイベントは 1 体目と同じ順で、前回はきれいに終わった扱い。
pub fn boot_extra_seat(
    world: &mut World,
    ghost_dir: &Path,
) -> Result<GhostSeatId, ExtraSeatRefusal> {
    let dir = ghost_dir.display().to_string();
    if let Some(seated) = world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.seat_of_folder(ghost_dir))
    {
        tracing::warn!(
            event = "extra_seat_duplicate",
            seat = %seated,
            ghost = %dir,
            "同じゴーストがもう動いているので、2 体目として起こさない"
        );
        return Err(ExtraSeatRefusal::DuplicateGhost { seated });
    }
    if !areka_ghost::catalog::is_ghost_dir(ghost_dir) {
        tracing::warn!(
            event = "extra_seat_not_found",
            ghost = %dir,
            "ゴーストのフォルダが見つからないので、2 体目として起こさない"
        );
        return Err(ExtraSeatRefusal::NotFound);
    }
    let roots = world.get_resource::<BootContext>().map(|c| c.roots.clone());
    let (Some(roots), true) = (roots, world.contains_non_send::<GhostBootInputsSource>()) else {
        return Err(boot_failed(&dir, "no_context".to_owned()));
    };
    let ghost = GhostDecision {
        route: GhostRoute::Pointed,
        dir: ghost_dir.to_path_buf(),
        folder: ghost_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned()),
    };
    let last = LastResort::DefaultGhost { booting: &ghost };
    let balloon = resolve_balloon_or_last_resort(&roots, ghost_dir, last, pick_index)
        .map_err(|unresolved| unreadable(&dir, "balloon", unresolved.to_string()))?;
    let cfg = ConfigInputs {
        ghost_root: ghost_dir.to_path_buf(),
        balloon_root: balloon.dir.clone(),
    };
    let prepared = prepare_ghost_windows(world, &cfg)
        .map_err(|err| unreadable(&dir, "windows", err.to_string()))?;
    let inputs = (world.non_send::<GhostBootInputsSource>().0)(&cfg, BootOrigin::Plain);
    let session = boot_extra_strict(world, inputs, &prepared.descript, &ghost, &balloon)
        .map_err(|_| boot_failed(&dir, "boot".to_owned()))?;
    let current = CurrentGhost {
        cfg,
        ghost,
        balloon,
    };
    let seat = seat_session(world, session, current, GhostSeatOrigin::TestEntry);
    commit_ghost_windows(world, prepared, seat);
    tracing::info!(
        event = "extra_seat_booted",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        root = %dir,
        "検査用の入口でゴーストを起こした"
    );
    Ok(seat)
}

fn unreadable(dir: &str, stage: &str, reason: String) -> ExtraSeatRefusal {
    tracing::error!(
        event = "extra_seat_unreadable",
        ghost = %dir,
        stage,
        reason = %reason,
        "ゴーストを読めないので、2 体目として起こさない"
    );
    ExtraSeatRefusal::Unreadable { reason }
}

fn boot_failed(dir: &str, reason: String) -> ExtraSeatRefusal {
    tracing::error!(
        event = "extra_seat_boot_failed",
        ghost = %dir,
        reason = %reason,
        "ゴーストを起こせなかったので、席を作らない"
    );
    ExtraSeatRefusal::BootFailed { reason }
}

#[cfg(test)]
#[path = "ghost_seat_extra_tests.rs"]
mod tests;
