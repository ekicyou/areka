//! 余白の違う走りに同じ操作を流し、窓の立つ矩形と覚えた値を比べる足場（窓は出さない）。
//!
//! 窓への指令は本番と同じ系の順に積み、OS を呼ばない口で余白の足し引きに通し、立つ矩形へ戻して
//! `WindowPos` へ返す（自分の書き込みの知らせと同じく、変化の印は付けない）。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use areka_placement::follow::{BalloonFollow, MonitorSnapshot, begin_char_drag};
use areka_placement::resolver::PointPx;
use areka_placement::spawn::{
    BalloonWindowMarker, CharWindowMarker, GhostWindowMarker, GhostWindows,
};
use areka_placement::test_support::fake_handle;
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedule;
use bevy_ecs::system::SystemState;
use wintf::SetWindowPosFlags;
use wintf::ecs::apply_window_pos_changes;
use wintf::ecs::drag::{DragConfig, DragEndEvent, DragEvent, DraggingState, OnDrag, OnDragEnd};
use wintf::ecs::pointer::Phase;
use wintf::ecs::window::monitor::Monitor;
use wintf::ecs::window::{
    SetWindowPosCommand, WindowInsets, apply_window_insets, drain_window_pos_commands,
    insets_double, standing_rect,
};
use wintf::ecs::world::EcsWorld;
use wintf::ecs::{
    InsetsPx, Point, RectI, SizeI, SurfaceImage, SurfaceReadback, WindowHandle, WindowPos,
};

use crate::bindings::{SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
use crate::frame::test_support::{resnap_world, single_threaded_schedule, spawn_resnap_windows};

/// 比べる余白（無し・4 辺同じ・4 辺違い）。
const MARGINS: [InsetsPx; 3] = [
    insets(0, 0, 0, 0),
    insets(120, 120, 120, 120),
    insets(137, 211, 53, 89),
];

const fn insets(left: i32, top: i32, right: i32, bottom: i32) -> InsetsPx {
    InsetsPx {
        left,
        top,
        right,
        bottom,
    }
}

/// 立つ矩形の余白つきの窓の矩形。
fn widened(standing: RectI, by: InsetsPx) -> RectI {
    RectI {
        left: standing.left - by.left,
        top: standing.top - by.top,
        right: standing.right + by.right,
        bottom: standing.bottom + by.bottom,
    }
}

/// 1 つの操作の後の姿。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Step {
    pub(crate) name: String,
    /// （席, スコープ, バルーンか, 立つ矩形, 追従のずれ）。席・スコープ・キャラクターが先の順。
    windows: Vec<(u32, usize, bool, RectI, Option<PointPx>)>,
    /// 覚えた値（[`Desk::note_remembered`] で足した時だけ）。
    pub(crate) remembered: Vec<String>,
}

impl Step {
    fn rect(&self, scope: usize, balloon: bool) -> RectI {
        self.windows
            .iter()
            .find(|w| (w.1, w.2) == (scope, balloon))
            .expect("スコープの窓")
            .3
    }

    pub(crate) fn character(&self, scope: usize) -> RectI {
        self.rect(scope, false)
    }

    pub(crate) fn balloon(&self, scope: usize) -> RectI {
        self.rect(scope, true)
    }
}

/// 操作の名前で引く。
pub(crate) fn step<'a>(steps: &'a [Step], name: &str) -> &'a Step {
    steps
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("操作 {name} が無い"))
}

/// 3 通りの余白で `play` を回し、どの操作の後も余白 0 と同じ姿であることを確かめて、その列を返す。
pub(crate) fn same_with_every_margin(play: impl Fn(InsetsPx) -> Vec<Step>) -> Vec<Step> {
    let [plain, rest @ ..] = MARGINS.map(|margin| (margin, play(margin)));
    assert!(!plain.1.is_empty(), "前提: 操作がある");
    for (margin, steps) in rest {
        assert_eq!(steps.len(), plain.1.len(), "{margin:?}: 操作の数");
        for (got, want) in steps.iter().zip(&plain.1) {
            assert_eq!(got, want, "余白 {margin:?}・操作 {}", want.name);
        }
    }
    plain.1
}

struct DeskWindow {
    entity: Entity,
    seat: u32,
    scope: usize,
    balloon: bool,
    handle: WindowHandle,
    /// OS が持つはずの矩形。
    os: Option<RectI>,
}

/// 窓を持つ画面の代わり。落とすと余白の表を空にする。
pub(crate) struct Desk {
    windows: Vec<DeskWindow>,
    writers: Schedule,
    steps: Vec<Step>,
}

impl Desk {
    /// `world` の全部の窓を引き取り、キャラクターの窓に余白を付ける。
    ///
    /// 立つ矩形の表はプロセスで 1 つなので、窓の取っ手をここで唯一の値に替える。
    pub(crate) fn adopt(world: &mut World, margin: InsetsPx) -> Self {
        let _made_with_the_old_handles = drain_window_pos_commands();
        let mut writers = single_threaded_schedule();
        writers.add_systems((apply_window_pos_changes, apply_window_insets).chain());
        let mut desk = Desk {
            windows: Vec::new(),
            writers,
            steps: Vec::new(),
        };
        desk.adopt_new(world);
        desk.set_margin(world, margin);
        desk
    }

    /// 閉じた窓を手放し、まだ引き取っていない窓だけを引き取る。
    pub(crate) fn adopt_new(&mut self, world: &mut World) {
        self.windows.retain(|w| world.get_entity(w.entity).is_ok());
        static NEXT_HANDLE: AtomicUsize = AtomicUsize::new(0x6100_0000);
        let found: Vec<DeskWindow> = world
            .query::<(
                Entity,
                &GhostWindowMarker,
                Option<&CharWindowMarker>,
                Option<&BalloonWindowMarker>,
            )>()
            .iter(world)
            .filter(|(entity, ..)| self.windows.iter().all(|w| w.entity != *entity))
            .map(|(entity, ghost, character, balloon)| DeskWindow {
                entity,
                seat: ghost.seat.get(),
                scope: character
                    .map(|m| m.scope)
                    .or(balloon.map(|m| m.scope))
                    .expect("キャラクターかバルーンの窓"),
                balloon: balloon.is_some(),
                handle: fake_handle(NEXT_HANDLE.fetch_add(1, Ordering::Relaxed)),
                os: None,
            })
            .collect();
        for w in &found {
            world.entity_mut(w.entity).insert(w.handle);
        }
        self.windows.extend(found);
        assert!(!self.windows.is_empty(), "前提: 窓がある");
        self.windows.sort_by_key(|w| (w.seat, w.scope, w.balloon));
    }

    /// 全部のキャラクターの窓の余白を替える（次の書き込みで効く）。
    pub(crate) fn set_margin(&self, world: &mut World, margin: InsetsPx) {
        for w in self.windows.iter().filter(|w| !w.balloon) {
            world.entity_mut(w.entity).insert(WindowInsets(margin));
        }
    }

    /// 全部のキャラクターの窓の余白を `num / den` 倍にする。
    pub(crate) fn scale_margin(&self, world: &mut World, num: i32, den: i32) {
        let by = |side: i32| side * num / den;
        for w in self.windows.iter().filter(|w| !w.balloon) {
            let m = margin_of(world, w.entity);
            world.entity_mut(w.entity).insert(WindowInsets(insets(
                by(m.left),
                by(m.top),
                by(m.right),
                by(m.bottom),
            )));
        }
    }

    /// 窓の部品の変化を指令にして積む（本番の `UISetup` の所）。
    pub(crate) fn write(&mut self, world: &mut World) {
        self.writers.run(world);
    }

    /// 積まれた指令を OS へ書き、届く知らせを `WindowPos` へ返す。窓が余白の分だけ広いことも確かめる。
    /// 返すのは、流した指令の順の窓と OS の矩形。
    fn land(&mut self, world: &mut World) -> Vec<(Entity, RectI)> {
        let commands = drain_window_pos_commands();
        let mut landed = Vec::with_capacity(commands.len());
        let flushed = insets_double::flush_without_os(&commands);
        for (cmd, rects) in commands.iter().zip(flushed) {
            let w = self
                .windows
                .iter_mut()
                .find(|w| w.handle.as_raw() == cmd.hwnd.as_raw())
                .expect("引き取った窓への指令");
            w.os = Some(rects.expanded);
            landed.push((w.entity, rects.expanded));
            let standing = rects.standing;
            let mut pos = world.get_mut::<WindowPos>(w.entity).expect("WindowPos");
            let pos = pos.bypass_change_detection();
            pos.position = Some(Point::new(standing.left, standing.top));
            pos.size = Some(SizeI::new(
                standing.right - standing.left,
                standing.bottom - standing.top,
            ));
        }
        for w in &self.windows {
            let by = margin_of(world, w.entity);
            assert_eq!(
                w.os,
                Some(widened(standing_of(world, w.entity), by)),
                "scope{} バルーン={} の OS の矩形が、立つ矩形と余白 {by:?} の和でない",
                w.scope,
                w.balloon
            );
        }
        landed
    }

    fn flush(&mut self, world: &mut World) {
        self.write(world);
        self.land(world);
    }

    /// 操作 `name` の書き込みを画面へ通し、後の姿を控える。
    pub(crate) fn settle(&mut self, world: &mut World, name: &str) {
        self.write(world);
        self.land_as(world, name);
    }

    /// 積み終えた指令だけを画面へ通し、操作 `name` の後の姿を控える。流した指令を [`Self::land`] の形で返す。
    pub(crate) fn land_as(&mut self, world: &mut World, name: &str) -> Vec<(Entity, RectI)> {
        let landed = self.land(world);
        let windows = self
            .windows
            .iter()
            .map(|w| {
                let follow = world.get::<BalloonFollow>(w.entity).map(|f| f.offset());
                (
                    w.seat,
                    w.scope,
                    w.balloon,
                    standing_of(world, w.entity),
                    follow,
                )
            })
            .collect();
        self.steps.push(Step {
            name: name.to_owned(),
            windows,
            remembered: Vec::new(),
        });
        landed
    }

    /// ほかの窓の読みが `window` に答える枠。立つ矩形の表に無ければ OS の矩形そのもの。
    pub(crate) fn seen_frame(&self, window: Entity) -> RectI {
        let w = self
            .windows
            .iter()
            .find(|w| w.entity == window)
            .expect("引き取った窓");
        standing_rect(w.handle).unwrap_or_else(|| w.os.expect("先に settle する"))
    }

    /// 最後に控えた姿に、覚えた値を足す。
    pub(crate) fn note_remembered(&mut self, remembered: Vec<String>) {
        self.steps.last_mut().expect("先に settle する").remembered = remembered;
    }

    /// 利用者が窓を `by` だけドラッグして離す（窓に付いた本番の受け手を呼ぶ）。
    pub(crate) fn drag(&mut self, world: &mut World, window: Entity, by: (i32, i32)) {
        let at = standing_of(world, window);
        let grab = Point::new(at.left + 20, at.top + 30);
        let cursor = Point::new(grab.x + by.0, grab.y + by.1);
        if world.get::<CharWindowMarker>(window).is_some() {
            begin_char_drag(world, window);
        }
        world.entity_mut(window).insert(DraggingState {
            drag_start_pos: grab,
            initial_window_pos: Some((at.left as f32, at.top as f32)),
        });
        // 吸着しない窓は、受け手より先に窓の手続きが動かす。
        if world
            .get::<DragConfig>(window)
            .expect("DragConfig")
            .move_window
        {
            SetWindowPosCommand::enqueue(SetWindowPosCommand::new(
                *world.get::<WindowHandle>(window).expect("取っ手"),
                at.left + by.0,
                at.top + by.1,
                0,
                0,
                SetWindowPosFlags((SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) as u32),
                None,
            ));
            self.flush(world);
        }
        let on_drag = world.get::<OnDrag>(window).expect("OnDrag").0;
        on_drag(
            world,
            window,
            window,
            &Phase::Bubble(DragEvent {
                target: window,
                start_position: grab,
                position: cursor,
                timestamp: Instant::now(),
            }),
        );
        self.flush(world);
        let on_end = world.get::<OnDragEnd>(window).expect("OnDragEnd").0;
        on_end(
            world,
            window,
            window,
            &Phase::Bubble(DragEndEvent {
                target: window,
                position: cursor,
                cancelled: false,
                timestamp: Instant::now(),
            }),
        );
        world.entity_mut(window).remove::<DraggingState>();
        self.flush(world);
    }

    /// 控えた姿の列。
    pub(crate) fn finish(mut self) -> Vec<Step> {
        std::mem::take(&mut self.steps)
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        insets_double::clear_tables();
        let _residue = drain_window_pos_commands();
    }
}

/// 本番の段と系を持つ、窓もモニタも無い World（この PC のモニタは見ない）。
pub(crate) fn bare_screen_world() -> World {
    let mut world = std::mem::take(EcsWorld::new().world_mut());
    let mut monitors = world.query_filtered::<Entity, With<Monitor>>();
    for monitor in monitors.iter(&world).collect::<Vec<_>>() {
        world.despawn(monitor);
    }
    world
}

/// [`bare_screen_world`] に、[`resnap_world`] と同じ窓と作業領域を置いたもの。
pub(crate) fn screen_world() -> (World, GhostWindows) {
    let mut world = bare_screen_world();
    let windows = spawn_resnap_windows(&mut world);
    let monitors = resnap_world().0.remove_resource::<MonitorSnapshot>();
    world.insert_resource(monitors.expect("作業領域"));
    (world, windows)
}

/// 窓の下の、シェルの描画面の持ち主。
pub(crate) fn surface_owner(world: &World, window: Entity) -> Entity {
    let children = world.get::<Children>(window).into_iter();
    children
        .flat_map(|c| c.iter())
        .find(|&e| {
            world
                .get::<Name>(e)
                .is_some_and(|n| n.as_str() == "emo-surface")
        })
        .expect("描画面の持ち主")
}

/// 描画面に描いてある画素（幅と、乗算済み BGRA）。
pub(crate) fn surface_pixels(world: &mut World, owner: Entity) -> (usize, Vec<u8>) {
    let mut state = SystemState::<SurfaceReadback>::new(world);
    let readback = state.get(world).expect("SurfaceReadback");
    let SurfaceImage::Pixels { width, bytes, .. } = readback.read_all(owner) else {
        panic!("描画面が読めない");
    };
    (width as usize, bytes)
}

/// `WindowPos` の矩形。
pub(crate) fn standing_of(world: &World, window: Entity) -> RectI {
    let pos = world.get::<WindowPos>(window).expect("WindowPos");
    let (at, size) = pos.position.zip(pos.size).expect("位置と大きさ");
    RectI {
        left: at.x,
        top: at.y,
        right: at.x + size.width,
        bottom: at.y + size.height,
    }
}

/// 窓に付いた余白（付いていなければ 0）。
pub(crate) fn margin_of(world: &World, window: Entity) -> InsetsPx {
    world
        .get::<WindowInsets>(window)
        .map_or_else(InsetsPx::default, |i| i.0)
}
