//! 動いている間に表示倍率を変えた席と、同じ値を覚えて起動した席を、同じ材料から組んで比べる檻。
//!
//! どちらの席も本番の起動の準備（`prepare_ghost_windows_with_work_area`）→ `spawn_ghost_windows` →
//! `seed_seat_windows_state` で組む。変える席は 100% で起動してから、知らせを表示倍率の相
//! （`display_scaling_phase_with`）へ流す。表示層は作者の基準を target ごとに持つ偽の表示層。

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use areka_emo_compose::ComposeMode;
use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{DisplayZoom, TargetId};
use areka_interface::skin::SkinKind;
use areka_placement::balloon_limit::apply_balloon_limit;
use areka_placement::chain_finalize::AdjacencyMark;
use areka_placement::descript_window_keys::read_balloon_syncscale;
use areka_placement::diag::PlacementRoute;
use areka_placement::follow::{BalloonFollow, MonitorSnapshot, on_balloon_drag};
use areka_placement::persist::{
    adjacency_entry, char_pos_entries, load_restored_state, restore_and_judge, restored_scope_marks,
};
use areka_placement::prepare_ghost_windows_with_work_area;
use areka_placement::reseed::{apply_shell_descript, reanchor_char_windows};
use areka_placement::resolver::PointPx;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{
    SeatWindowsSeed, put_seat_state, seat_windows, seed_seat_windows_state,
};
use areka_placement::spawn::{GhostWindows, spawn_ghost_windows};
use areka_placement::test_support::{
    WA, fake_handle, spawn_first_seat_windows, synth_declared_dpi_ghost,
};
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistScope, ScopeRoots, save_scope};
use areka_user_data::profile_areka_root;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::SystemState;
use bevy_ecs::world::World;
use temp_path_kit::TempPath;
use wintf::ecs::drag::DragEvent;
use wintf::ecs::pointer::Phase;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::{DPI, Point, WindowPos};

use super::display_scaling::{
    display_scaling_phase_with, relink_after_shell_switch, standard_sizes_before,
    write_swapped_standard_sizes,
};
use super::display_scaling_test_support::{FakeTarget, FakeZoomPresenter, scale_of};
use super::dpi::{DpiChangedQuery, GhostWindowKind, dpi_phase_noting, reconcile_window_size};
use super::scale_text::reconcile_reported_sizes;
use super::switch::next_default_basis;
use super::{balloon_target, shell_target};
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use crate::scaling_write::ScalingChange;
use crate::switch_assets::{SwapBuilt, SwitchBuildRequest, build_swap};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

#[path = "frame_display_scaling_overlap_test_support.rs"]
mod overlap;

/// 覚えている本体の下端の中央の x と、相方（画面の下端に付かない）の左上。
/// バルーンが作業領域の横の端で寄せられない所に置く。
const BOTTOM_CENTER_X: i32 = 1400;
const FREE_TOP_LEFT: PointPx = PointPx { x: 0, y: 100 };

/// 相方（スコープ 1）の置き方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Partner {
    /// 画面の下端に付かず、覚えた左上に立つ。
    Free,
    /// 下端に付き、本体の左に隙間なく付いていた（隣り合いの印 `left`）。
    Beside,
    /// 下端に付き、本体から離れていた（隣り合いの印 `none`）。
    Apart,
}

/// 離れていた相方の覚えた下端の中央の x。
const APART_BOTTOM_CENTER_X: i32 = 300;

/// 2 つの席を組む材料（検体の形と、覚えている「バルーンも連携する」）。
#[derive(Clone, Debug)]
pub struct Material {
    pub shell_dpi: u16,
    pub balloon_dpi: u16,
    /// バルーンの位置を言葉（`windowposition.x,center`）で決める。
    pub keyword: bool,
    /// バルーンの `windowposition`（`keyword` のときは書かない）。
    pub windowposition: Option<(i32, i32)>,
    pub balloon_sync: bool,
    /// シェルの既定の面（`surface0.png`）を差し替える大きさ。
    pub shell_face: Option<(u32, u32)>,
    /// バルーンの面 0（`balloons0.png`）を差し替える大きさ。
    pub balloon_face: Option<(u32, u32)>,
    pub partner: Partner,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            shell_dpi: 96,
            balloon_dpi: 96,
            keyword: false,
            windowposition: Some((20, -10)),
            balloon_sync: true,
            shell_face: None,
            balloon_face: None,
            partner: Partner::Free,
        }
    }
}

impl Material {
    /// `root` の下に検体を組み、`zoom` を覚えさせる（100% は覚えない）。
    fn build(&self, root: &Path, zoom: DisplayZoom) -> (PathBuf, PathBuf) {
        let windowposition = self.windowposition.filter(|_| !self.keyword);
        let (ghost, balloon) = synth_declared_dpi_ghost(
            root,
            &emo2_root(),
            &emo2_balloon_root(),
            &self.shell_dpi.to_string(),
            &self.balloon_dpi.to_string(),
            windowposition,
        );
        if self.keyword {
            fs::write(
                balloon.join("descript.txt"),
                format!(
                    "charset,UTF-8\ndpi,{}\nwindowposition.x,center\nwindowposition.y,-20\n",
                    self.balloon_dpi
                ),
            )
            .expect("言葉のバルーンの descript");
        }
        let shell_master = ghost.join("shell").join("master");
        if self.partner == Partner::Free {
            let mut descript =
                fs::read_to_string(shell_master.join("descript.txt")).expect("descript");
            descript.push_str("kero.seriko.alignmenttodesktop,free\n");
            fs::write(shell_master.join("descript.txt"), descript).expect("descript");
        }
        if let Some(face) = self.shell_face {
            write_png(&shell_master.join("surface0.png"), face);
        }
        if let Some(face) = self.balloon_face {
            write_png(&balloon.join("balloons0.png"), face);
        }
        let mut memory = char_pos_entries(
            0,
            PointPx {
                x: BOTTOM_CENTER_X,
                y: 0,
            },
        );
        match self.partner {
            Partner::Free => memory.extend(char_pos_entries(1, FREE_TOP_LEFT)),
            Partner::Beside => {
                // 位置は印で詰め直されるので、本体の左の大まかな所でよい。
                memory.extend(char_pos_entries(
                    1,
                    PointPx {
                        x: BOTTOM_CENTER_X - 400,
                        y: 0,
                    },
                ));
                memory.push(adjacency_entry(1, AdjacencyMark::Left));
            }
            Partner::Apart => {
                memory.extend(char_pos_entries(
                    1,
                    PointPx {
                        x: APART_BOTTOM_CENTER_X,
                        y: 0,
                    },
                ));
                memory.push(adjacency_entry(1, AdjacencyMark::Separate));
            }
        }
        if zoom != DisplayZoom::FULL {
            memory.push((PersistKey::DisplayZoom, zoom.percent().to_string()));
        }
        if !self.balloon_sync {
            memory.push((PersistKey::BalloonSync, "false".to_string()));
        }
        let roots = ScopeRoots {
            ghost: Some(profile_areka_root(&ghost.join("ghost").join("master"))),
            ..ScopeRoots::default()
        };
        save_scope(PersistScope::Ghost, &roots, &fs_backend(), memory);
        (ghost, balloon)
    }
}

/// 不透明な単色の PNG を `size` の大きさで書く。
pub fn write_png(path: &Path, (w, h): (u32, u32)) {
    image::RgbaImage::from_pixel(w, h, image::Rgba([200, 120, 80, 255]))
        .save(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// `from` の直下のファイルを `to` へ写す。
pub fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("差し替え先のフォルダ");
    for entry in fs::read_dir(from).expect("差し替え元のフォルダ") {
        let path = entry.expect("フォルダの項目").path();
        if path.is_file() {
            fs::copy(&path, to.join(path.file_name().expect("名前"))).expect("写し");
        }
    }
}

pub const BIG_SHELL_FACE: (u32, u32) = (509, 761);

/// 起動した席のゴーストに、既定の面だけ大きさの違うシェル `big` を足す。
pub fn add_big_shell(seat: &BootedSeat) {
    let shell = seat.ghost_root.join("shell");
    let big = shell.join("big");
    copy_dir(&shell.join("master"), &big);
    write_png(&big.join("surface0.png"), BIG_SHELL_FACE);
}

/// 1 スコープの見え方（窓の大きさとキャラクターから見たバルーンの位置）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeLook {
    pub scope: usize,
    pub char_size: (i32, i32),
    pub balloon_size: (i32, i32),
    /// キャラクターの窓が持つ追従のずれ。
    pub offset: PointPx,
    /// 窓の位置で見たキャラクターの左上からバルーンの左上まで。
    pub balloon_from_char: (i32, i32),
}

/// 起動の準備から組んだ 1 つの席（偽の表示層つき）。
pub struct BootedSeat {
    pub world: World,
    pub windows: GhostWindows,
    pub presenter: FakeZoomPresenter,
    capped: HashSet<TargetId>,
    dpi_state: Option<SystemState<DpiChangedQuery>>,
    /// 書きの口の受け口（整合待ちの間に届いた知らせは次の相まで残る）。
    notices: (Sender<ScalingChange>, Receiver<ScalingChange>),
    pub ghost_root: PathBuf,
    pub balloon_root: PathBuf,
    _root: TempPath,
}

/// 同じ World に足した 2 つ目の席（窓の一式・偽の表示層・合計の上限の控え）。
pub struct OtherSeat {
    pub seat: GhostSeatId,
    pub windows: GhostWindows,
    pub presenter: FakeZoomPresenter,
    capped: HashSet<TargetId>,
    _root: TempPath,
}

/// 1 つの席を組んだ結果。
struct SpawnedSeat {
    windows: GhostWindows,
    presenter: FakeZoomPresenter,
    ghost_root: PathBuf,
    balloon_root: PathBuf,
    root: TempPath,
}

/// `material` を `zoom` で覚えた検体を、主モニタの DPI `dpi` の画面に起動した席。
pub fn boot(material: &Material, zoom: u16, dpi: u16) -> BootedSeat {
    let _residue = drain_window_pos_commands();
    let mut world = World::new();
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![WA],
    });
    let spawned = spawn_seat(&mut world, None, material, zoom, dpi);
    BootedSeat {
        world,
        windows: spawned.windows,
        presenter: spawned.presenter,
        capped: HashSet::new(),
        dpi_state: None,
        notices: channel(),
        ghost_root: spawned.ghost_root,
        balloon_root: spawned.balloon_root,
        _root: spawned.root,
    }
}

/// 起動の準備 → 窓 → 席の状態 → 偽の表示層の順で 1 つの席を組む。`other` は足す席（`None` は最初の席）。
fn spawn_seat(
    world: &mut World,
    other: Option<GhostSeatId>,
    material: &Material,
    zoom: u16,
    dpi: u16,
) -> SpawnedSeat {
    let root = TempPath::new("display-scaling-boot");
    let zoom = DisplayZoom::new(zoom).expect("25〜400");
    let (ghost_root, balloon_root) = material.build(root.path(), zoom);
    let prepared =
        prepare_ghost_windows_with_work_area(&ghost_root, &balloon_root, WA, Some(u32::from(dpi)))
            .expect("起動の準備は通る");
    assert_eq!(
        prepared.scaling.scaling.shell, zoom,
        "前提: 覚えた値を読んだ"
    );

    // 起動の閉包の手前の記憶の戻し（本体の `restore_merged_placements` と同じ順）。
    let snapshot = world.resource::<MonitorSnapshot>().clone();
    let entries = load_restored_state(&ghost_root);
    let (merged, clamped) = restore_and_judge(prepared.placements, &entries, &snapshot);
    let merged = apply_balloon_limit(merged, &snapshot);
    let restored_scopes = restored_scope_marks(&entries, &merged);

    let (seat, windows, handle_base) = match other {
        None => (
            SEAT,
            spawn_first_seat_windows(world, &merged, &prepared.titles),
            0x100,
        ),
        Some(seat) => (
            seat,
            spawn_ghost_windows(world, seat, &merged, &prepared.titles),
            0x200,
        ),
    };
    let entities: Vec<Entity> = windows
        .scopes()
        .flat_map(|scope| [windows.char_window(scope), windows.balloon_window(scope)])
        .map(|e| e.expect("窓"))
        .collect();
    for (i, &e) in entities.iter().enumerate() {
        world.entity_mut(e).insert(fake_handle(handle_base + i));
    }
    // `WindowHandle` の付与の hook が偽 HWND の DPI を遅延で書くので、流してから置く。
    world.flush();
    for &e in &entities {
        world.entity_mut(e).insert(DPI::from_dpi(dpi, dpi));
    }
    let scaling = prepared.scaling.scaling.clone();
    seed_seat_windows_state(
        world,
        seat,
        SeatWindowsSeed {
            clamped,
            default_basis: prepared.default_basis,
            sticky_window_raw: prepared.sticky_window_raw.as_deref(),
            balloon_dontmove: &prepared.balloon_dontmove,
            restored_scopes: &restored_scopes,
            scaling: prepared.scaling,
            balloon_settled: &prepared.balloon_settled,
        },
    );

    let mut presenter = FakeZoomPresenter::default();
    for scope in windows.scopes() {
        let id = u32::try_from(scope).expect("小さいスコープ");
        let zooms = scaling.zooms(id);
        for (target, window, author_dpi, zoom) in [
            (
                shell_target(id),
                windows.char_window(scope).expect("窓"),
                prepared.author_dpi.shell,
                zooms.shell,
            ),
            (
                balloon_target(id),
                windows.balloon_window(scope).expect("窓"),
                prepared.author_dpi.balloon,
                zooms.balloon,
            ),
        ] {
            let native = world.get::<NativeExtent>(window).expect("採寸の元の大きさ");
            let native = (native.w, native.h);
            let applied = scale_of(world, window, author_dpi, zoom);
            let shown_size = applied.scaled_extent(native.0, native.1);
            assert_eq!(
                window_size(world, window),
                (shown_size.0 as i32, shown_size.1 as i32),
                "前提: 起動の窓の大きさは採寸 × 描く倍率"
            );
            presenter.targets.insert(
                target,
                FakeTarget {
                    window,
                    native,
                    author_dpi,
                    zoom,
                    applied,
                    shown_size,
                    visible: true,
                },
            );
        }
    }
    SpawnedSeat {
        windows,
        presenter,
        ghost_root,
        balloon_root,
        root,
    }
}

fn window_size(world: &World, window: Entity) -> (i32, i32) {
    let size = world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.size)
        .expect("窓の大きさ");
    (size.width, size.height)
}

fn window_pos(world: &World, window: Entity) -> (i32, i32) {
    let pos = world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.position)
        .expect("窓の位置");
    (pos.x, pos.y)
}

impl BootedSeat {
    pub fn char_window(&self, scope: usize) -> Entity {
        self.windows.char_window(scope).expect("キャラクターの窓")
    }

    pub fn balloon_window(&self, scope: usize) -> Entity {
        self.windows.balloon_window(scope).expect("バルーンの窓")
    }

    /// 書きの口から届いたのと同じ知らせを表示倍率の相へ流す。
    pub fn change(&mut self, changes: &[ScalingChange]) {
        for &change in changes {
            self.notices.0.send(change).expect("受け口は生きている");
        }
        display_scaling_phase_with(
            &mut self.presenter,
            &self.notices.1,
            &mut self.capped,
            SEAT,
            &mut self.world,
        );
    }

    /// 表示倍率を `percent` へ変える。
    pub fn change_zoom(&mut self, percent: u16) {
        let zoom = DisplayZoom::new(percent).expect("25〜400");
        self.change(&[ScalingChange::Shell(zoom)]);
    }

    /// スコープのキャラクターに `face` の大きさの面を出す（表示層が報告した大きさを窓へ写す道）。
    pub fn show_char_face(&mut self, scope: usize, face: (u32, u32)) {
        let id = u32::try_from(scope).expect("小さいスコープ");
        let size = self.redraw_target(shell_target(id), face);
        let window = self.char_window(scope);
        reconcile_window_size(
            &mut self.world,
            window,
            GhostWindowKind::Char,
            size,
            PlacementRoute::ReportedSizeReconcile,
        );
    }

    /// 偽の表示層の target を `native` の絵に替え、今の倍率で出した大きさを返す。
    fn redraw_target(&mut self, target: TargetId, native: (u32, u32)) -> (u32, u32) {
        let t = self.presenter.target_mut(target);
        t.native = native;
        t.shown_size = t.applied.scaled_extent(native.0, native.1);
        t.shown_size
    }

    /// 同じゴーストのシェル `folder` へ差し替える（本番の資産づくりと後始末の世界への効き）。
    pub fn swap_shell(&mut self, folder: &str) {
        let built = self.build_shell_swap(folder);
        self.finish_shell_swap(built);
    }

    /// シェル `folder` の差し替えの資産を本番の資産づくりで組む（裏のスレッドの仕事）。
    pub fn build_shell_swap(&self, folder: &str) -> SwapBuilt {
        let scopes: Vec<u32> = self.windows.scopes().map(|s| s as u32).collect();
        build_swap(&SwitchBuildRequest::Shell {
            ghost_root: self.ghost_root.clone(),
            folder: folder.to_string(),
            balloon_dir: self.balloon_root.clone(),
            compose_mode: ComposeMode::U8,
            scopes,
            roots: areka_ghost::BasewareRoots::new(Vec::new()),
        })
        .unwrap_or_else(|e| panic!("シェルの資産づくりは通る: {e:?}"))
    }

    /// 組んだシェルの差し替えを、表示層の今の表示倍率で世界へ効かせる（後始末）。
    pub fn finish_shell_swap(&mut self, built: SwapBuilt) {
        let SwapBuilt::Shell {
            source,
            balloon,
            restored,
            natives,
            assets,
            ..
        } = built
        else {
            panic!("シェルの依頼にはシェルの結果が返る");
        };
        let before = standard_sizes_before(&self.world, SEAT);
        for (&scope, &native) in &natives {
            let id = u32::try_from(scope).expect("小さいスコープ");
            self.presenter.target_mut(shell_target(id)).author_dpi = assets.author_dpi;
            // 見えていない target の差し替えは絵だけを替え、窓と元の大きさは次の表示に任せる。
            if !self.presenter.target(shell_target(id)).visible {
                self.presenter.target_mut(shell_target(id)).native = (native.w, native.h);
                continue;
            }
            let window = self.char_window(scope);
            self.world.entity_mut(window).insert(native);
            let applied = scale_of(
                &self.world,
                window,
                assets.author_dpi,
                self.presenter.target(shell_target(id)).zoom,
            );
            self.presenter.target_mut(shell_target(id)).applied = applied;
            let size = self.redraw_target(shell_target(id), (native.w, native.h));
            reconcile_window_size(
                &mut self.world,
                window,
                GhostWindowKind::Char,
                size,
                PlacementRoute::ReportedSizeReconcile,
            );
        }
        let forced = read_balloon_syncscale(&source.ghost_kv, &source.shell_kv);
        relink_after_shell_switch(
            &mut self.presenter,
            &mut self.capped,
            SEAT,
            &mut self.world,
            forced,
        );
        let windows = seat_windows(&self.world, SEAT).cloned().expect("席の窓");
        apply_shell_descript(&mut self.world, &windows, &source, &balloon, &restored);
        reanchor_char_windows(&mut self.world, &windows);
        let basis = next_default_basis(&self.world, SEAT, source, balloon);
        put_seat_state(&mut self.world, SEAT, basis);
        write_swapped_standard_sizes(&mut self.world, SEAT, SkinKind::Shell, &before, &natives);
    }

    /// `dir` のバルーン（`windowposition` と作者の基準は今と同じ）へ差し替える。
    pub fn swap_balloon(&mut self, dir: &Path) {
        let scopes: Vec<u32> = self.windows.scopes().map(|s| s as u32).collect();
        let built = build_swap(&SwitchBuildRequest::Balloon {
            dir: dir.to_path_buf(),
            compose_mode: ComposeMode::U8,
            scopes,
        })
        .unwrap_or_else(|e| panic!("バルーンの資産づくりは通る: {e:?}"));
        let SwapBuilt::Balloon { natives, .. } = built else {
            panic!("バルーンの依頼にはバルーンの結果が返る");
        };
        let before = standard_sizes_before(&self.world, SEAT);
        for (&scope, &native) in &natives {
            let id = u32::try_from(scope).expect("小さいスコープ");
            let window = self.balloon_window(scope);
            self.world.entity_mut(window).insert(native);
            let size = self.redraw_target(balloon_target(id), (native.w, native.h));
            reconcile_window_size(
                &mut self.world,
                window,
                GhostWindowKind::Balloon,
                size,
                PlacementRoute::ReportedSizeReconcile,
            );
        }
        write_swapped_standard_sizes(&mut self.world, SEAT, SkinKind::Balloon, &before, &natives);
    }

    /// 全スコープのシェルとバルーンの target。
    pub fn all_targets(&self) -> Vec<TargetId> {
        self.windows
            .scopes()
            .flat_map(|scope| {
                let id = u32::try_from(scope).expect("小さいスコープ");
                [shell_target(id), balloon_target(id)]
            })
            .collect()
    }

    /// `targets` を見えていない状態にする。
    pub fn hide(&mut self, targets: &[TargetId]) {
        for &target in targets {
            self.presenter.target_mut(target).visible = false;
        }
    }

    /// `targets` を表示し、表示の成立が積んだ大きさを本番の照合の段で窓へ写す。
    pub fn show(&mut self, targets: &[TargetId]) {
        for &target in targets {
            self.presenter.show(&mut self.world, target);
        }
        reconcile_reported_sizes(&mut self.presenter, SEAT, &mut self.world);
    }

    /// 値の変わりの無いフレームの相（DPI の相・照合の段・表示倍率の相）を 1 回ずつ回す。
    pub fn run_later_phases(&mut self) {
        self.run_dpi_phase();
        reconcile_reported_sizes(&mut self.presenter, SEAT, &mut self.world);
        self.change(&[]);
    }

    /// 全部の窓を DPI `dpi` の画面へ移し、DPI の相を回す。
    pub fn move_to_dpi(&mut self, dpi: u16) {
        for scope in self.windows.scopes() {
            for e in [self.char_window(scope), self.balloon_window(scope)] {
                self.world.entity_mut(e).insert(DPI::from_dpi(dpi, dpi));
            }
        }
        self.run_dpi_phase();
    }

    fn run_dpi_phase(&mut self) {
        dpi_phase_noting(
            &mut self.presenter,
            &mut self.dpi_state,
            &mut self.capped,
            SEAT,
            &mut self.world,
        );
    }

    /// 利用者がバルーンを今の位置から `shift` だけドラッグした形にする（単独ドラッグのハンドラを本番の引数で呼ぶ）。
    pub fn drag_balloon(&mut self, scope: usize, shift: (i32, i32)) {
        let balloon = self.balloon_window(scope);
        let mut wp = self.world.get_mut::<WindowPos>(balloon).expect("窓");
        let at = wp.position.expect("窓の位置");
        wp.position = Some(Point::new(at.x + shift.0, at.y + shift.1));
        let ev = Phase::Bubble(DragEvent {
            target: balloon,
            start_position: Point::new(0, 0),
            position: Point::new(shift.0, shift.1),
            timestamp: Instant::now(),
        });
        assert!(!on_balloon_drag(&mut self.world, balloon, balloon, &ev));
    }

    /// 全スコープの見え方（スコープの昇順）。
    pub fn looks(&self) -> Vec<ScopeLook> {
        looks_of(&self.world, &self.windows)
    }
}

/// 窓の一式の全スコープの見え方（スコープの昇順）。
pub fn looks_of(world: &World, windows: &GhostWindows) -> Vec<ScopeLook> {
    windows
        .scopes()
        .map(|scope| {
            let c = windows.char_window(scope).expect("キャラクターの窓");
            let b = windows.balloon_window(scope).expect("バルーンの窓");
            let (cx, cy) = window_pos(world, c);
            let (bx, by) = window_pos(world, b);
            ScopeLook {
                scope,
                char_size: window_size(world, c),
                balloon_size: window_size(world, b),
                offset: world
                    .get::<BalloonFollow>(c)
                    .expect("バルーンの追従")
                    .offset(),
                balloon_from_char: (bx - cx, by - cy),
            }
        })
        .collect()
}

impl Drop for BootedSeat {
    fn drop(&mut self) {
        let _residue = drain_window_pos_commands();
    }
}

/// 変えた席と起動した席の見え方が一致することを確かめる。
pub fn assert_same_looks(changed: &BootedSeat, booted: &BootedSeat, case: &str) {
    let (changed, booted) = (changed.looks(), booted.looks());
    assert!(!booted.is_empty(), "{case}: 前提: 窓がある");
    assert_eq!(changed, booted, "{case}: 変えた席（左）と起動した席（右）");
}
