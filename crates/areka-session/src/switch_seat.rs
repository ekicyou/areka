//! 切り替え・読み直しの受信端と最中の印を席の表に置く手続き（起動から席を据えるまでの預かりと、席の消し方）。

use std::sync::mpsc::Receiver;

use areka_placement::seat::{GhostSeatId, forget_in_seat_map};
use areka_runtime::change_cue::ChangeRequestRaw;
use areka_runtime::reload_args::ScriptReload;
use areka_runtime::reload_cue::{ReloadRx, wire_reload_rx};
use areka_runtime::skin_switch::{SkinRequestRaw, SkinSwitchInFlight};
use bevy_ecs::world::World;

use crate::ghost_switch::{ChangeRx, SwitchInFlight, wire_change_rx};
use crate::reload::ReloadInFlight;
use crate::shell_balloon_switch::{SwitchRx, wire_switch_rx};

/// 起動は席を据えるより先に走るので、起動で作った受信端は席を据えるまでここで預かる。
struct PendingSwitchLines {
    change: Receiver<ChangeRequestRaw>,
    switch: Receiver<SkinRequestRaw>,
    reload: Receiver<ScriptReload>,
}

/// 起動で作った受信端を預ける（前に預けた分は落ちる）。
pub(crate) fn hold_switch_lines(
    world: &mut World,
    change: Receiver<ChangeRequestRaw>,
    switch: Receiver<SkinRequestRaw>,
    reload: Receiver<ScriptReload>,
) {
    world.insert_non_send(PendingSwitchLines {
        change,
        switch,
        reload,
    });
}

/// 預かった受信端をその席の表へ移す（席の前の受信端は置き換わって落ちる・ほかの席には触らない）。
pub(crate) fn bind_pending_switch_lines(world: &mut World, seat: GhostSeatId) {
    let Some(lines) = world.remove_non_send::<PendingSwitchLines>() else {
        return;
    };
    wire_change_rx(world, seat, lines.change);
    wire_switch_rx(world, seat, lines.switch);
    wire_reload_rx(world, seat, lines.reload);
}

/// 席の受信端と最中の印を全部消す（席の消し方として登録する）。
pub(crate) fn forget_switch_seat(world: &mut World, seat: GhostSeatId) {
    forget_in_seat_map::<ChangeRx>(world, seat);
    forget_in_seat_map::<SwitchRx>(world, seat);
    forget_in_seat_map::<ReloadRx>(world, seat);
    forget_in_seat_map::<SwitchInFlight>(world, seat);
    forget_in_seat_map::<SkinSwitchInFlight>(world, seat);
    forget_in_seat_map::<ReloadInFlight>(world, seat);
    crate::switch_copy::forget(world, seat);
}
