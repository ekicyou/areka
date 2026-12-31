//! 毎フレームの係（表示・DPI の相・段の適用・窓の記録）と、窓が受けた入力の受け手。

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use bevy_ecs::prelude::*;

use areka_emo_compose::{BindSet, Look, Looks, PatternState, PicturePath};
use areka_emo_present::{OverflowMargin, PresentCommand, TagScale, TargetId};
use areka_placement::diag::PlacementRoute;
use areka_placement::follow::{move_window_to, resize_window_to};
use areka_placement::resolver::SizePx;
use areka_placement::seat::GhostSeatId;
use areka_runtime::assets::ScopeAssets;
use areka_runtime::frame::{RuntimeWiring, run_dpi_phase};
use areka_runtime::hit_region::resolve_hit_region;
use areka_runtime::target_map::shell_target;
use wintf::ecs::pointer::{Phase, PointerState};
use wintf::ecs::window::{KeyDown, WindowInsets, standing_rect, standing_to_client};
use wintf::ecs::world::TickWaker;
use wintf::ecs::{
    DPI, GraphicsCore, InsetsPx, OutputMonitor, Point, RectI, WindowHandle, WindowPos,
    WucGraphicsResource,
};

use super::allocs::FRAMES;
use super::args::Args;
use super::bindings::{GetCursorPos, GetWindowRect, HWND, POINT, RECT, ScreenToClient};
use super::motion::Motion;
use super::script::{Now, Sides, Step, key_step};
use super::setup::{close, fail};

/// 段を当てた後、窓への書き込みが済んだ矩形を読みに戻るまでの間。
const SETTLE: Duration = Duration::from_millis(50);

/// 窓 1 枚と、今当てている値。
pub(super) struct Probe {
    wiring: RuntimeWiring,
    seat: GhostSeatId,
    window: Entity,
    /// 最初の表示で使い切る。
    shell: Option<ScopeAssets>,
    author_dpi: u16,
    surface: u32,
    binds: Vec<u32>,
    script: VecDeque<Step>,
    resume_at: Option<Instant>,
    keys: VecDeque<u16>,
    margin: Sides,
    shift: (i32, i32),
    motion: Motion,
    seen: Option<Seen>,
}

/// 変わったときに記録する、窓の今の姿。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    os: [i32; 4],
    standing: RectI,
    insets: InsetsPx,
    dpi: u16,
    output: Option<OutputMonitor>,
}

impl Probe {
    pub(super) fn new(
        wiring: RuntimeWiring,
        seat: GhostSeatId,
        window: Entity,
        shell: ScopeAssets,
        author_dpi: u16,
        args: Args,
    ) -> Self {
        Probe {
            wiring,
            seat,
            window,
            shell: Some(shell),
            author_dpi,
            surface: args.surface,
            binds: args.binds,
            script: args.script.into(),
            resume_at: None,
            keys: VecDeque::new(),
            margin: [0; 4],
            shift: (0, 0),
            motion: Motion::new(),
            seen: None,
        }
    }
}

fn target() -> TargetId {
    shell_target(0)
}

/// `Update` の係。余白は描画の用意より前に渡す決まりなので、ここで当てる。
pub(super) fn drive(world: &mut World) {
    FRAMES.fetch_add(1, Ordering::Relaxed);
    let ready = world.get_resource::<GraphicsCore>().is_some()
        && world
            .get_resource::<WucGraphicsResource>()
            .is_some_and(|r| r.is_valid())
        && world
            .get_non_send::<Probe>()
            .is_some_and(|p| world.get::<WindowHandle>(p.window).is_some());
    if !ready {
        return;
    }
    let Some(mut probe) = world.remove_non_send::<Probe>() else {
        return;
    };
    if let Some(shell) = probe.shell.take()
        && !show(&mut probe, world, shell)
    {
        fail(world);
        return;
    }
    run_dpi_phase(&mut probe.wiring, probe.seat, world);
    let open = run_steps(&mut probe, world);
    probe
        .motion
        .run(&mut probe.wiring.presenter, world, target());
    settle_size(&mut probe, world);
    observe(&mut probe, world);
    world.insert_non_send(probe);
    if !open {
        close(world);
    }
}

fn show(probe: &mut Probe, world: &mut World, shell: ScopeAssets) -> bool {
    let presenter = &mut probe.wiring.presenter;
    presenter.attach_target(
        target(),
        probe.window,
        shell.emo_world,
        shell.atlas,
        probe.author_dpi,
    );
    presenter.apply(
        world,
        PresentCommand::ShowSurface {
            target: target(),
            surface_id: probe.surface,
            binds: BindSet::from_ids(probe.binds.iter().copied()),
            pattern: PatternState::default(),
            reply: None,
        },
    );
    let shown = presenter.target_physical_size(target());
    tracing::info!(
        surface = probe.surface,
        binds = ?probe.binds,
        k = ?presenter.applied_ratio(target()),
        native = ?presenter.shown_plan(target()).map(|p| p.extent),
        physical = ?shown,
        "overflow-probe: shown"
    );
    if shown.is_none() {
        tracing::error!(
            surface = probe.surface,
            binds = ?probe.binds,
            "overflow-probe: 絵が出ない（この着せ替えで描く物が無い）"
        );
    }
    shown.is_some()
}

/// 積まれたキーと、待ちに当たるまでの台本の段を当てる。終わる段に着いたら `false`。
fn run_steps(probe: &mut Probe, world: &mut World) -> bool {
    while let Some(vk) = probe.keys.pop_front() {
        let pos = world
            .get::<WindowPos>(probe.window)
            .and_then(|p| p.position);
        let now = Now {
            margin: probe.margin,
            shift: probe.shift,
            pos: pos.map_or((0, 0), |p| (p.x, p.y)),
        };
        if let Some(step) = key_step(vk, now)
            && !apply(probe, world, step, "key")
        {
            return false;
        }
    }
    loop {
        if let Some(at) = probe.resume_at {
            let left = at.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                // 預かる時刻は全体で 1 つなので、ほかの係に使われても残るよう毎回預け直す。
                TickWaker::new().wake_after(left);
                return true;
            }
            probe.resume_at = None;
        }
        let Some(step) = probe.script.pop_front() else {
            return true;
        };
        if !apply(probe, world, step, "script") {
            return false;
        }
    }
}

fn apply(probe: &mut Probe, world: &mut World, step: Step, by: &str) -> bool {
    tracing::info!(by, ?step, "overflow-probe: step");
    let presenter = &mut probe.wiring.presenter;
    match step {
        Step::Margin(sides) => {
            probe.margin = sides;
            let [left, top, right, bottom] = sides;
            let requested = OverflowMargin {
                left,
                top,
                right,
                bottom,
            };
            match presenter.set_target_overflow(world, target(), requested) {
                Ok(used) => tracing::info!(
                    by,
                    ?requested,
                    ?used,
                    reduced = used != requested,
                    physical = ?insets(world, probe.window),
                    "overflow-probe: margin"
                ),
                Err(e) => tracing::error!("overflow-probe: 余白を渡せない: {e}"),
            }
        }
        Step::Shift(x, y) => {
            probe.shift = (x, y);
            probe.motion.stop();
            let mut looks = Looks::new();
            if (x, y) != (0, 0) {
                let whole = PicturePath {
                    root: probe.surface,
                    steps: Vec::new(),
                };
                let look = Look {
                    translate: (x as f32, y as f32),
                    ..Look::default()
                };
                looks.insert(whole, look);
            }
            if let Err(e) = presenter.set_target_looks(world, target(), &looks) {
                tracing::error!("overflow-probe: 値を当てられない: {e}");
            }
        }
        Step::Move(x, y) => {
            if !move_window_to(world, probe.window, x, y) {
                tracing::error!(x, y, "overflow-probe: 窓を動かせない");
            }
        }
        Step::Scale(percent) => {
            let percent = f64::from(percent);
            match TagScale::from_percent(percent, percent) {
                Some(tag) => {
                    presenter.set_target_tag_scale(target(), tag);
                    if let Some(size) = presenter.refresh_scale(world, target()) {
                        resize(world, probe.window, size);
                    }
                    tracing::info!(
                        capped = ?probe.wiring.presenter.tag_scale_capped(target()),
                        used = ?probe.wiring.presenter.target_overflow(target()),
                        physical = ?insets(world, probe.window),
                        "overflow-probe: scale"
                    );
                }
                None => tracing::error!(percent, "overflow-probe: 使えない倍率"),
            }
        }
        Step::Loop(subjects) => {
            probe.shift = (0, 0);
            if let Err(subject) = probe.motion.start(presenter, target(), &subjects) {
                tracing::error!(?subject, "overflow-probe: 動かす相手を描いていない");
                return false;
            }
        }
        Step::Fps(fps) => probe.motion.set_fps(fps),
        Step::Wait(d) => probe.resume_at = Some(Instant::now() + d),
        Step::Quit => return false,
    }
    TickWaker::new().wake_after(SETTLE);
    true
}

fn insets(world: &World, window: Entity) -> InsetsPx {
    world
        .get::<WindowInsets>(window)
        .map_or(InsetsPx::default(), |i| i.0)
}

/// 表示が決めた大きさを窓へ渡す（最初の表示の分もここで着く）。
fn settle_size(probe: &mut Probe, world: &mut World) {
    if let Some(size) = probe.wiring.presenter.take_pending_resize(target()) {
        resize(world, probe.window, size);
    }
}

fn resize(world: &mut World, window: Entity, (w, h): (u32, u32)) {
    let size = SizePx {
        w: w as i32,
        h: h as i32,
    };
    // 同じ大きさなら書かずに `false` を返すので、戻り値は失敗の印にならない（失敗は中で記録が出る）。
    resize_window_to(world, window, size, PlacementRoute::Resnap);
}

fn hwnd_of(handle: WindowHandle) -> HWND {
    handle.as_raw() as HWND
}

fn observe(probe: &mut Probe, world: &World) {
    let Some(&handle) = world.get::<WindowHandle>(probe.window) else {
        return;
    };
    let mut r = RECT::default();
    // SAFETY: Win32 境界。取っ手の窓の矩形を、生きている `r` へ書き込むだけ。
    if !unsafe { GetWindowRect(hwnd_of(handle), &mut r) }.as_bool() {
        tracing::warn!("overflow-probe: 窓の矩形を読めない");
        return;
    }
    let os = [r.left, r.top, r.right, r.bottom];
    let now = Seen {
        os,
        // 余白の無い窓は立つ矩形の表に載らない。立つ矩形は OS の矩形そのものである。
        standing: standing_rect(handle).unwrap_or(RectI {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        }),
        insets: insets(world, probe.window),
        dpi: world.get::<DPI>(probe.window).map_or(0, |d| d.dpi_x),
        output: world.get::<OutputMonitor>(probe.window).copied(),
    };
    if probe.seen.replace(now) == Some(now) {
        return;
    }
    tracing::info!(
        ?os,
        standing = ?now.standing,
        insets = ?now.insets,
        used = ?probe.wiring.presenter.target_overflow(target()),
        dpi = now.dpi,
        hmonitor = now.output.map(|o| o.hmonitor),
        white_scale = now.output.map(|o| o.white_scale),
        "overflow-probe: window"
    );
}

/// 使うキーだけを受け取り、次のフレームで当てる。
pub(super) fn on_key(world: &mut World, _: Entity, key: KeyDown) -> bool {
    let Some(mut probe) = world.get_non_send_mut::<Probe>() else {
        return false;
    };
    let now = Now {
        margin: probe.margin,
        shift: probe.shift,
        pos: (0, 0),
    };
    if key.ctrl || key.alt || key_step(key.vk, now).is_none() {
        return false;
    }
    probe.keys.push_back(key.vk);
    TickWaker::new().wake();
    true
}

/// 受けたクリックの点を、カーソルから読み直した点と並べて記録する。
pub(super) fn on_press(
    world: &mut World,
    _: Entity,
    window: Entity,
    ev: &Phase<PointerState>,
) -> bool {
    let Phase::Bubble(state) = ev else {
        return false;
    };
    let (Some(probe), Some(&handle)) = (
        world.get_non_send::<Probe>(),
        world.get::<WindowHandle>(window),
    ) else {
        return false;
    };
    let mut pt = POINT::default();
    // SAFETY: Win32 境界。どちらも生きている `pt` を読み書きするだけ。
    let read = unsafe {
        GetCursorPos(&mut pt).as_bool() && ScreenToClient(hwnd_of(handle), &mut pt).as_bool()
    };
    if !read {
        tracing::warn!("overflow-probe: カーソルの位置を読めない");
        return false;
    }
    // 受けた点は立つ矩形の左上から、カーソルの点は広げた窓の左上から数える。
    let point = state.client_point;
    let client = standing_to_client(handle, Point::new(point.x, point.y));
    let hit = resolve_hit_region(
        world,
        &probe.wiring.presenter,
        0,
        i64::from(point.x),
        i64::from(point.y),
    );
    tracing::info!(
        x = point.x,
        y = point.y,
        dx = client.x - pt.x,
        dy = client.y - pt.y,
        surface = ?hit.surface_point,
        region = hit.region.as_deref().unwrap_or("None"),
        "overflow-probe: press"
    );
    false
}

/// 受けたファイルを記録する。
pub(super) fn on_drop(_: &mut World, _: Entity, paths: Vec<PathBuf>) {
    tracing::info!(files = paths.len(), "overflow-probe: drop");
}
