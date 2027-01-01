//! 右クリックメニューの「スタートメニューに登録」の葉。

use std::rc::Rc;

use bevy_ecs::world::World;

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use crate::start_menu::{LinkState, StartMenuLink};

/// 「スタートメニューに登録」枠の供給関数を登記する。MSIX 版は Windows が載せるので登記しない。
pub(crate) fn register(world: &mut World, is_msix: bool) {
    if !is_msix {
        super::register(world, Frame::StartMenu, Rc::new(start_menu_item));
    }
}

/// 「スタートメニューに登録」の葉。印はメニューを出すたびにショートカットを読んで決める。
fn start_menu_item(world: &World, _ctx: &MenuContext) -> MenuItem {
    let link = world.get_resource::<StartMenuLink>().cloned();
    let registered = link.as_ref().is_some_and(is_registered);
    MenuItem {
        label: captions::default_label(Frame::StartMenu).to_string(),
        caption_resource: captions::resource_for(Frame::StartMenu),
        enabled: link.is_some() && !areka_session::readonly::of(world),
        checked: Some(registered),
        icon: Some(icons::of_frame(Frame::StartMenu)),
        body: ItemBody::Action(Rc::new(move |_: &mut World, _: &MenuContext| {
            if let Some(link) = &link {
                choose(link, registered);
            }
        })),
    }
}

fn is_registered(link: &StartMenuLink) -> bool {
    match link.state() {
        Ok(state) => state == LinkState::Ours,
        Err(e) => {
            tracing::warn!(
                event = "start_menu_unreadable",
                path = %link.path().display(),
                error = %e,
                "[start_menu] ショートカットを読めない"
            );
            false
        }
    }
}

/// 登録か解除を行い、結果を 1 件だけ記録する。
fn choose(link: &StartMenuLink, was_checked: bool) {
    match link.choose(was_checked) {
        Ok(change) => tracing::info!(
            event = "start_menu_changed",
            change = ?change,
            path = %link.path().display(),
            "[start_menu] スタートメニューの登録を切り替えた"
        ),
        Err(e) => tracing::error!(
            event = "start_menu_failed",
            operation = if was_checked { "unregister" } else { "register" },
            path = %link.path().display(),
            error = %e,
            "[start_menu] スタートメニューの登録を切り替えられない"
        ),
    }
}

#[cfg(test)]
#[path = "start_menu_frame_tests.rs"]
mod tests;
