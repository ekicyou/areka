//! 2 体の World の席ごとに、切り替え・読み直しの偽の受信端を据えるテストの支え。

use std::sync::mpsc::{self, Sender};

use areka_placement::seat::GhostSeatId;
use areka_runtime::call_cue::CallRequestRaw;
use areka_runtime::change_cue::ChangeRequestRaw;
use areka_runtime::reload_args::ScriptReload;
use areka_runtime::skin_switch::SkinRequestRaw;
use bevy_ecs::world::World;

/// 席の偽の受信端へ送る口（台本の受け口が送るのと同じ口）。
pub struct FakeSwitchLines {
    pub change: Sender<ChangeRequestRaw>,
    pub skin: Sender<SkinRequestRaw>,
    pub reload: Sender<ScriptReload>,
    pub call: Sender<CallRequestRaw>,
}

/// 本番と同じ預かりと席への移しで、席に切り替え・読み直しの受信端を据え、送り口を返す。
pub fn put_fake_switch_lines_for_test(world: &mut World, seat: GhostSeatId) -> FakeSwitchLines {
    let (change, change_rx) = mpsc::channel();
    let (skin, skin_rx) = mpsc::channel();
    let (reload, reload_rx) = mpsc::channel();
    let (call, call_rx) = mpsc::channel();
    crate::switch_seat::hold_switch_lines(world, change_rx, skin_rx, reload_rx, call_rx);
    crate::switch_seat::bind_pending_switch_lines(world, seat);
    FakeSwitchLines {
        change,
        skin,
        reload,
        call,
    }
}

#[cfg(test)]
#[path = "ghost_seats_pair_switch_tests.rs"]
mod tests;
