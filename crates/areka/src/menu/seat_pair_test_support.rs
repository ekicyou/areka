//! 2 体の World の席ごとに、メニューの偽の結線を据えるテストの支え。

use std::sync::mpsc::{self, Receiver};

use areka_kanade::KanadeMsg;
use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;

use super::{
    balloon_frame, bind_pending_menu, close_all_frame, ghost_frame, reset_balloon_pos_frame,
    reset_pos_frame, shell_frame, wire_menu,
};

/// 本番と同じ結線の口で席のメニューの結線を作って枠を登記し、席の表へ移して照会の受け端を返す。
pub(crate) fn put_fake_menu_for_test(world: &mut World, seat: GhostSeatId) -> Receiver<KanadeMsg> {
    let (tx, rx) = mpsc::channel();
    wire_menu(world, tx);
    ghost_frame::register(world);
    shell_frame::register(world);
    balloon_frame::register(world);
    reset_pos_frame::register(world);
    reset_balloon_pos_frame::register(world);
    close_all_frame::register(world);
    bind_pending_menu(world, seat);
    rx
}
