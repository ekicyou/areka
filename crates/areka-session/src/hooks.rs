//! 本体の口の束の中身と据え付け。
//!
//! 各関数は `areka-runtime` が口（`SessionHooks`）から引く本体の読み書き。記録は持たない（記録は
//! `areka-runtime` の呼び手に残る）。

use std::path::{Path, PathBuf};

use areka_interface::reload_in_flight::{skin_applied, skin_is_reload};
use areka_interface::seat_ghost::{
    SeatGhost, seat_ghost, seat_ghost_mut, seat_kanade, seat_ref_name, seat_seriko,
};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;

use crate::boot_resolve::{record_last_balloon, record_last_shell};
use crate::ghost_session::{seat_current, seat_current_mut};
use crate::ghost_switch::switch_in_flight;
use crate::reload;
use crate::shell_memory;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_runtime::session_hooks::SessionHooks;

const HOOKS: SessionHooks = SessionHooks {
    kanade: seat_kanade,
    seriko_sink: seat_seriko,
    ghost_ref_name: seat_ref_name,
    ghost_folder,
    set_shell_dir,
    set_current_balloon,
    record_last_skin,
    ghost_switch_in_flight,
    reload_skin_applied,
    skin_phase_ended,
    scope_windows_changed,
    events_withheld: areka_interface::swap_board::withholds_events,
    seat_leaving: crate::seat_closing::seat_leaving,
    menu_open: areka_runtime::hold::is_held,
};

/// 口を World へ据える（`ghost_session::register_systems` の先頭から・何度呼んでも同じ）。
pub fn install(world: &mut World) {
    world.insert_resource(HOOKS);
}

fn ghost_folder(world: &World, seat: GhostSeatId) -> Option<String> {
    seat_current(world, seat)?.ghost.folder.clone()
}

fn set_shell_dir(world: &mut World, seat: GhostSeatId, dir: PathBuf) -> bool {
    // 実行系が無ければ使い始めないので、置き場を決めず記録も残さない。
    let Some(memory_root) = seat_ghost(world, seat)
        .filter(|g| g.runtime().is_some())
        .map(|g| shell_memory::layer_root(world, g.ghost_dir(), &dir))
    else {
        return false;
    };
    seat_ghost_mut(world, seat).is_some_and(|g| g.set_shell_dir(dir, memory_root))
}

/// 記憶へは `record_last_skin` が書くので、経路は `Memory`（`BalloonRoute` に腕を足さない）。
/// 実行系が在ればバルーンの層も付け替える。
fn set_current_balloon(world: &mut World, seat: GhostSeatId, target: &SkinCandidate) -> bool {
    let Some(mut current) = seat_current_mut(world, seat) else {
        return false;
    };
    current.0.balloon = BalloonDecision {
        route: BalloonRoute::Memory,
        dir: target.dir.clone(),
        folder: Some(target.folder.clone()),
    };
    if let Some(ghost) = seat_ghost(world, seat) {
        ghost.set_balloon_dir(&target.dir);
    }
    true
}

fn record_last_skin(world: &World, seat: GhostSeatId, kind: SkinKind, folder: &str) -> bool {
    let Some(publisher) = seat_ghost(world, seat).and_then(SeatGhost::memory_publisher) else {
        return false;
    };
    match kind {
        SkinKind::Shell => record_last_shell(publisher, folder),
        SkinKind::Balloon => record_last_balloon(publisher, folder),
    }
    true
}

fn ghost_switch_in_flight(world: &World, seat: GhostSeatId) -> bool {
    switch_in_flight(world, seat).is_some()
}

fn reload_skin_applied(world: &mut World, seat: GhostSeatId, kind: SkinKind, dir: &Path) -> bool {
    if !skin_is_reload(world, seat, kind, dir) {
        return false;
    }
    skin_applied(world, seat);
    true
}

/// 足した窓へ受け手と隠す印を付け、外したスコープの入力の覚えを消す（起動の装着より先に呼ばれても、
/// 窓は起動の閉包が受け手を付け済みなので重ねて付けるだけ）。
fn scope_windows_changed(world: &mut World, seat: GhostSeatId) {
    crate::ghost_session::attach_window_receivers(world, seat);
    areka_input::seat_route::forget_gone_windows(world, seat);
    crate::ghost_swap::windows::sync_seat(world, seat);
}

fn skin_phase_ended(world: &mut World, seat: GhostSeatId, kind: SkinKind, dir: &Path) {
    reload::skin_phase_ended(world, seat, kind, dir)
}

#[cfg(test)]
#[path = "hooks_seat_tests.rs"]
mod seat_tests;

#[cfg(test)]
#[path = "hooks_scope_windows_tests.rs"]
mod scope_windows_tests;
