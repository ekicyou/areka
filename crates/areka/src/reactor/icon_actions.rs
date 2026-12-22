//! 通知領域のアイコンから届いた知らせの振り分け（左クリック・閉鎖要求・土台の終わりの記録）。

use std::ffi::c_void;
use std::time::Instant;

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use areka_reactor::{FoundationState, HiddenWindow, IconId, Notice};
use areka_session::app_exit::{FirstExit, on_taskbar_close};
use bevy_ecs::prelude::*;
use wintf::ecs::window::{BandOp, WindowBandQueue};
use wintf::ecs::{WindowHandle, WindowHidden};

use super::desk::ReactorDesk;
use crate::bindings::{HWND, IsWindowVisible};
use crate::menu::reactor_show::release_foreground;
use crate::menu::tray_open::open_from_tray;

/// 土台が受け取った知らせを、届いた順にこの刻みの中で行う系（メニューの結果を読む系の後）。
pub(crate) fn run(world: &mut World, mut was_usable: Local<bool>) {
    let Some(mut desk) = world.get_non_send_mut::<ReactorDesk>() else {
        return;
    };
    let foundation = desk.foundation();
    let state = foundation.state();
    let notices = foundation.take_notices();
    watch_foundation(world, &mut was_usable, &state);
    if state == FoundationState::Stopped {
        for notice in notices {
            tracing::debug!(
                event = "reactor_notice_discarded",
                notice = ?notice,
                "[icon_actions] a notice arrived after the stop"
            );
        }
        return;
    }
    let now = Instant::now();
    for notice in notices {
        dispatch(world, notice, now);
    }
}

pub(crate) fn dispatch(world: &mut World, notice: Notice, now: Instant) {
    match notice {
        Notice::IconActivated { id } => match seat_of(world, id) {
            Some(seat) if raise_seat_windows(world, seat) => clicked(world, seat, "raise"),
            Some(_) => {}
            None => gone(id, "raise"),
        },
        Notice::IconMenu { id, at } => match seat_of(world, id) {
            Some(seat) if open_from_tray(world, seat, at, now) => clicked(world, seat, "menu"),
            Some(_) => {}
            None => {
                gone(id, "menu");
                release_foreground(world);
            }
        },
        Notice::CloseRequested { window } => {
            tracing::info!(
                event = "reactor_close_requested",
                window = match window {
                    HiddenWindow::Host => "host",
                    HiddenWindow::IconReceiver => "icon_receiver",
                },
                "[icon_actions] close requested on a hidden window"
            );
            on_taskbar_close(world, Entity::PLACEHOLDER);
        }
        Notice::Settings(notice) => crate::settings::on_notice(world, notice),
        Notice::LinkPressed { url } => tracing::debug!(
            event = "reactor_link_pressed",
            url,
            "[icon_actions] a link was pressed"
        ),
    }
}

/// 土台が使えるから使えないへ移った刻みに、消えたアイコンの数を 1 回だけ残す。
fn watch_foundation(world: &World, was_usable: &mut bool, state: &FoundationState) {
    if *was_usable && let FoundationState::Unavailable(reason) = state {
        let icons = if world.contains_resource::<FirstExit>() {
            0
        } else {
            world
                .get_resource::<GhostSeatIndex>()
                .map_or(0, |index| index.in_boot_order().count())
        };
        tracing::error!(
            event = "tray_icons_lost",
            icons,
            reason = ?reason,
            "[icon_actions] the reactor ended while running; tray icons are gone"
        );
    }
    *was_usable = *state == FoundationState::Usable;
}

/// アイコンの番号は席の番号なので、今ある席の一覧から同じ番号を探す。
fn seat_of(world: &World, id: IconId) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .find(|seat| seat.get() == id.0)
}

fn clicked(world: &World, seat: GhostSeatId, action: &'static str) {
    tracing::info!(
        event = "tray_icon_click",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        action,
        "[icon_actions] tray icon clicked"
    );
}

fn gone(id: IconId, action: &'static str) {
    tracing::info!(
        event = "tray_icon_click_ignored",
        seat = id.0,
        action,
        reason = "ghost_gone",
        "[icon_actions] tray icon click for a ghost that is gone"
    );
}

/// 左クリック: その席の見えている窓を `\v` と同じ重なりの変更へ渡す（0 枚なら記録だけ）。
pub(crate) fn raise_seat_windows(world: &mut World, seat: GhostSeatId) -> bool {
    raise_where(world, seat, os_visible)
}

fn raise_where(world: &mut World, seat: GhostSeatId, shown: impl Fn(*mut c_void) -> bool) -> bool {
    let targets = visible_windows(world, seat, shown);
    if targets.is_empty() {
        tracing::info!(
            event = "tray_icon_click_ignored",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            action = "raise",
            reason = "no_visible_window",
            "[icon_actions] tray icon left-click ignored"
        );
        return false;
    }
    world
        .get_resource_or_insert_with(WindowBandQueue::default)
        .push(BandOp::Raise, targets);
    true
}

/// 席の全スコープのキャラクターとバルーンのうち、隠されておらず OS 上でも見えている窓。
fn visible_windows(
    world: &World,
    seat: GhostSeatId,
    shown: impl Fn(*mut c_void) -> bool,
) -> Vec<Entity> {
    let Some(windows) = seat_windows(world, seat) else {
        return Vec::new();
    };
    windows
        .scopes()
        .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        .flatten()
        .filter(|&window| {
            world.get_entity(window).is_ok_and(|entity| {
                !entity.contains::<WindowHidden>()
                    && entity
                        .get::<WindowHandle>()
                        .is_some_and(|handle| shown(handle.as_raw()))
            })
        })
        .collect()
}

fn os_visible(raw: *mut c_void) -> bool {
    // SAFETY: `IsWindowVisible` は任意の HWND 値を受け取れ、無効な窓には偽を返すだけで副作用が無い。
    unsafe { IsWindowVisible(raw as HWND) }.as_bool()
}

#[cfg(test)]
#[path = "icon_actions_tests.rs"]
mod tests;
