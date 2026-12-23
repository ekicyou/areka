//! 右クリックメニューの「すべて終了」の葉。

use std::rc::Rc;

use bevy_ecs::world::World;

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};

/// 「すべて終了」枠の供給関数を登記する。呼び手はゴーストを起こすたびの結線（`wire_menu` の後）。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::CloseAll, Rc::new(close_all_item));
}

fn close_all_item(_world: &World, _ctx: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::CloseAll).to_string(),
        caption_resource: captions::resource_for(Frame::CloseAll),
        enabled: true,
        checked: None,
        icon: Some(icons::of_frame(Frame::CloseAll)),
        body: ItemBody::Action(Rc::new(|world: &mut World, ctx: &MenuContext| {
            areka_session::seat_closing::request_close_all(world, ctx.seat, ctx.scope)
        })),
    }
}

#[cfg(test)]
#[path = "close_all_frame_tests.rs"]
mod tests;
