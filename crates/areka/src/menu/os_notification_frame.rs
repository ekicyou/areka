//! 右クリックメニューの「通知を受け取る」の葉。

use std::rc::Rc;

use bevy_ecs::world::World;

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use crate::os_notification;

/// 「通知を受け取る」枠の供給関数を登記する。呼び手はゴーストを起こすたびの結線（`wire_menu` の後）。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::OsNotification, Rc::new(os_notification_item));
}

/// 「通知を受け取る」の葉。印は Windows の許可でなく選択を表す。
fn os_notification_item(world: &World, _ctx: &MenuContext) -> MenuItem {
    MenuItem {
        label: captions::default_label(Frame::OsNotification).to_string(),
        caption_resource: captions::resource_for(Frame::OsNotification),
        enabled: true,
        checked: Some(os_notification::is_on(world)),
        icon: Some(icons::of_frame(Frame::OsNotification)),
        body: ItemBody::Action(Rc::new(|world: &mut World, _: &MenuContext| {
            os_notification::toggle(world);
        })),
    }
}

#[cfg(test)]
#[path = "os_notification_frame_tests.rs"]
mod tests;
