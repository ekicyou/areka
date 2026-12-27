//! メニューで指している行のサムネイル（絵の窓の出し入れ）。

mod film;
mod load;
mod place;
mod window;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use areka_reactor::{PointedRow, ScreenRect};
use bevy_ecs::prelude::*;
use dola::TimePoint;
use tracing::{debug, field};
use wintf::ecs::{Monitor, Point, RectI, SizeI};

use super::reactor_show;
use place::{Screen, place};
use window::ThumbnailWindow;

/// サムネイルの机（指している行と、その行の絵と、出している窓）。
#[derive(Resource, Default)]
struct ThumbnailDesk {
    /// メニューの通し番号と、最後に見た行。
    pointed: Option<(u64, PointedRow)>,
    /// 今の行を指し始めた時刻。
    pointed_at: Option<TimePoint>,
    /// 今の世代。読む仕事は、始めたときの世代と違えば途中でやめる。
    generation: Arc<AtomicU64>,
    /// 読む仕事が走っているか（同時に 1 つだけ）。
    loading: bool,
    /// 今の行の仕事の結果。行がスクロールで隠れて窓が無い間も持つ。
    arrived: Option<load::Report>,
    /// 出している窓と、置いた矩形。
    shown: Option<(ThumbnailWindow, RectI)>,
}

/// 行を見分ける鍵。項目の番号はメニューごとに同じ数から始まるので、メニューの通し番号も持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PointKey {
    menu: u64,
    item: u32,
}

fn key(pointed: &Option<(u64, PointedRow)>) -> Option<PointKey> {
    pointed.as_ref().map(|(menu, row)| PointKey {
        menu: *menu,
        item: row.id.0,
    })
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// 行はそのまま。
    Keep,
    /// 前の行の絵を消す。
    Clear,
    /// 前の行の絵を消し、今の行の絵を読む。
    Load,
}

/// 前の行と今の行から、次にすることを決める。`target` は今の行に探すフォルダが在るか。
fn step(before: Option<PointKey>, now: Option<PointKey>, target: bool) -> Step {
    if before == now {
        Step::Keep
    } else if target {
        Step::Load
    } else {
        Step::Clear
    }
}

/// 毎刻みの系（`Input` 段・メニューの結果を読む系の後）。指している行に合わせて絵の窓を出し入れし、行が動けば窓も動かす。
pub(super) fn follow(world: &mut World) {
    let now = reactor_show::pointed_row(world);
    if world.get_resource_or_init::<ThumbnailDesk>().pointed == now {
        return;
    }
    let dirs = now
        .as_ref()
        .and_then(|(_, row)| reactor_show::thumbnail_dirs(world, row.id));
    let mut desk = world.resource_mut::<ThumbnailDesk>();
    let step = step(key(&desk.pointed), key(&now), dirs.is_some());
    debug!(
        event = "menu_thumbnail_pointed",
        menu = now.as_ref().map(|(menu, _)| menu),
        item = now.as_ref().map(|(_, row)| row.id.0),
        row = ?now.as_ref().map(|(_, row)| row.row),
        stages = ?now.as_ref().map(|(_, row)| &row.stages),
        target = dirs.is_some(),
        ?step,
        "[thumbnail::follow] pointed menu row changed"
    );
    desk.pointed = now;
    if step == Step::Keep {
        put(world);
        return;
    }
    desk.pointed_at = Some(dola::now());
    desk.generation.fetch_add(1, Ordering::Relaxed);
    desk.arrived = None;
    if let Some(old) = desk.shown.take() {
        hide(world, old);
    }
    if let Some(dirs) = dirs {
        start_if_idle(world, dirs);
    }
}

/// 読み終えた絵を、今の行の横に置く。もう出ていれば動かす。置く所が無い間は窓を消し、絵は残す。
fn put(world: &mut World) {
    world.resource_scope(|world, mut desk: Mut<ThumbnailDesk>| {
        let ThumbnailDesk {
            pointed: Some((_, pointed)),
            pointed_at,
            arrived: Some(report),
            shown,
            ..
        } = &mut *desk
        else {
            return;
        };
        let Some(loaded) = &report.loaded else {
            return;
        };
        let rect = screen_of(world, pointed.row)
            .and_then(|screen| place(pointed.row, &pointed.stages, &screen, loaded.size));
        if shown.as_ref().map(|(_, rect)| *rect) == rect {
            return;
        }
        if let (Some((window, old)), Some(rect)) = (&mut *shown, rect)
            && size_of(*old) == size_of(rect)
        {
            window.move_to(world, position_of(rect));
            *old = rect;
            debug!(
                event = "menu_thumbnail_moved",
                item = pointed.id.0,
                entity = ?window.window,
                ?rect,
                "[thumbnail::put] thumbnail window moved with its row"
            );
            return;
        }
        if let Some(old) = shown.take() {
            hide(world, old);
        }
        let Some(rect) = rect else {
            return;
        };
        let first = &loaded.frames[0];
        let window = ThumbnailWindow::spawn(world, position_of(rect), size_of(rect), first);
        debug!(
            event = "menu_thumbnail_shown",
            item = pointed.id.0,
            entity = ?window.window,
            path = report.path.as_ref().map(|path| field::display(path.display())),
            image = ?loaded.size,
            frames = loaded.frames.len(),
            ?rect,
            since_pointed = ?pointed_at
                .and_then(|at| dola::now().span_since(at))
                .map(|span| span.to_std()),
            "[thumbnail::put] thumbnail window spawned"
        );
        *shown = Some((window, rect));
    });
}

fn hide(world: &mut World, (window, rect): (ThumbnailWindow, RectI)) {
    debug!(
        event = "menu_thumbnail_hidden",
        entity = ?window.window,
        ?rect,
        "[thumbnail::hide] thumbnail window despawned"
    );
    window.despawn(world);
}

fn position_of(rect: RectI) -> Point {
    Point::new(rect.left, rect.top)
}

fn size_of(rect: RectI) -> SizeI {
    SizeI::new(rect.right - rect.left, rect.bottom - rect.top)
}

/// 行の中心を含む画面。
fn screen_of(world: &mut World, row: ScreenRect) -> Option<Screen> {
    let (x, y) = (row.left.midpoint(row.right), row.top.midpoint(row.bottom));
    let mut monitors = world.query::<&Monitor>();
    monitors
        .iter(world)
        .find(|monitor| {
            let bounds = monitor.bounds;
            (bounds.left..bounds.right).contains(&x) && (bounds.top..bounds.bottom).contains(&y)
        })
        .map(|monitor| Screen {
            work: monitor.work_area,
            dpi: monitor.dpi,
        })
}

/// 読む仕事が走っていなければ、今の世代で `dirs` を探して読む仕事を始める。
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

/// 読む仕事の結果を受け取る。前の行の物なら捨て、今の行の仕事を始める。
fn arrive(world: &mut World, generation: u64, report: load::Report) {
    world.get_resource_or_init::<ThumbnailDesk>().loading = false;
    // 同じ刻みの系より先に届いても、今の行と今の矩形で決める。
    follow(world);
    if !report.warnings.is_empty() {
        debug!(
            event = "menu_thumbnail_load_warnings",
            path = report.path.as_ref().map(|path| field::display(path.display())),
            warnings = ?report.warnings,
            "[thumbnail::arrive] the thumbnail was not read as it is"
        );
    }
    let mut desk = world.resource_mut::<ThumbnailDesk>();
    if generation == desk.generation.load(Ordering::Relaxed) {
        desk.arrived = Some(report);
        put(world);
        return;
    }
    debug!(
        event = "menu_thumbnail_dropped",
        generation,
        path = report
            .path
            .as_ref()
            .map(|path| field::display(path.display())),
        "[thumbnail::arrive] the pointed row changed before the thumbnail came"
    );
    drop(report);
    let now = desk.pointed.as_ref().map(|(_, row)| row.id);
    if let Some(dirs) = now.and_then(|item| reactor_show::thumbnail_dirs(world, item)) {
        start_if_idle(world, dirs);
    }
}

#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
