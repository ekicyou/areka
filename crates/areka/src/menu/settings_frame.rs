//! 右クリックメニューの「設定…」の葉。

use std::rc::Rc;

use bevy_ecs::world::World;

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use crate::settings;

/// 「設定…」の供給関数。スコープを見ない。
pub(crate) fn settings_item(_world: &World, _ctx: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::Settings).to_string(),
        caption_resource: captions::resource_for(Frame::Settings),
        enabled: true,
        checked: None,
        icon: Some(icons::of_frame(Frame::Settings)),
        body: ItemBody::Action(Rc::new(|world: &mut World, ctx: &MenuContext| {
            settings::open_from_menu(world, ctx.seat)
        })),
    }
}

#[cfg(test)]
#[path = "settings_frame_tests.rs"]
mod tests;
