//! メニューで指している行のサムネイル（絵の窓の出し入れ）。

mod window;

use areka_reactor::{ItemId, PointedRow, ScreenRect};
use bevy_ecs::prelude::*;
use tracing::{debug, warn};
use wintf::ecs::{BitmapSourceResource, Point, SizeI, WicCore, WindowPos};

use super::reactor_show;
use window::ThumbnailWindow;

/// サムネイルの机（指している行と、出している窓）。
#[derive(Resource, Default)]
struct ThumbnailDesk {
    /// メニューの通し番号と、最後に見た行。
    pointed: Option<(u64, PointedRow)>,
    shown: Option<ThumbnailWindow>,
}

fn key(pointed: &Option<(u64, PointedRow)>) -> Option<(u64, ItemId)> {
    pointed.as_ref().map(|(menu, row)| (*menu, row.id))
}

/// 毎刻みの系（`Input` 段・メニューの結果を読む系の後）。指している行に合わせて絵の窓を出し入れする。
pub(super) fn follow(world: &mut World) {
    let now = reactor_show::pointed_row(world);
    let mut desk = world.get_resource_or_init::<ThumbnailDesk>();
    if desk.pointed == now {
        return;
    }
    let same_row = key(&desk.pointed) == key(&now);
    desk.pointed.clone_from(&now);
    let old = if same_row { None } else { desk.shown.take() };
    debug!(
        event = "menu_thumbnail_pointed",
        menu = now.as_ref().map(|(menu, _)| menu),
        item = now.as_ref().map(|(_, row)| row.id.0),
        row = ?now.as_ref().map(|(_, row)| row.row),
        stages = ?now.as_ref().map(|(_, row)| &row.stages),
        "[thumbnail::follow] pointed menu row changed"
    );
    if same_row {
        return;
    }
    if let Some(old) = old {
        let pos = world.get::<WindowPos>(old.window);
        debug!(
            event = "menu_thumbnail_hidden",
            entity = ?old.window,
            position = ?pos.and_then(|pos| pos.position),
            size = ?pos.and_then(|pos| pos.size),
            "[thumbnail::follow] thumbnail window despawned"
        );
        old.despawn(world);
    }
    if let Some((_, row)) = now {
        let shown = show_fixed(world, &row);
        world.resource_mut::<ThumbnailDesk>().shown = shown;
    }
}

/// 固定の絵（不透明の枠と半透明の塗り）を、行の在る段の右に出す。大きさと色は項目の番号の偶奇で替える。
fn show_fixed(world: &mut World, pointed: &PointedRow) -> Option<ThumbnailWindow> {
    const FRAME: i32 = 8;
    let ScreenRect {
        left,
        top,
        right,
        bottom,
    } = pointed.row;
    let (x, y) = (left.midpoint(right), top.midpoint(bottom));
    let stage = pointed
        .stages
        .iter()
        .find(|s| (s.left..s.right).contains(&x) && (s.top..s.bottom).contains(&y));
    let wic = world.get_resource::<WicCore>();
    let (Some(stage), Some(wic)) = (stage, wic) else {
        warn!(
            event = "menu_thumbnail_unavailable",
            item = pointed.id.0,
            has_stage = stage.is_some(),
            has_wic = wic.is_some(),
            "[thumbnail::show_fixed] no thumbnail for the pointed row"
        );
        return None;
    };
    // 画素は乗算済みの BGRA。
    let (size, frame, fill) = if pointed.id.0.is_multiple_of(2) {
        (SizeI::new(240, 160), [0, 128, 255, 255], [0, 64, 128, 128])
    } else {
        (SizeI::new(140, 220), [255, 128, 0, 255], [128, 64, 0, 128])
    };
    let inside = |at: i32, length: i32| (FRAME..length - FRAME).contains(&at);
    let pixels: Vec<u8> = (0..size.height)
        .flat_map(|y| (0..size.width).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            if inside(x, size.width) && inside(y, size.height) {
                fill
            } else {
                frame
            }
        })
        .collect();
    let (width, height) = (size.width as u32, size.height as u32);
    let picture = match BitmapSourceResource::from_pbgra(wic, width, height, width * 4, &pixels) {
        Ok(picture) => picture,
        Err(e) => {
            warn!(
                event = "menu_thumbnail_unavailable",
                item = pointed.id.0,
                error = %e,
                "[thumbnail::show_fixed] could not make the picture"
            );
            return None;
        }
    };
    let position = Point::new(stage.right, top);
    let shown = ThumbnailWindow::spawn(world, position, size, &picture);
    debug!(
        event = "menu_thumbnail_shown",
        item = pointed.id.0,
        entity = ?shown.window,
        ?position,
        ?size,
        "[thumbnail::show_fixed] thumbnail window spawned"
    );
    Some(shown)
}

#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
