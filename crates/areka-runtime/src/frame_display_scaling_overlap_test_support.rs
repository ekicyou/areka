//! 起動した席の檻に、途中の動き（後から足す窓・整合待ち・ドラッグ・2 つ目の席・詰め直し・`\![move]`）を足す口。

use std::collections::HashSet;
use std::time::Instant;

use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{ScaleRatio, TargetId};
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::follow::{MonitorDpiEntry, MonitorDpiTable, on_char_drag_end};
use areka_placement::resolver::{PointPx, RectPx, SizePx};
use areka_placement::scope_add::{AddedScope, add_scope_windows};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_placement::seat_windows::seat_windows;
use areka_placement::test_support::{WA, fake_handle};
use bevy_ecs::entity::Entity;
use wintf::ecs::drag::{DragEndEvent, DraggingState};
use wintf::ecs::pointer::Phase;
use wintf::ecs::window::monitor::Monitor;
use wintf::ecs::{DPI, Point, RectI, WindowDragging};

use super::super::RuntimeWiring;
use super::super::display_scaling::display_scaling_phase_with;
use super::super::display_scaling_test_support::{FakeTarget, FakeZoomPresenter, scale_of};
use super::super::drain_resnap::{
    PhysicalSizeSource, finalize_chain_once_with, realign_chain_once_with_source,
    run_move_drain_with,
};
use super::super::{balloon_target, shell_target};
use super::{
    BootedSeat, Material, OtherSeat, SEAT, ScopeLook, looks_of, spawn_seat, window_pos, window_size,
};
use crate::scaling_write::ScalingChange;

/// モニタの全体（作業領域の下にタスクバーの分を足した矩形）。
const BOUNDS: RectPx = RectPx {
    left: WA.left,
    top: WA.top,
    right: WA.right,
    bottom: WA.bottom + 40,
};

fn dpi_table(dpi: u16) -> MonitorDpiTable {
    MonitorDpiTable {
        entries: vec![MonitorDpiEntry {
            bounds: BOUNDS,
            dpi: u32::from(dpi),
            handle: 1,
            is_primary: true,
        }],
    }
}

impl PhysicalSizeSource for FakeZoomPresenter {
    fn physical_size(&self, target: TargetId) -> Option<(u32, u32)> {
        self.targets
            .get(&target)
            .filter(|t| t.visible)
            .map(|t| t.shown_size)
    }
}

impl BootedSeat {
    fn entities(&self) -> Vec<Entity> {
        self.windows
            .scopes()
            .flat_map(|scope| [self.char_window(scope), self.balloon_window(scope)])
            .collect()
    }

    /// スコープのキャラクターの窓の左上と大きさ。
    pub fn char_rect(&self, scope: usize) -> (PointPx, SizePx) {
        let window = self.char_window(scope);
        let (x, y) = window_pos(&self.world, window);
        let (w, h) = window_size(&self.world, window);
        (PointPx { x, y }, SizePx { w, h })
    }

    /// 起動の確定（実表示寸での鎖の並べ直し）を 1 回回す。
    pub fn finalize_chain(&mut self) {
        finalize_chain_once_with(&self.presenter, SEAT, &mut self.world);
    }

    /// 倍率の変わりの後の鎖の詰め直しを 1 回回す（表示倍率の相と同じフレームの後ろの相）。
    pub fn realign_chain(&mut self) {
        realign_chain_once_with_source(&self.presenter, SEAT, &mut self.world);
    }

    /// 全部の窓を DPI `to` の画面へ移すが、モニタの表は `from` のまま（整合待ちに入る）。
    pub fn begin_dpi_move(&mut self, from: u16, to: u16) {
        self.world.insert_resource(dpi_table(from));
        for e in self.entities() {
            self.world.entity_mut(e).insert(DPI::from_dpi(to, to));
        }
        self.run_dpi_phase();
    }

    /// モニタの表を `to` に追いつかせ、そのフレームの DPI の相と表示倍率の相を回す。
    pub fn finish_dpi_move(&mut self, to: u16) {
        self.world.insert_resource(dpi_table(to));
        self.run_dpi_phase();
        self.change(&[]);
    }

    /// スコープのキャラクターを窓の中の点 `grab` で掴んだドラッグの最中にし、掴んだカーソルの位置を返す。
    pub fn grab_char(&mut self, scope: usize, grab: (i32, i32)) -> Point {
        let window = self.char_window(scope);
        let (x, y) = window_pos(&self.world, window);
        let start = Point::new(x + grab.0, y + grab.1);
        self.world.entity_mut(window).insert((
            DraggingState {
                drag_start_pos: start,
                initial_window_pos: Some((x as f32, y as f32)),
            },
            WindowDragging,
        ));
        start
    }

    /// 掴んだキャラクターを `cursor` で離す（本番の離したときの口）。
    pub fn drop_char(&mut self, scope: usize, cursor: Point) {
        let window = self.char_window(scope);
        let ev = Phase::Bubble(DragEndEvent {
            target: window,
            position: cursor,
            cancelled: false,
            timestamp: Instant::now(),
        });
        assert!(!on_char_drag_end(&mut self.world, window, window, &ev));
        self.world
            .entity_mut(window)
            .remove::<(DraggingState, WindowDragging)>();
    }

    /// バルーンを `shift` だけドラッグし、離さずに持ったままにする。
    pub fn hold_balloon(&mut self, scope: usize, shift: (i32, i32)) {
        self.drag_balloon(scope, shift);
        let balloon = self.balloon_window(scope);
        self.world.entity_mut(balloon).insert(WindowDragging);
    }

    /// 持っていたバルーンを今の位置のまま離す（最後のドラッグの知らせを受けてから外す）。
    pub fn release_balloon(&mut self, scope: usize) {
        self.drag_balloon(scope, (0, 0));
        let balloon = self.balloon_window(scope);
        self.world.entity_mut(balloon).remove::<WindowDragging>();
    }

    /// 裏で採寸した `added` から窓を作る（本番の後始末と同じく、作るフレームの席の値で掛ける）。
    pub fn add_scope(&mut self, added: AddedScope, dpi: u16) {
        if self
            .world
            .query::<&Monitor>()
            .iter(&self.world)
            .next()
            .is_none()
        {
            let rect = RectI {
                left: WA.left,
                top: WA.top,
                right: WA.right,
                bottom: WA.bottom,
            };
            self.world.spawn(Monitor {
                handle: 1,
                bounds: rect,
                work_area: rect,
                dpi: u32::from(dpi),
                is_primary: true,
            });
        }
        let scope = added.scope;
        let id = u32::try_from(scope).expect("小さいスコープ");
        let added_windows = add_scope_windows(&mut self.world, SEAT, added).expect("足せる");
        for (i, e) in [added_windows.char_window, added_windows.balloon_window]
            .into_iter()
            .enumerate()
        {
            self.world.entity_mut(e).insert(fake_handle(0x180 + i));
        }
        self.world.flush();
        let zooms = seat_display_scaling(&self.world, SEAT).zooms(id);
        for (target, window, zoom) in [
            (shell_target(id), added_windows.char_window, zooms.shell),
            (
                balloon_target(id),
                added_windows.balloon_window,
                zooms.balloon,
            ),
        ] {
            self.world
                .entity_mut(window)
                .insert(DPI::from_dpi(dpi, dpi));
            let native = *self.world.get::<NativeExtent>(window).expect("元の大きさ");
            let author_dpi = self.presenter.target(shell_target(0)).author_dpi;
            let applied = scale_of(&self.world, window, author_dpi, zoom);
            self.presenter.targets.insert(
                target,
                FakeTarget {
                    window,
                    native: (native.w, native.h),
                    author_dpi,
                    zoom,
                    applied,
                    shown_size: applied.scaled_extent(native.w, native.h),
                    visible: true,
                },
            );
        }
        self.windows = seat_windows(&self.world, SEAT).cloned().expect("席の窓");
    }

    /// 台本の位置の指令を、表示層が今の絵に掛けた倍率で取り出す（本番の移動の取り出しの相）。
    pub fn drain_moves(&mut self, wiring: &RuntimeWiring) {
        let presenter = &self.presenter;
        let shown = |scope: u32| -> Option<ScaleRatio> {
            presenter
                .targets
                .get(&shell_target(scope))
                .filter(|t| t.visible)
                .map(|t| t.applied)
        };
        run_move_drain_with(wiring, &shown, SEAT, &mut self.world);
    }

    /// 同じ World に 2 つ目の席を、`material` を `zoom` で覚えた検体で起動する。
    pub fn add_seat(&mut self, material: &Material, zoom: u16, dpi: u16) -> OtherSeat {
        let (seat, _) = GhostSeatIndex::allocate(
            &mut self.world,
            GhostSeatNames {
                name: "other".to_string(),
                sakura_name: String::new(),
            },
        );
        let spawned = spawn_seat(&mut self.world, Some(seat), material, zoom, dpi);
        OtherSeat {
            seat,
            windows: spawned.windows,
            presenter: spawned.presenter,
            capped: HashSet::new(),
            _root: spawned.root,
        }
    }

    /// 2 つ目の席にだけ表示倍率の知らせを流す（その席の表示倍率の相）。
    pub fn change_other(&mut self, other: &mut OtherSeat, changes: &[ScalingChange]) {
        let (tx, rx) = std::sync::mpsc::channel();
        for &change in changes {
            tx.send(change).expect("受け口は生きている");
        }
        display_scaling_phase_with(
            &mut other.presenter,
            &rx,
            &mut other.capped,
            other.seat,
            &mut self.world,
        );
    }

    /// 2 つ目の席の見え方。
    pub fn other_looks(&self, other: &OtherSeat) -> Vec<ScopeLook> {
        looks_of(&self.world, &other.windows)
    }
}
