//! メニューで指している行のサムネイル（絵の窓の出し入れ）。

mod film;
mod load;
mod place;
mod window;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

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
    /// 今の世代。読む仕事は、始めたときの世代と違えば途中でやめる。
    generation: Arc<AtomicU64>,
    /// 読む仕事が走っているか（同時に 1 つだけ）。
    loading: bool,
    /// 届いた結果と、その仕事を始めたときの世代。
    arrived: Option<(u64, load::Report)>,
}

fn key(pointed: &Option<(u64, PointedRow)>) -> Option<(u64, ItemId)> {
    pointed.as_ref().map(|(menu, row)| (*menu, row.id))
}

/// 毎刻みの系（`Input` 段・メニューの結果を読む系の後）。指している行に合わせて絵の窓を出し入れし、行が動けば窓も動かす。
pub(super) fn follow(world: &mut World) {
    let now = reactor_show::pointed_row(world);
    let mut desk = world.get_resource_or_init::<ThumbnailDesk>();
    if desk.pointed == now {
        return;
    }
    let same_row = key(&desk.pointed) == key(&now);
    desk.pointed.clone_from(&now);
    let mut shown = desk.shown.take();
    let position = now.as_ref().and_then(|(_, row)| beside_stage(row));
    debug!(
        event = "menu_thumbnail_pointed",
        menu = now.as_ref().map(|(menu, _)| menu),
        item = now.as_ref().map(|(_, row)| row.id.0),
        row = ?now.as_ref().map(|(_, row)| row.row),
        stages = ?now.as_ref().map(|(_, row)| &row.stages),
        same_row,
        ?position,
        "[thumbnail::follow] pointed menu row changed"
    );
    if let Some(old) = shown.take_if(|_| !same_row || position.is_none()) {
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
    if let (Some((_, row)), Some(position)) = (&now, position) {
        match &shown {
            Some(window) => {
                window.move_to(world, position);
                debug!(
                    event = "menu_thumbnail_moved",
                    item = row.id.0,
                    entity = ?window.window,
                    ?position,
                    "[thumbnail::follow] thumbnail window moved with its row"
                );
            }
            None => shown = show_fixed(world, row, position),
        }
    }
    world.resource_mut::<ThumbnailDesk>().shown = shown;
}

/// 行の在る段の右端で、上端が行にそろう点。行がどの段にも見えていなければ `None`。
fn beside_stage(pointed: &PointedRow) -> Option<Point> {
    let ScreenRect {
        left,
        top,
        right,
        bottom,
    } = pointed.row;
    let (x, y) = (left.midpoint(right), top.midpoint(bottom));
    pointed
        .stages
        .iter()
        .find(|s| (s.left..s.right).contains(&x) && (s.top..s.bottom).contains(&y))
        .map(|stage| Point::new(stage.right, top))
}

/// 固定の絵（不透明の枠と半透明の塗り）を `position` に出す。大きさと色は項目の番号の偶奇で替える。
fn show_fixed(world: &mut World, pointed: &PointedRow, position: Point) -> Option<ThumbnailWindow> {
    const FRAME: i32 = 8;
    let Some(wic) = world.get_resource::<WicCore>() else {
        warn!(
            event = "menu_thumbnail_unavailable",
            item = pointed.id.0,
            "[thumbnail::show_fixed] no thumbnail: WicCore is not in the world"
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

/// 読む仕事が走っていなければ、今の世代で `dirs` を探して読む仕事を始める。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "指している行の絵を読み始めるまで本番から呼ばない")
)]
fn start_if_idle(world: &mut World, dirs: Vec<PathBuf>) {
    let desk = world.get_resource_or_init::<ThumbnailDesk>();
    if desk.loading {
        return;
    }
    let latest = Arc::clone(&desk.generation);
    let generation = latest.load(Ordering::Relaxed);
    let started = load::start(world, dirs, generation, latest);
    world.resource_mut::<ThumbnailDesk>().loading = started;
}

/// 読む仕事の結果を受け取る。
fn arrive(world: &mut World, generation: u64, report: load::Report) {
    let mut desk = world.get_resource_or_init::<ThumbnailDesk>();
    desk.loading = false;
    desk.arrived = Some((generation, report));
}

#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
