//! 右クリックメニューの「他のゴーストを呼ぶ」枠。
//!
//! 子は「ゴースト」枠と同じ一覧（[`ghost_entries`]）で、どこかの席で動いているゴースト（[`seat_running`]）は
//! 印つきで出し、普通のモードの間は灰色にする（交代モードの間は、止まりかけでない隠れているゴーストを選べる）。子を選ぶとメニューを出した席を呼ぶ側に、フォルダ名で指す「手動」の呼び出しを
//! 呼び出しの唯一の入口（[`request_ghost_call`]）へ出す。

use std::rc::Rc;

use areka_kanade::ChangeOrigin;
use bevy_ecs::world::World;

use super::ghost_frame::ghost_entries;
use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use areka_interface::boot_context::BootContext;
use areka_placement::seat::seat_ghost_name;
use areka_session::ghost_call::{CallRequest, request_ghost_call};
use areka_session::ghost_session::seat_running;
use areka_session::ghost_swap;
use areka_session::ghost_switch::GhostSpec;

/// 「他のゴーストを呼ぶ」枠の供給関数を登記する。呼び手は [`super::ghost_frame::register`]。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::CallGhost, Rc::new(call_ghost_frame_item));
}

/// 0 体なら子 0 の選べない見出し、起動の文脈が無ければ選べない見出しだけ。
fn call_ghost_frame_item(world: &World, menu: &MenuContext) -> MenuItem {
    let frame = |enabled, children| MenuItem {
        label: captions::default_label(Frame::CallGhost).to_string(),
        caption_resource: captions::resource_for(Frame::CallGhost),
        enabled,
        checked: None,
        icon: Some(icons::of_frame(Frame::CallGhost)),
        body: ItemBody::Submenu(children),
    };
    let Some(ctx) = world.get_resource::<BootContext>() else {
        tracing::trace!(
            event = "menu_call_ghost_frame_no_context",
            seat = %menu.seat,
            ghost = seat_ghost_name(world, menu.seat),
            "[menu] 起動の文脈が無いので「他のゴーストを呼ぶ」枠は選べない見出しだけを出す"
        );
        return frame(false, Vec::new());
    };
    let children: Vec<MenuItem> = ghost_entries(ctx)
        .into_iter()
        .map(|(folder, label, icon, thumbnail_dirs)| {
            let running = seat_running(world, &folder, None).is_some();
            MenuItem {
                icon,
                label,
                caption_resource: None,
                enabled: ghost_swap::name_candidate(world, &folder, menu.seat, false),
                checked: Some(running),
                body: ItemBody::Choice {
                    thumbnail_dirs,
                    action: Rc::new(move |world: &mut World, menu: &MenuContext| {
                        let verdict = request_ghost_call(
                            world,
                            menu.seat,
                            CallRequest {
                                ghost: GhostSpec::Folder(folder.clone()),
                                raise_event: true,
                                origin: ChangeOrigin::Manual,
                            },
                        );
                        tracing::debug!(
                            event = "menu_call_ghost_selected",
                            seat = %menu.seat,
                            ghost = seat_ghost_name(world, menu.seat),
                            folder = %folder,
                            verdict = ?verdict,
                            "[menu] 「他のゴーストを呼ぶ」枠の子を選んだ"
                        );
                    }),
                },
            }
        })
        .collect();
    frame(!children.is_empty(), children)
}

#[cfg(test)]
#[path = "call_ghost_frame_tests.rs"]
mod tests;
