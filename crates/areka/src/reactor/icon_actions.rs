//! 通知領域のアイコンから届いた知らせの振り分け（左クリック・閉鎖要求・土台の終わりの記録）。

use std::ffi::c_void;

use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::prelude::*;
use wintf::ecs::window::{BandOp, WindowBandQueue};
use wintf::ecs::{WindowHandle, WindowHidden};

use crate::bindings::{HWND, IsWindowVisible};

/// 左クリック: その席の見えている窓を `\v` と同じ重なりの変更へ渡す（0 枚なら記録だけ）。
#[cfg_attr(not(test), expect(dead_code))]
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
