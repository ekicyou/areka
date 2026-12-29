//! 2 体目以降の席: 指定したゴーストを起こす本番の関数（検査用の入口・前回の並びの復元）と、その断り。

use std::path::Path;

use areka_kanade::BootOrigin;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use bevy_ecs::world::World;

use crate::boot_config::{LastResort, resolve_balloon_or_last_resort};
use crate::boot_resolve::pick_index;
use crate::ghost_session::{
    GhostBootInputsSource, GhostSeatOrigin, boot_extra_strict, commit_ghost_windows,
    prepare_ghost_windows, seat_running, seat_session,
};
use crate::package::side_of;
use crate::roots::user_root::refuses_install_folder;
use areka_interface::boot_context::BootContext;
use areka_interface::seat_current::{ConfigInputs, CurrentGhost};
use areka_interface::seat_current::{GhostDecision, GhostRoute};

/// 2 体目以降を起こさなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtraSeatRefusal {
    /// 同じゴーストのフォルダの席がもう在る。
    DuplicateGhost { seated: GhostSeatId },
    /// ゴーストのフォルダが無い（`ghost/master/descript.txt` が見つからない）。
    NotFound,
    /// ゴーストは在るが、バルーンか窓の配置を読めない。
    Unreadable { reason: String },
    /// 起こせなかった（起動の文脈が無い・フォルダが入れ先の中・起動の結線が成立しない）。
    BootFailed { reason: String },
}

/// 指定したゴーストを `origin` の 2 体目以降の席として、kanade へはふつうの起動として起こす。
pub fn boot_extra_seat(
    world: &mut World,
    ghost_dir: &Path,
    origin: GhostSeatOrigin,
) -> Result<GhostSeatId, ExtraSeatRefusal> {
    boot_extra_seat_with(world, ghost_dir, origin, BootOrigin::Plain)
}

/// 指定したゴーストを `origin` の 2 体目以降の席として、kanade への起動の由来 `boot` で起こす。
///
/// すでに動いている席の窓・台本・SHIORI には触れない。断るときは理由を記録してから `Err` を返し、
/// 席も窓も残さない。同じゴースト（フォルダ名）がほかの席で動いていれば、窓・名簿・SHIORI より前に断る。
/// MSIX 版で入れ先の中のフォルダを渡されたときも同じ所で断る。
/// 起動のイベントは 1 体目と同じ順で、前回はきれいに終わった扱い。
/// App の範囲を書く由来なら、起こす前に起動中の印へ加え、起こせなければ外す。
pub fn boot_extra_seat_with(
    world: &mut World,
    ghost_dir: &Path,
    origin: GhostSeatOrigin,
    boot: BootOrigin,
) -> Result<GhostSeatId, ExtraSeatRefusal> {
    let dir = ghost_dir.display().to_string();
    let ghost = GhostDecision {
        route: GhostRoute::Pointed,
        dir: ghost_dir.to_path_buf(),
        folder: ghost_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned()),
    };
    let folder = crate::boot_resolve::running_folder(&ghost);
    if let Some(seated) = seat_running(world, &folder, None) {
        tracing::warn!(
            event = "extra_seat_duplicate",
            seat = %seated,
            ghost = %dir,
            reason = "running_in_other_seat",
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
    if refuses_install_folder(&side_of(world), &roots, ghost_dir) {
        return Err(boot_failed(&dir, "install_folder".to_owned()));
    }
    let last = LastResort::DefaultGhost { booting: &ghost };
    let balloon = resolve_balloon_or_last_resort(&roots, ghost_dir, last, pick_index)
        .map_err(|unresolved| unreadable(&dir, "balloon", unresolved.to_string()))?;
    let cfg = ConfigInputs {
        ghost_root: ghost_dir.to_path_buf(),
        balloon_root: balloon.dir.clone(),
    };
    let prepared = prepare_ghost_windows(world, &cfg)
        .map_err(|err| unreadable(&dir, "windows", err.to_string()))?;
    if origin.writes_app_scope()
        && let Err(failure) =
            crate::seat_roster::try_update(world, |roster, app| roster.add(app, &folder))
    {
        crate::write_failure::fatal(world, failure);
        return Err(boot_failed(&dir, "roster_write".to_owned()));
    }
    let inputs = (world.non_send::<GhostBootInputsSource>().0)(&cfg, boot);
    let Ok(session) =
        boot_extra_strict(world, inputs, &prepared.descript, &ghost, &balloon, origin)
    else {
        if origin.writes_app_scope() {
            crate::seat_roster::update(world, |roster, app| roster.withdraw(app, &folder));
        }
        return Err(boot_failed(&dir, "boot".to_owned()));
    };
    let current = CurrentGhost {
        cfg,
        ghost,
        balloon,
    };
    let seat = seat_session(world, session, current, origin);
    commit_ghost_windows(world, prepared, seat);
    tracing::info!(
        event = "extra_seat_booted",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        root = %dir,
        origin = ?origin,
        "2 体目以降のゴーストを起こした"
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
pub(crate) mod tests;

#[cfg(test)]
#[path = "ghost_seat_extra_roster_tests.rs"]
mod roster_tests;
