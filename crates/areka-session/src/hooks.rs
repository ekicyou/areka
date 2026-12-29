//! 本体の口の束の中身と据え付け。
//!
//! 各関数は `areka-runtime` が口（`SessionHooks`）から引く本体の読み書き。記録は持たない（記録は
//! `areka-runtime` の呼び手に残る）。

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use areka_interface::reload_in_flight::{skin_applied, skin_is_reload};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_kanade::KanadeMsg;
use areka_placement::seat::GhostSeatId;
use areka_seriko::SerikoSink;
use bevy_ecs::world::World;

use crate::boot_resolve::{record_last_balloon, record_last_shell};
use crate::ghost_session::{GhostSeats, GhostSession, seat_current, seat_current_mut};
use crate::ghost_switch::switch_in_flight;
use crate::reload;
use crate::shell_memory;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_runtime::session_hooks::SessionHooks;

const HOOKS: SessionHooks = SessionHooks {
    kanade: kanade_of,
    seriko_sink: seriko_sink_of,
    ghost_ref_name,
    ghost_folder,
    set_shell_dir,
    set_current_balloon,
    record_last_skin,
    ghost_switch_in_flight,
    reload_skin_applied,
    skin_phase_ended,
    scope_windows_changed,
    events_withheld: crate::ghost_swap::withholds_events,
    seat_leaving: crate::seat_closing::seat_leaving,
    menu_open: areka_input::hold::is_held,
};

/// 口を World へ据える（`ghost_session::register_systems` の先頭から・何度呼んでも同じ）。
pub fn install(world: &mut World) {
    world.insert_resource(HOOKS);
}

/// 席のゴースト（無ければ `None`）。
pub(super) fn session_of(world: &World, seat: GhostSeatId) -> Option<&GhostSession> {
    world.get_non_send::<GhostSeats>()?.get(seat)
}

fn kanade_of(world: &World, seat: GhostSeatId) -> Option<&Sender<KanadeMsg>> {
    session_of(world, seat)?.kanade()
}

fn seriko_sink_of(world: &World, seat: GhostSeatId) -> Option<&SerikoSink> {
    session_of(world, seat)?.seriko_sink()
}

/// Reference のゴーストの名前（`descript.txt` の `name`、無ければフォルダ名・ゴーストが無ければ空）。
fn ghost_ref_name(world: &World, seat: GhostSeatId) -> String {
    session_of(world, seat).map_or_else(String::new, |s| {
        s.ghost_name().unwrap_or_else(|| {
            s.ghost_dir()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
    })
}

fn ghost_folder(world: &World, seat: GhostSeatId) -> Option<String> {
    seat_current(world, seat)?.ghost.folder.clone()
}

fn set_shell_dir(world: &mut World, seat: GhostSeatId, dir: PathBuf) -> bool {
    // 実行系が無ければ使い始めないので、置き場を決めず記録も残さない。
    let Some(memory_root) = session_of(world, seat)
        .filter(|s| s.runtime().is_some())
        .map(|s| shell_memory::layer_root(world, s.ghost_dir(), &dir))
    else {
        return false;
    };
    world
        .get_non_send_mut::<GhostSeats>()
        .is_some_and(|mut seats| {
            seats
                .get_mut(seat)
                .is_some_and(|s| s.set_shell_dir(dir, memory_root))
        })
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
    if let Some(session) = session_of(world, seat) {
        session.set_balloon_dir(&target.dir);
    }
    true
}

fn record_last_skin(world: &World, seat: GhostSeatId, kind: SkinKind, folder: &str) -> bool {
    let Some(publisher) = session_of(world, seat).and_then(GhostSession::memory_publisher) else {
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
