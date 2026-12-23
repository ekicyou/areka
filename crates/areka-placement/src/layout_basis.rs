//! 標準の位置を解く拡大率と大きさを、窓の状態と同じ時点にそろえる控えと、その読み口。
//!
//! 窓の `DPI` はメッセージの処理が先に書き、窓の大きさと追従の値は拡大率の相が後から書く。
//! その間に `DPI` をそのまま読むと、違う時点の値を混ぜて標準の位置を解くことになる。

use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;
use tracing::debug;
use wintf::ecs::{DPI, SizeI, WindowPos};

use super::dpi_sync::DpiSyncHold;
use super::spawn::GhostWindows;

/// 窓の大きさと追従の値に反映し終えた拡大率（ゴーストの窓ごと）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledDpi(DPI);

/// 拡大率の相で決まったが、まだ窓に届いていない大きさ（ゴーストの窓ごと）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LateExtent {
    size: SizeI,
}

/// 標準の位置を解く拡大率。反映ずみの拡大率の控えが無ければ窓の `DPI`。
pub(crate) fn layout_dpi(world: &World, window: Entity) -> Option<DPI> {
    world
        .get::<SettledDpi>(window)
        .map(|settled| settled.0)
        .or_else(|| world.get::<DPI>(window).copied())
}

/// 標準の位置を解く大きさ。後から届く大きさの控えが無ければ窓の今の大きさ。
pub fn layout_size(world: &World, window: Entity) -> Option<SizeI> {
    world
        .get::<LateExtent>(window)
        .map(|late| late.size)
        .or_else(|| window_size(world, window))
}

/// 窓の今の `DPI` を反映ずみの拡大率として控える。
pub fn note_settled_dpi(world: &mut World, window: Entity) {
    let Some(dpi) = world.get::<DPI>(window).copied() else {
        debug!(
            event = "settled_dpi_unnoted",
            entity = ?window,
            "窓に DPI が無いので反映ずみの拡大率を控えない"
        );
        return;
    };
    world.entity_mut(window).insert(SettledDpi(dpi));
}

/// これから届く大きさ `drawn` が窓の今の大きさと違えば控え、同じか `None` なら控えを外す。
pub fn note_late_extent(world: &mut World, window: Entity, drawn: Option<SizeI>) {
    let late = drawn.filter(|size| window_size(world, window) != Some(*size));
    let Ok(mut entity) = world.get_entity_mut(window) else {
        debug!(
            event = "late_extent_unnoted",
            entity = ?window,
            "窓が無いので後から届く大きさを控えない"
        );
        return;
    };
    match late {
        Some(size) => {
            entity.insert(LateExtent { size });
        }
        None => {
            entity.remove::<LateExtent>();
        }
    }
}

/// スコープのどちらかの窓に整合待ちの札があるか、`DPI` が反映ずみの拡大率と違えば真。
///
/// 札も反映ずみの拡大率も無い窓は、拡大率の相をまだ通っていないだけなので待っていないとする。
pub fn scope_waits(world: &World, windows: &GhostWindows, scope: usize) -> bool {
    [windows.char_window(scope), windows.balloon_window(scope)]
        .into_iter()
        .flatten()
        .any(|window| {
            world.get::<DpiSyncHold>(window).is_some()
                || world
                    .get::<SettledDpi>(window)
                    .zip(world.get::<DPI>(window))
                    .is_some_and(|(settled, dpi)| settled.0 != *dpi)
        })
}

fn window_size(world: &World, window: Entity) -> Option<SizeI> {
    world.get::<WindowPos>(window)?.size
}

#[cfg(test)]
#[path = "layout_basis_tests.rs"]
mod tests;
