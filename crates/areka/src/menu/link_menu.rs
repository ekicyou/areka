//! リンクの右クリックで開く、コピーのメニュー。
//!
//! 候補 1 つを 1 項目にして右クリックメニューと同じ表示の道に乗せ、選ばれた項目の全文を
//! クリップボードへ書く。ゴーストへは問い合わせない。コピーする文字列は記録に出さない。

use std::rc::Rc;

use areka_placement::seat::GhostSeatId;
use areka_sakura::cluster::{cluster_count, clusters};
use bevy_ecs::prelude::{Entity, World};
use wintf::ecs::WindowHandle;
use wintf::ecs::drag::snapshot_drag_state;
use wintf::ecs::pointer::PointerState;

use super::plan::{MenuPlan, escape_ampersand};
use super::trigger::{InFlightGuard, MenuOrigin, MenuRequest, ReadyMenu};
use super::{MenuAction, desk, reactor_show};

const LABEL_CLUSTERS: usize = 40;

/// コピーのメニューを、離した点に開く。開いたら真。
pub(super) fn open(
    world: &mut World,
    window: Entity,
    state: &PointerState,
    seat: GhostSeatId,
    scope: u32,
    candidates: Vec<String>,
) -> bool {
    let screen_pos = match place(world, window, state) {
        Ok(screen_pos) => screen_pos,
        Err(reason) => {
            tracing::trace!(
                event = "link_menu_ignored",
                reason,
                "[menu] the copy menu is not opened"
            );
            return false;
        }
    };
    let items = candidates
        .into_iter()
        .map(|text| (item_label(&text), copy_action(text)))
        .collect();
    let guard = InFlightGuard::engage(&desk(world).in_flight);
    let ready = ReadyMenu {
        request: MenuRequest {
            scope,
            seat,
            origin: MenuOrigin::Link,
            screen_pos,
        },
        plan: MenuPlan::from_items(items),
        guard,
    };
    reactor_show::begin(world, ready);
    true
}

/// 離した点の画面座標か、開かない理由。
fn place(
    world: &mut World,
    window: Entity,
    state: &PointerState,
) -> Result<(i32, i32), &'static str> {
    if snapshot_drag_state().is_button_held() {
        return Err("dragging");
    }
    let desk = desk(world);
    if desk.in_flight.get() {
        return Err("menu in flight");
    }
    let to_screen = desk.to_screen;
    let hwnd = world
        .get::<WindowHandle>(window)
        .map(|handle| crate::handle_from_raw(handle.as_raw()))
        .ok_or("no window handle")?;
    to_screen(hwnd, state.client_point.x, state.client_point.y).ok_or("client_to_screen failed")
}

/// 項目の表示名。`&` を先に逃がすと字数がずれるので、切った後に逃がす。
fn item_label(text: &str) -> String {
    let line = text.replace("\r\n", " ").replace(['\r', '\n', '\t'], " ");
    let mut rest = clusters(&line);
    let head: String = rest.by_ref().take(LABEL_CLUSTERS).collect();
    let ellipsis = if rest.next().is_some() { "…" } else { "" };
    format!("コピー: {}{ellipsis}", escape_ampersand(&head))
}

/// 元の全文を書く動作。
fn copy_action(text: String) -> MenuAction {
    Rc::new(move |world, _| {
        let write = desk(world).write_clipboard;
        match write(world, &text) {
            Ok(()) => tracing::info!(
                event = "link_copied",
                chars = cluster_count(&text),
                "[menu] copied the link text to the clipboard"
            ),
            Err(error) => tracing::error!(
                event = "link_copy_failed",
                error = %error,
                hresult = format_args!("{:#010X}", error.code().0),
                "[menu] writing to the clipboard failed"
            ),
        }
    })
}

#[cfg(test)]
#[path = "link_menu_tests.rs"]
mod tests;
