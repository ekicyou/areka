//! メニューで指している行のサムネイル（絵の窓の出し入れ）。

mod film;
mod load;
mod place;
mod window;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use areka_reactor::{PointedRow, ScreenRect};
use bevy_ecs::prelude::*;
use dola::{TimePoint, TimeSpan};
use tracing::{debug, field, warn};
use wintf::WindowCreationFailed;
use wintf::ecs::world::TickWaker;
use wintf::ecs::{Monitor, Point, RectI, SizeI};

use super::reactor_show;
use film::Film;
use place::{Screen, own_stage, place};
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
    /// `arrived` が動く絵のときだけ在る。
    play: Option<Play>,
    /// 出している窓と、置いた矩形。
    shown: Option<(ThumbnailWindow, RectI)>,
    /// 1 回のメニューの表示の間に、もう記録に残した理由。
    told: Told,
}

/// 記録に残した、ファイルと理由の組。選ぶ前に異常終了した仕事にはファイルが無い。
#[derive(Default)]
struct Told {
    menu: Option<u64>,
    reasons: HashSet<(Option<PathBuf>, String)>,
}

impl Told {
    /// 別のメニューになっていれば、控えを空にする。
    fn enter(&mut self, menu: u64) {
        if self.menu.replace(menu) != Some(menu) {
            self.reasons.clear();
        }
    }

    /// `path` の `reason` を初めて残すなら真。
    fn is_new(&mut self, path: &Option<PathBuf>, reason: &str) -> bool {
        self.reasons.insert((path.clone(), reason.to_owned()))
    }

    fn warn(&mut self, event: &str, path: &Option<PathBuf>, reason: &str) {
        if self.is_new(path, reason) {
            warn!(
                event,
                path = path.as_ref().map(|path| field::display(path.display())),
                reason,
                "[thumbnail] the thumbnail is not shown as it is"
            );
        }
    }
}

/// 動く絵の進み具合。
struct Play {
    film: Film,
    /// 初めて窓に出した時刻。窓を作り直しても変えない。
    started: Option<TimePoint>,
    /// 最後に窓に出したコマ。
    frame: usize,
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
    let next = follow_at(world, dola::now());
    wake_at(next);
}

/// 次にコマが替わる時刻を返す。
fn follow_at(world: &mut World, at: TimePoint) -> Option<TimePoint> {
    drop_failed(world);
    track(world, at);
    advance(world, at)
}

/// 預けられるのは全体で最も早い 1 つで、届くと消えるので、刻みごとに預け直す。
fn wake_at(next: Option<TimePoint>) {
    if let Some(next) = next {
        TickWaker::new().wake_at(next);
    }
}

/// 作れなかった窓を絵ごと消す。同じ行を指し続けている間は、作り直さない。
fn drop_failed(world: &mut World) {
    let shown = world.get_resource_or_init::<ThumbnailDesk>().shown.take();
    let Some((window, rect)) = shown else {
        return;
    };
    let failed = world.get::<WindowCreationFailed>(window.window).is_some();
    let mut desk = world.resource_mut::<ThumbnailDesk>();
    if !failed {
        desk.shown = Some((window, rect));
        return;
    }
    desk.play = None;
    let path = desk.arrived.take().and_then(|report| report.path);
    desk.told.warn(
        "menu_thumbnail_window_failed",
        &path,
        "サムネイルの窓を作れません",
    );
    hide(world, (window, rect));
}

/// 指している行の変化に、窓と読む仕事を合わせる。
fn track(world: &mut World, at: TimePoint) {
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
        "[thumbnail::track] pointed menu row changed"
    );
    if let Some((menu, _)) = &now {
        desk.told.enter(*menu);
    }
    desk.pointed = now;
    if step == Step::Keep {
        put(world, at);
        return;
    }
    desk.pointed_at = Some(at);
    desk.generation.fetch_add(1, Ordering::Relaxed);
    desk.arrived = None;
    desk.play = None;
    if let Some(old) = desk.shown.take() {
        hide(world, old);
    }
    if let Some(dirs) = dirs {
        start_if_idle(world, dirs);
    }
}

/// 読み終えた絵を、今の行の横に置く。もう出ていれば動かす。置く所が無い間は窓を消し、絵は残す。
fn put(world: &mut World, at: TimePoint) {
    world.resource_scope(|world, mut desk: Mut<ThumbnailDesk>| {
        let ThumbnailDesk {
            pointed: Some((_, pointed)),
            pointed_at,
            arrived: Some(report),
            shown,
            play,
            told,
            ..
        } = &mut *desk
        else {
            return;
        };
        let Some(loaded) = &report.loaded else {
            return;
        };
        let screen = screen_of(world, pointed.row);
        let rect = screen
            .as_ref()
            .and_then(|screen| place(pointed.row, &pointed.stages, screen, loaded.size));
        if rect.is_none() {
            // 隠れた行は画面の外に在ることもあるので、画面より先に段を見る。
            let hidden = own_stage(pointed.row, &pointed.stages).is_none();
            if screen.is_none() && !hidden {
                let reason = "行の在る画面が見つかりません";
                told.warn("menu_thumbnail_no_screen", &report.path, reason);
            } else {
                let reason = if hidden {
                    "行が一覧のスクロールで隠れています"
                } else {
                    "段の左右に空きがありません"
                };
                if told.is_new(&report.path, reason) {
                    debug!(
                        event = "menu_thumbnail_unplaced",
                        item = pointed.id.0,
                        reason,
                        "[thumbnail::put] no place for the thumbnail"
                    );
                }
            }
        }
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
        let frame = &loaded.frames[play.as_ref().map_or(0, |play| play.frame)];
        let window = ThumbnailWindow::spawn(world, position_of(rect), size_of(rect), frame);
        debug!(
            event = "menu_thumbnail_shown",
            item = pointed.id.0,
            entity = ?window.window,
            path = report.path.as_ref().map(|path| field::display(path.display())),
            image = ?loaded.size,
            frames = loaded.frames.len(),
            ?rect,
            since_pointed = ?pointed_at
                .and_then(|pointed_at| at.span_since(pointed_at))
                .map(|span| span.to_std()),
            "[thumbnail::put] thumbnail window spawned"
        );
        *shown = Some((window, rect));
    });
}

/// 出ている動く絵のコマを `at` に合わせ、次に替わる時刻を返す。出ていないか止まっていれば `None`。
fn advance(world: &mut World, at: TimePoint) -> Option<TimePoint> {
    world.resource::<ThumbnailDesk>().play.as_ref()?;
    world.resource_scope(|world, mut desk: Mut<ThumbnailDesk>| {
        let ThumbnailDesk {
            arrived:
                Some(load::Report {
                    loaded: Some(loaded),
                    ..
                }),
            shown: Some((window, _)),
            play: Some(play),
            ..
        } = &mut *desk
        else {
            return None;
        };
        let started = *play.started.get_or_insert(at);
        let elapsed = at.span_since(started).unwrap_or(TimeSpan::ZERO);
        let (frame, next) = play.film.frame_at(elapsed.to_std());
        if frame != play.frame {
            window.set_frame(world, &loaded.frames[frame]);
            play.frame = frame;
        }
        // 型に収まらないほど先の時刻は来ない。
        started.checked_add(TimeSpan::try_from(next?).ok()?)
    })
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
    let next = arrive_at(world, generation, report, dola::now());
    wake_at(next);
}

/// 次にコマが替わる時刻を返す。
fn arrive_at(
    world: &mut World,
    generation: u64,
    report: load::Report,
    at: TimePoint,
) -> Option<TimePoint> {
    let mut desk = world.get_resource_or_init::<ThumbnailDesk>();
    desk.loading = false;
    // `follow_at` より先に残す: メニューが替わっていると、控えが空になる。
    for reason in &report.warnings {
        desk.told
            .warn("menu_thumbnail_load_warning", &report.path, reason);
    }
    // 同じ刻みの系より先に届いても、今の行と今の矩形で決める。
    follow_at(world, at);
    let mut desk = world.resource_mut::<ThumbnailDesk>();
    if generation == desk.generation.load(Ordering::Relaxed) {
        desk.play = play_of(&report, &mut desk.told);
        desk.arrived = Some(report);
        put(world, at);
        return advance(world, at);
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
    None
}

/// 動く絵なら、1 枚目から始める進み具合を返す。待ち時間の合計が 0 なら、警告を残して止まった絵として扱う。
fn play_of(report: &load::Report, told: &mut Told) -> Option<Play> {
    let loaded = report.loaded.as_ref()?;
    let film = Film::new(&loaded.delays_ms, loaded.loop_count);
    if film.is_none() && loaded.frames.len() > 1 {
        let reason = "すべてのコマの待ち時間が 0 なので、1 枚目だけを出します";
        told.warn("menu_thumbnail_no_delay", &report.path, reason);
    }
    Some(Play {
        film: film?,
        started: None,
        frame: 0,
    })
}

#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
