//! 説明書の窓を開く道（窓・OS の関連付け・記録だけ）。

use areka_interface::seat_ghost::seat_ghost;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use areka_input::input_slot::InputSlot;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_reactor::{FoundationState, TextWindowDescription};
use areka_session::ghost_session::seat_current;
use areka_session::readme;
use areka_talk::TalkRunner;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use tracing::{debug, error, info};
use wintf::ecs::Input;
use wintf::ecs::world::{WakingSender, waking_channel};

use super::README_WINDOW;
use super::reactor_show::{foundation_state, release_foreground, show_text_window};
use super::readme_load::{self, ReadmeSources};
use crate::reactor::ReactorPumped;

/// 読み込みの頼み。`release` はメニューの前面の戻しを読み終わりまで預かった印。
struct Request {
    /// 頼んだ順の番号（1 から）。
    serial: u64,
    seat: GhostSeatId,
    tag: String,
    release: bool,
    /// 頼んだときに席に居たゴースト。
    runner: Option<TalkRunner>,
}

type Loaded = (Request, TextWindowDescription);

/// 読み込みのスレッドの結果の受け口（プロセスに 1 つ・最初の頼みで据える）。
struct ReadmeLoads {
    tx: WakingSender<Loaded>,
    rx: Receiver<Loaded>,
    /// 前面の戻しを預かった頼みの累計。
    deferred: usize,
    /// 最後に配った番号。
    last_serial: u64,
    /// 最後に出した説明書の番号。これより前の頼みは、後から読み終わっても出さない。
    shown_serial: u64,
    /// 窓に出ている説明書を頼んだゴースト（窓のリンクはこの名前で開く）。
    shown: Option<TalkRunner>,
}

/// 「説明書」を選んだときの道。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReadmeStep {
    /// 読み込みのスレッドへ頼み、読み終わったら窓を開く（Starting・Usable）。
    Window,
    /// 今の OS の関連付けで開く（ランタイムが無い・古い・起動の失敗・途中で終わった・机が無い）。
    Os,
    /// 記録だけ（Stopped）。
    Skip,
}

/// 土台の状態から道を決める（`None` は土台の机が無い）。
pub(crate) fn decide(state: Option<&FoundationState>) -> ReadmeStep {
    match state {
        Some(FoundationState::Starting | FoundationState::Usable) => ReadmeStep::Window,
        Some(FoundationState::Stopped) => ReadmeStep::Skip,
        Some(FoundationState::Unavailable(_)) | None => ReadmeStep::Os,
    }
}

/// 窓の題。名前が空ならゴーストのフォルダ名。
pub(crate) fn title(name: &str, ghost_dir: &Path) -> String {
    if name.is_empty() {
        let folder = ghost_dir
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default();
        format!("{folder} の説明書")
    } else {
        format!("{name} の説明書")
    }
}

/// メニューの「説明書」と台本の `\![open,readme]` の本体（本体の口の束の `open_readme`）。
pub(crate) fn show_readme(world: &mut World, seat: GhostSeatId, tag: &str) {
    let state = foundation_state(world);
    info!(
        event = "readme_window_requested",
        seat = %seat,
        tag,
        state = ?state,
        "[menu::readme_window] readme chosen"
    );
    match decide(state.as_ref()) {
        ReadmeStep::Window => {}
        ReadmeStep::Os => return open_now_by_os(world, seat, tag, state.as_ref()),
        ReadmeStep::Skip => return skip(seat),
    }
    let Some(ghost) = readme::existing_path(world, seat) else {
        // Records the same readme_open_skipped_missing warning and opens nothing.
        return readme::open_from_world(world, seat, tag);
    };
    let Some(sources) = sources(world, seat, ghost) else {
        return open_now_by_os(world, seat, tag, state.as_ref());
    };
    if let Err(e) = request_load(world, seat, tag, sources) {
        error!(
            event = "readme_window_failed",
            step = "spawn",
            error = %e,
            "[menu::readme_window] could not start the readme loader"
        );
        open_now_by_os(world, seat, tag, state.as_ref());
    }
}

/// 読み込みのスレッドを起こす。メニューの頼みなら、前面の戻しを読み終わりの後へ預かる
/// （先に戻すと、後で開く窓が前面にならない）。
pub(super) fn request_load(
    world: &mut World,
    seat: GhostSeatId,
    tag: &str,
    sources: ReadmeSources,
) -> std::io::Result<()> {
    let release = tag == readme::MENU_TAG;
    let tx = loads_sender(world);
    let serial = next_serial(world);
    let request = Request {
        serial,
        seat,
        tag: tag.to_owned(),
        release,
        runner: readme::runner_of(world, seat),
    };
    readme_load::spawn(request, sources, tx)?;
    if release {
        world.non_send_mut::<ReadmeLoads>().deferred += 1;
    }
    Ok(())
}

/// 前面の戻しを預かった頼みの累計。メニューの `settle` が動作の前後で比べ、増えたら戻しを送らない。
pub(crate) fn deferred_releases(world: &World) -> usize {
    world
        .get_non_send::<ReadmeLoads>()
        .map_or(0, |loads| loads.deferred)
}

/// 集め方は `update/desk.rs` の `here` と同じ（席のゴーストの根・今のシェル・今のバルーン）。
fn sources(world: &World, seat: GhostSeatId, ghost: PathBuf) -> Option<ReadmeSources> {
    let seated = seat_ghost(world, seat)?;
    let ghost_dir = seated.ghost_dir();
    Some(ReadmeSources {
        title: title(seat_ghost_name(world, seat), ghost_dir),
        ghost,
        ghost_descript: ghost_dir.join("ghost").join("master").join("descript.txt"),
        shell_dir: seated.runtime().map(|r| r.mount().shell.dir.clone()),
        balloon_dir: seat_current(world, seat).map(|c| c.balloon.dir.clone()),
    })
}

/// 番号を配る（受け口は据えてあること）。
fn next_serial(world: &mut World) -> u64 {
    let mut loads = world.non_send_mut::<ReadmeLoads>();
    loads.last_serial += 1;
    loads.last_serial
}

/// 読み込まずに OS へ渡す。まだ読んでいる前の頼みは、後から出さない。
fn open_now_by_os(
    world: &mut World,
    seat: GhostSeatId,
    tag: &str,
    state: Option<&FoundationState>,
) {
    loads_sender(world);
    let serial = next_serial(world);
    world.non_send_mut::<ReadmeLoads>().shown_serial = serial;
    open_by_os(world, seat, tag, state);
}

fn open_by_os(world: &World, seat: GhostSeatId, tag: &str, state: Option<&FoundationState>) {
    info!(
        event = "readme_window_os_fallback",
        seat = %seat,
        state = ?state,
        "[menu::readme_window] reactor cannot draw, readme handed to the OS association"
    );
    readme::open_from_world(world, seat, tag);
}

fn skip(seat: GhostSeatId) {
    debug!(
        event = "readme_window_skipped",
        seat = %seat,
        "[menu::readme_window] reactor is stopping, readme not opened"
    );
}

fn loads_sender(world: &mut World) -> WakingSender<Loaded> {
    if world.get_non_send::<ReadmeLoads>().is_none() {
        let (tx, rx) = waking_channel();
        world.insert_non_send(ReadmeLoads {
            tx,
            rx,
            deferred: 0,
            last_serial: 0,
            shown_serial: 0,
            shown: None,
        });
    }
    world.non_send::<ReadmeLoads>().tx.clone()
}

/// 届いた記述ごとに、届いた時点の土台の状態で道を決め直す（Input の段）。
/// もっと後の頼みの説明書を出した後に届いたものは出さない。
/// 預かった前面の戻しは、窓を頼んだ後に送る（線に `ShowTextWindow` → `ReleaseForeground` の順で載る）。
pub(crate) fn drain_readme_loads(world: &mut World) {
    let Some(loads) = world.get_non_send::<ReadmeLoads>() else {
        return;
    };
    let loaded: Vec<Loaded> = loads.rx.try_iter().collect();
    for (request, description) in loaded {
        let shown = world.non_send::<ReadmeLoads>().shown_serial;
        if request.serial < shown {
            debug!(
                event = "readme_window_outdated",
                seat = %request.seat,
                serial = request.serial,
                shown,
                "[menu::readme_window] a newer readme is already shown, this one is not"
            );
        } else {
            show_loaded(world, &request, description);
        }
        if request.release {
            release_foreground(world);
        }
    }
}

fn show_loaded(world: &mut World, request: &Request, description: TextWindowDescription) {
    let state = foundation_state(world);
    // The reactor refuses a description without tabs and leaves the open window as it is.
    let has_tabs = !description.tabs.is_empty();
    match decide(state.as_ref()) {
        ReadmeStep::Window => {
            show_text_window(world, README_WINDOW, description);
            if !has_tabs {
                return;
            }
            world.non_send_mut::<ReadmeLoads>().shown = request.runner.clone();
        }
        ReadmeStep::Os => open_by_os(world, request.seat, &request.tag, state.as_ref()),
        ReadmeStep::Skip => return skip(request.seat),
    }
    world.non_send_mut::<ReadmeLoads>().shown_serial = request.serial;
}

/// 説明書の窓で押されたリンクを、窓の説明書を頼んだゴーストの名前で開く。
pub(crate) fn open_link(world: &World, url: &str) {
    let shown = world
        .get_non_send::<ReadmeLoads>()
        .and_then(|loads| loads.shown.clone());
    let Some(runner) = shown else {
        error!(
            event = "readme_link_dropped",
            destination = url,
            "[menu::readme_window] a link was pressed but no readme window was requested"
        );
        return;
    };
    readme::open_link(world, url, runner);
}

/// 取り出しの系を `Input` 段の土台の汲み出しの後へ足す（`register_body` から）。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_readme_loads
            .in_set(InputSlot::BeforeChoiceDrain)
            .after(ReactorPumped),
    );
}

#[cfg(test)]
#[path = "readme_window_tests.rs"]
mod tests;
