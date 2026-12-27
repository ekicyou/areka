//! 右クリックメニューの「バルーン」枠。
//!
//! メニューを出すたびに今のゴースト（席の決めの `ghost.dir`）の中の `balloon/` と根の並びの和で
//! バルーンの目録を読み（ゴーストの中が先・同じフォルダ名の根は隠れる）、
//! その並びのまま子項目に並べて今のバルーン（席の決めの `balloon.folder`）と同じフォルダ名に印を
//! 付ける。1 つだけでも枠は出す。
//! 子を選ぶとフォルダ名で指す出どころ＝メニューの要求を切替の入口へ出す。
//! 子の並べ方と選んだときの動作は「シェル」枠と共有する（[`super::shell_frame::skin_frame`]）。

use std::rc::Rc;

use bevy_ecs::world::World;

use super::shell_frame::skin_frame;
use super::{Frame, MenuContext, MenuItem};
use areka_placement::seat::seat_ghost_name;
use areka_session::boot_config::BootContext;
use areka_session::ghost_session::seat_current;
use areka_session::shell_balloon_switch::SkinKind;

/// 「バルーン」枠の供給関数を登記する。呼び手はゴーストを起こすたびの結線（`wire_menu` の直後）。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::Balloon, Rc::new(balloon_frame_item));
}

/// 「バルーン」枠の項目。起動の文脈か席の決めが無ければ選べない見出しだけ。
fn balloon_frame_item(world: &World, menu: &MenuContext) -> MenuItem {
    let current = seat_current(world, menu.seat);
    let (Some(ctx), Some(current)) = (world.get_resource::<BootContext>(), current) else {
        tracing::trace!(
            event = "menu_balloon_frame_no_context",
            seat = %menu.seat,
            ghost = seat_ghost_name(world, menu.seat),
            "[menu] 起動の文脈か席の決めが無いので「バルーン」枠は選べない見出しだけを出す"
        );
        return skin_frame(Frame::Balloon, SkinKind::Balloon, Vec::new(), None);
    };
    let balloons = areka_ghost::catalog_roots::balloons_for(&ctx.roots, &current.ghost.dir)
        .listed
        .into_iter()
        .map(|entry| (entry.identity, entry.dir))
        .collect();
    skin_frame(
        Frame::Balloon,
        SkinKind::Balloon,
        balloons,
        current.balloon.folder.as_deref(),
    )
}

#[cfg(test)]
#[path = "balloon_frame_tests.rs"]
mod tests;
