//! 右クリックメニューの「交代モード」の葉。
//!
//! 入の間だけ印が付き、選ぶとメニューを出した席で入り切りする。

use std::rc::Rc;

use bevy_ecs::world::World;

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use areka_session::ghost_swap;

/// 「交代モード」枠の供給関数を登記する。呼び手はゴーストを起こすたびの結線（`wire_menu` の後）。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::GhostSwap, Rc::new(ghost_swap_item));
}

/// 「交代モード」の葉。
fn ghost_swap_item(world: &World, _menu: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::GhostSwap).to_string(),
        caption_resource: captions::resource_for(Frame::GhostSwap),
        enabled: true,
        checked: Some(ghost_swap::is_on(world)),
        icon: Some(icons::of_frame(Frame::GhostSwap)),
        body: ItemBody::Action(Rc::new(|world: &mut World, menu: &MenuContext| {
            ghost_swap::toggle(world, menu.seat);
        })),
    }
}

#[cfg(test)]
#[path = "ghost_swap_frame_tests.rs"]
mod tests;
