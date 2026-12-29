//! 右クリックメニューの「シェル」枠。
//!
//! メニューを出すたびに今のゴーストのシェルの目録（隠しを除く列挙）を読み、目録の並びのまま子項目に
//! 並べて今のシェル（実行系のマウントの末尾）に印を付ける。1 つだけでも枠は出す。
//! 子を選ぶとフォルダ名で指す出どころ＝メニューの要求を切替の唯一の入口
//! （[`request_skin_switch`]）へ出す。可否はメニューでなく入口が決める。登記は
//! ゴーストを起こすたびに `ghost_session::boot_wired` が `wire_menu` の直後でやり直す。
//! 子の並べ方は「バルーン」枠（`balloon_frame`）と共有する（[`skin_frame`]）。

use std::path::{Path, PathBuf};
use std::rc::Rc;

use areka_ghost::Identity;
use areka_ghost::catalog_roots::same_folder_name;
use areka_ghost::catalog_shells::{ShellTier, shell_tier, shells_for};
use areka_interface::skin::SkinKind;
use bevy_ecs::world::World;

use super::{Frame, ItemBody, MenuContext, MenuItem, captions, icons};
use areka_interface::boot_context::BootContext;
use areka_placement::seat::seat_ghost_name;
use areka_session::ghost_session::GhostSeats;
use areka_session::shell_balloon_switch::{SkinOrigin, SkinRequest, SkinSpec, request_skin_switch};

/// 「シェル」枠の供給関数を登記する。呼び手はゴーストを起こすたびの結線（`wire_menu` の直後）。
pub(crate) fn register(world: &mut World) {
    super::register(world, Frame::Shell, Rc::new(shell_frame_item));
}

/// 「シェル」枠の項目。置き場のゴーストが無ければ選べない見出しだけ。
fn shell_frame_item(world: &World, menu: &MenuContext) -> MenuItem {
    let Some(session) = world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(menu.seat))
    else {
        tracing::trace!(
            event = "menu_shell_frame_no_ghost",
            seat = %menu.seat,
            ghost = seat_ghost_name(world, menu.seat),
            "[menu] 置き場にゴーストが無いので「シェル」枠は選べない見出しだけを出す"
        );
        return skin_frame(Frame::Shell, SkinKind::Shell, Vec::new(), None);
    };
    let Some(ctx) = world.get_resource::<BootContext>() else {
        tracing::trace!(
            event = "menu_shell_frame_no_context",
            seat = %menu.seat,
            ghost = seat_ghost_name(world, menu.seat),
            "[menu] 起動の文脈が無いので「シェル」枠は選べない見出しだけを出す"
        );
        return skin_frame(Frame::Shell, SkinKind::Shell, Vec::new(), None);
    };
    let listed = shells_for(&ctx.roots, session.ghost_dir(), false).listed;
    let is_shared =
        |dir: &Path| shell_tier(&ctx.roots, session.ghost_dir(), dir) == ShellTier::Shared;
    // 同じフォルダ名でも、最上位かどうかが違えば着ていない方のシェルなので印を付けない。
    let current = session.current_shell_folder().filter(|folder| {
        session.current_shell_dir().is_some_and(|worn| {
            listed.iter().any(|entry| {
                same_folder_name(&entry.identity.folder, folder)
                    && is_shared(&entry.dir) == is_shared(worn)
            })
        })
    });
    let shells = listed
        .into_iter()
        .map(|entry| (entry.identity, entry.dir))
        .collect();
    skin_frame(Frame::Shell, SkinKind::Shell, shells, current.as_deref())
}

/// シェル・バルーンの枠の項目を、目録の（素性・フォルダ）の並びから組む。子のラベルは `name`（無ければフォルダ名）で目録の並びのまま、
/// `current` と同じフォルダ名（`same_folder_name`）に印を付ける。子が 0 なら選べない見出し。子を選ぶとフォルダ名で指した
/// 出どころ＝メニューの要求を入口へ出す。
pub(super) fn skin_frame(
    frame: Frame,
    kind: SkinKind,
    entries: Vec<(Identity, PathBuf)>,
    current: Option<&str>,
) -> MenuItem {
    let children: Vec<MenuItem> = entries
        .into_iter()
        .map(|(identity, dir)| {
            let folder = identity.folder;
            MenuItem {
                icon: None,
                label: identity.name.unwrap_or_else(|| folder.clone()),
                caption_resource: None,
                enabled: true,
                checked: Some(current.is_some_and(|c| same_folder_name(c, &folder))),
                body: ItemBody::Choice {
                    thumbnail_dirs: vec![dir],
                    action: Rc::new(move |world: &mut World, menu: &MenuContext| {
                        let verdict = request_skin_switch(
                            world,
                            menu.seat,
                            SkinRequest {
                                kind,
                                target: SkinSpec::Folder(folder.clone()),
                                origin: SkinOrigin::Menu,
                            },
                        );
                        tracing::debug!(
                            event = "menu_skin_selected",
                            seat = %menu.seat,
                            ghost = seat_ghost_name(world, menu.seat),
                            kind = ?kind,
                            folder = %folder,
                            verdict = ?verdict,
                            "[menu] 「シェル」「バルーン」枠の子を選んだ"
                        );
                    }),
                },
            }
        })
        .collect();
    MenuItem {
        label: captions::default_label(frame).to_string(),
        caption_resource: captions::resource_for(frame),
        enabled: !children.is_empty(),
        checked: None,
        icon: Some(icons::of_frame(frame)),
        body: ItemBody::Submenu(children),
    }
}

#[cfg(test)]
#[path = "shell_frame_tests.rs"]
mod tests;
