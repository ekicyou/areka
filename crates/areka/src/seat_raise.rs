//! 席の見えている窓（キャラクターとバルーン）を集め、1 つの指令で手前へ出す。

use std::ffi::c_void;

use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::prelude::*;
use wintf::ecs::window::{BandOp, WindowBandQueue};
use wintf::ecs::{WindowHandle, WindowHidden};

use crate::bindings::{HWND, IsWindowVisible};

/// 全部の席の見えている窓を、ゴーストどうしの重なりを残したまま手前へ出す（出した枚数を返す）。
pub(crate) fn raise_all(world: &mut World) -> usize {
    raise_all_where(world, os_visible)
}

/// 帯の系は 1 つの指令の中でだけ今の重なりを保つので、席ごとに分けて積まない。
fn raise_all_where(world: &mut World, shown: impl Fn(*mut c_void) -> bool) -> usize {
    let seats: Vec<GhostSeatId> = world
        .get_resource::<GhostSeatIndex>()
        .map_or_else(Vec::new, |index| index.in_boot_order().collect());
    raise_where(world, &seats, shown)
}

/// 1 つの席の見えている窓を手前へ出す（出した枚数を返す）。
pub(crate) fn raise_seat(world: &mut World, seat: GhostSeatId) -> usize {
    raise_where(world, &[seat], os_visible)
}

/// 席の列の見えている窓を `\v` と同じ重なりの変更へ 1 つの指令で渡す（0 枚なら何も積まない）。
pub(crate) fn raise_where(
    world: &mut World,
    seats: &[GhostSeatId],
    shown: impl Fn(*mut c_void) -> bool,
) -> usize {
    let targets = visible_windows(world, seats, shown);
    let count = targets.len();
    if count > 0 {
        world
            .get_resource_or_insert_with(WindowBandQueue::default)
            .push(BandOp::Raise, targets);
    }
    count
}

/// 席の列の全スコープのキャラクターとバルーンのうち、隠されておらず OS 上でも見えている窓。
pub(crate) fn visible_windows(
    world: &World,
    seats: &[GhostSeatId],
    shown: impl Fn(*mut c_void) -> bool,
) -> Vec<Entity> {
    seats
        .iter()
        .filter_map(|&seat| seat_windows(world, seat))
        .flat_map(|windows| {
            windows
                .scopes()
                .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        })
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

pub(crate) fn os_visible(raw: *mut c_void) -> bool {
    // SAFETY: `IsWindowVisible` は任意の HWND 値を受け取れ、無効な窓には偽を返すだけで副作用が無い。
    unsafe { IsWindowVisible(raw as HWND) }.as_bool()
}

#[cfg(test)]
#[path = "seat_raise_tests.rs"]
mod tests;
