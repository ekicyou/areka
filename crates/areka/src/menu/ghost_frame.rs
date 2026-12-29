//! 右クリックメニューの「ゴースト」枠。
//!
//! メニューを出すたびに起動の文脈の根の並びの和（隠れを除きフォルダ名のバイト順）を読み、その並びのままゴーストを子項目に並べて
//! 今のゴーストと同じフォルダ名（`same_folder_name`）に印を付ける。子を選ぶとフォルダ名で指す「手動」の切替要求を
//! 切替の唯一の入口（[`request_ghost_switch`]）へ出す。登記はゴーストを起こすたびに
//! `ghost_session::boot_wired` が `wire_menu` の直後でやり直す。

use std::path::PathBuf;
use std::rc::Rc;

use areka_ghost::catalog::ghost_thumbnail_dirs;
use areka_ghost::catalog_roots::same_folder_name;
use areka_kanade::ChangeOrigin;
use areka_reactor::{MenuIcon, MenuPicture};
use bevy_ecs::world::World;

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use areka_interface::boot_context::BootContext;
use areka_placement::seat::seat_ghost_name;
use areka_session::ghost_session::seat_current;
use areka_session::ghost_switch::{GhostSpec, SwitchRequest, request_ghost_switch};

/// 「ゴースト」枠と「他のゴーストを呼ぶ」枠の供給関数を登記する。呼び手はゴーストを起こすたびの結線（`wire_menu` の直後）。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::Ghost, Rc::new(ghost_frame_item));
    super::call_ghost_frame::register(world);
}

/// ゴーストの一覧の（フォルダ名, ラベル, 絵, サムネイルを探すフォルダ）。並びは根の並びの和で、ラベルは `name`（無ければフォルダ名）。
/// 絵は descript の `icon` の在るゴーストだけに付く。
pub(super) fn ghost_entries(
    ctx: &BootContext,
) -> Vec<(String, String, Option<MenuIcon>, Vec<PathBuf>)> {
    areka_ghost::catalog_roots::list_ghosts(&ctx.roots)
        .into_iter()
        .map(|entry| {
            let folder = entry.identity.folder;
            let label = entry.identity.name.unwrap_or_else(|| folder.clone());
            let thumbnail_dirs = ghost_thumbnail_dirs(&entry.dir);
            let icon = entry.icon.map(|file| {
                MenuIcon::Picture(MenuPicture {
                    dir: entry.dir,
                    file,
                })
            });
            (folder, label, icon, thumbnail_dirs)
        })
        .collect()
}

/// 「ゴースト」枠の項目。子のラベルは `descript.txt` の `name`（無ければフォルダ名）で、
/// `sakura.name` は読まない。0 体なら子 0 の選べない見出し、起動の文脈が無ければ選べない見出しだけ。
fn ghost_frame_item(world: &World, menu: &MenuContext) -> MenuItem {
    let frame = |enabled, children| MenuItem {
        label: captions::default_label(Frame::Ghost).to_string(),
        caption_resource: captions::resource_for(Frame::Ghost),
        enabled,
        checked: None,
        icon: Some(icons::of_frame(Frame::Ghost)),
        body: ItemBody::Submenu(children),
    };
    let Some(ctx) = world.get_resource::<BootContext>() else {
        tracing::trace!(
            event = "menu_ghost_frame_no_context",
            seat = %menu.seat,
            ghost = seat_ghost_name(world, menu.seat),
            "[menu] 起動の文脈が無いので「ゴースト」枠は選べない見出しだけを出す"
        );
        return frame(false, Vec::new());
    };
    let current = seat_current(world, menu.seat).and_then(|c| c.ghost.folder.as_deref());
    let children: Vec<MenuItem> = ghost_entries(ctx)
        .into_iter()
        .map(|(folder, label, icon, thumbnail_dirs)| MenuItem {
            icon,
            label,
            caption_resource: None,
            enabled: true,
            checked: Some(current.is_some_and(|c| same_folder_name(c, &folder))),
            body: ItemBody::Choice {
                thumbnail_dirs,
                action: Rc::new(move |world: &mut World, menu: &MenuContext| {
                    let verdict = request_ghost_switch(
                        world,
                        menu.seat,
                        SwitchRequest {
                            ghost: GhostSpec::Folder(folder.clone()),
                            raise_event: true,
                            origin: ChangeOrigin::Manual,
                            boot_event: None,
                        },
                    );
                    tracing::debug!(
                        event = "menu_ghost_selected",
                        seat = %menu.seat,
                        ghost = seat_ghost_name(world, menu.seat),
                        folder = %folder,
                        verdict = ?verdict,
                        "[menu] 「ゴースト」枠の子を選んだ"
                    );
                }),
            },
        })
        .collect();
    frame(!children.is_empty(), children)
}

#[cfg(test)]
#[path = "ghost_frame_tests.rs"]
pub(super) mod tests;
