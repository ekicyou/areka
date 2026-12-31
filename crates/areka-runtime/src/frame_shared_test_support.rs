//! frame のテストが `areka-runtime` と上の層の両方で使う補助（結線・定常のハーネス・拡大率と
//! 檻の寸の定数・拡大率の変化と鎖の詰め直しの駆動・3 体の鎖の窓の一式）。`frame_test_support.rs` は 1,000 行の上限に近いので
//! 兄弟のファイルに置く。

use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::seat_windows::SeatWindowsForTest as _;
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
#[cfg(test)]
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::{Point, SizeI, WindowPos};

#[cfg(test)]
use super::persist_test_support::{WORK_AREA, boot_remembered};
#[cfg(test)]
use super::shell_target;
#[cfg(test)]
use super::test_support::FakeReports;
use super::test_support::{
    FrameHarness, PerTargetSizes, pos_of, size_of, synth_assets, zero_clock,
};
use super::{BootAssets, RuntimeWiring};
use crate::move_cue::PositionCue;
use crate::talk_lifecycle::TalkLifecycleSignal;
use crate::zorder_cue::ZOrderDirective;
use areka_emo_present::{EmoPresenter, PresentCommand};
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
#[cfg(test)]
use areka_placement::chain_finalize::AdjacencyMark;
use areka_placement::chain_finalize::{ChainFinalized, ScopeChainState};
use areka_placement::follow::OffsetBase;
use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::GhostWindows;
use areka_placement::test_support::give_fake_handles;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_interface::seat_ghost::SeatGhost;
use areka_kanade::KanadeMsg;
use areka_kanade::resources::ResourceOutcome;
use areka_placement::seat::{GhostSeatId, put_in_seat_map};
use wintf::ecs::RectI;
use wintf::ecs::window::monitor::Monitor;

use super::test_support::{placement_basis, resnap_world};

/// 位置の線の送り口と、それを受ける headless な結線。
pub fn wiring() -> (Sender<PositionCue>, RuntimeWiring) {
    let (tx, rx) = mpsc::channel::<PositionCue>();
    let mut wiring = wiring_with(
        synth_assets(&[(0, 0)]),
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        EmoPresenter::new(),
    );
    wiring.move_rx = rx;
    (tx, wiring)
}

/// 受け口を送り手の無い既定で埋め、時計を 0 で止めた結線。
pub fn wiring_with(
    assets: BootAssets,
    runtime: Rc<RefCell<TextLayerRuntime>>,
    presenter: EmoPresenter,
) -> RuntimeWiring {
    RuntimeWiring::new(
        presenter,
        areka_actor::retained_channel::<PresentCommand>().1,
        mpsc::channel::<PositionCue>().1,
        mpsc::channel::<TalkLifecycleSignal>().1,
        mpsc::channel::<ZOrderDirective>().1,
        runtime,
        zero_clock(),
        assets,
    )
}

/// 起動の確定が済んだ定常のハーネス（連鎖の確定は一度きりで、このフレームでは何もしない）。
pub fn steady_harness() -> FrameHarness {
    let mut harness = FrameHarness::new();
    harness.world.put_first_seat_state(ChainFinalized);
    harness.advance_frame();
    harness
}

/// 等倍の 2 倍の拡大率（実機の 200%）。
pub const HIGH_DPI: u16 = 192;

/// 等倍の拡大率（実機の 100%）。
pub const LOW_DPI: u16 = 96;

/// 96 の倍数でない中間の拡大率（125%）。
pub const SCALE_120: u16 = 120;

/// 檻の両スコープのバルーンの等倍寸（`resnap_placements` の値）。
pub const BALLOON_SPAWN_SIZE: (u32, u32) = (223, 158);

/// 檻の追従オフセットの基準（`resnap_placements` の値・scope 昇順）。
pub const BASE_OFFSETS: [PointPx; 2] = [PointPx { x: -412, y: -25 }, PointPx { x: 285, y: -19 }];

/// scope0 の実表示寸（200%・実機の幅 764）。
#[cfg(test)]
pub(crate) const HIGH_SIZE_0: (u32, u32) = (764, 1094);

/// scope0 の実表示寸（100%）。
#[cfg(test)]
pub(crate) const LOW_SIZE_0: (u32, u32) = (382, 547);

/// scope1 の実表示寸（200%・実機の幅 672）。
#[cfg(test)]
pub(crate) const HIGH_SIZE_1: (u32, u32) = (672, 596);

/// scope1 の実表示寸（100%）。
#[cfg(test)]
pub(crate) const LOW_SIZE_1: (u32, u32) = (336, 298);

/// 詰め直しを入れないときに 100% で残る隙間（実機 359px の決定論版）。
#[cfg(test)]
pub(crate) const GAP_WITHOUT_REALIGN: i32 = 359;

pub fn sizes(s0: (u32, u32), s1: (u32, u32)) -> PerTargetSizes {
    PerTargetSizes::new([(0, Some(s0)), (1, Some(s1))])
}

#[cfg(test)]
pub(crate) fn low_sizes() -> PerTargetSizes {
    sizes(LOW_SIZE_0, LOW_SIZE_1)
}

#[cfg(test)]
pub(crate) fn high_sizes() -> PerTargetSizes {
    sizes(HIGH_SIZE_0, HIGH_SIZE_1)
}

/// `dpi` で起動して scope1 を scope0 の左に隣り合わせ、全スコープの既定の位置を外す
/// （記憶から戻した形）。
#[cfg(test)]
pub(crate) fn boot_remembered_at(
    harness: &mut FrameHarness,
    source: &mut FakeReports,
    dpi: u16,
    s0: (u32, u32),
    s1: (u32, u32),
) {
    harness.set_monitor_sources_for_dpi(dpi);
    harness.set_monitor_table_for_dpi(dpi);
    harness.set_window_dpi(dpi);
    source.refresh.insert(shell_target(0).0, s0);
    source.refresh.insert(shell_target(1).0, s1);
    harness.advance_frame();
    harness.run_placement_phases(source);
    harness.run_chain_finalize(&sizes(s0, s1));
    assert!(
        harness.world.first_seat_state::<ChainFinalized>().is_some(),
        "前提が崩れている: 起動の並べ直しが駆動していない"
    );
    assert_eq!(
        gap(harness),
        0,
        "前提が崩れている: 起動の拡大率で隣り合っていない"
    );

    // 本番の起動が記憶から戻したスコープに行うのと同じ口で、既定の位置を外す。
    let scopes = harness.scopes().to_vec();
    let mut ghost_windows = harness.world.first_seat_windows_mut();
    for scope in scopes {
        assert!(ghost_windows.clear_default_char_pos(scope));
    }
    let _priming = harness.drain_writes();
    harness.reset_write_witness();
}

/// 200% で起動して隣り合わせ、全スコープの既定の位置を外す（記憶から戻した形）。
#[cfg(test)]
pub(crate) fn boot_remembered_at_high(harness: &mut FrameHarness, source: &mut FakeReports) {
    boot_remembered_at(harness, source, HIGH_DPI, HIGH_SIZE_0, HIGH_SIZE_1);
}

/// 拡大率の変化を 1 フレームで流し込む。
#[cfg(test)]
pub(crate) fn change_scale(
    harness: &mut FrameHarness,
    source: &mut FakeReports,
    dpi: u16,
    s0: (u32, u32),
    s1: (u32, u32),
) {
    harness.set_monitor_table_for_dpi(dpi);
    harness.set_window_dpi(dpi);
    source.refresh.insert(shell_target(0).0, s0);
    source.refresh.insert(shell_target(1).0, s1);
    harness.advance_frame();
    harness.run_placement_phases(source);
}

/// 200% → 100% を 1 フレームで流し込む。
#[cfg(test)]
pub(crate) fn lower_the_scale(harness: &mut FrameHarness, source: &mut FakeReports) {
    change_scale(harness, source, LOW_DPI, LOW_SIZE_0, LOW_SIZE_1);
}

/// 100% → 200% を 1 フレームで流し込む。
#[cfg(test)]
pub(crate) fn raise_the_scale(harness: &mut FrameHarness, source: &mut FakeReports) {
    change_scale(harness, source, HIGH_DPI, HIGH_SIZE_0, HIGH_SIZE_1);
}

/// キャラ窓の今の左上。
pub fn char_pos(harness: &FrameHarness, scope: usize) -> (i32, i32) {
    let p = pos_of(&harness.world, harness.char_window(scope)).expect("position がある");
    (p.x, p.y)
}

pub fn char_x(harness: &FrameHarness, scope: usize) -> i32 {
    char_pos(harness, scope).0
}

/// 当該スコープの既定の位置（台帳）の x。
pub fn default_x(harness: &FrameHarness, scope: usize) -> Option<i32> {
    harness
        .world
        .first_seat_windows()
        .default_char_pos(scope)
        .map(|p| p.x)
}

/// キャラ窓を横へ `dx` だけずらす（利用者のドラッグが着いた後の位置。ドラッグは route を持たない
/// 書き込みなので、既定の位置は動かさない）。
pub fn drag_char_window_by(harness: &mut FrameHarness, scope: usize, dx: i32) {
    let x = char_x(harness, scope) + dx;
    place_char_window_x(harness, scope, x);
}

/// キャラ窓の左上の x だけをその値に置く（ドラッグや台本の結果の位置。既定の位置も印も触らない）。
pub fn place_char_window_x(harness: &mut FrameHarness, scope: usize, x: i32) {
    let window = harness.char_window(scope);
    let mut wp = harness
        .world
        .get_mut::<WindowPos>(window)
        .expect("WindowPos がある");
    let wp = wp.bypass_change_detection();
    let y = wp.position.expect("position がある").y;
    wp.position = Some(Point { x, y });
}

/// キャラ窓の今の幅。
pub fn char_width(harness: &FrameHarness, scope: usize) -> i32 {
    size_of(&harness.world, harness.char_window(scope))
        .expect("size がある")
        .width
}

/// scope0 の左端 − scope1 の右端（scope1 が scope0 の左に隣り合う並び）。
#[cfg(test)]
pub(crate) fn gap(harness: &FrameHarness) -> i32 {
    char_pos(harness, 0).0 - (char_pos(harness, 1).0 + char_width(harness, 1))
}

/// 3 体の鎖の作業領域の下端（3 体とも下端に接地する）。
pub const CHAIN3_BOTTOM: i32 = 1444;

/// 3 体の鎖の 200% の矩形（x, w, h）。scope1 は scope0 の左、scope2 は scope1 の左に隣り合う。
const CHAIN3_HIGH: [(i32, i32, i32); 3] = [(1000, 400, 600), (700, 300, 400), (500, 200, 300)];

fn chain3_placement(scope: usize, (x, w, h): (i32, i32, i32)) -> ScopePlacement {
    let boff = PointPx { x: 0, y: 0 };
    ScopePlacement {
        scope,
        char_pos: PointPx {
            x,
            y: CHAIN3_BOTTOM - h,
        },
        char_size: SizePx { w, h },
        balloon_pos: PointPx {
            x,
            y: CHAIN3_BOTTOM - h,
        },
        balloon_size: SizePx { w: 200, h: 150 },
        balloon_offset: boff,
        balloon_offset_base: OffsetBase::unpinned(boff),
        balloon_limit: true,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    }
}

/// 3 スコープの窓の一式（偽 WindowHandle 付き・起動の並べ直し済み）。ハーネスは 2 スコープ固定なので
/// 3 体の鎖はこちらで組む。
pub fn chain3_world() -> (World, GhostWindows) {
    let placements: Vec<ScopePlacement> = CHAIN3_HIGH
        .iter()
        .enumerate()
        .map(|(scope, &rect)| chain3_placement(scope, rect))
        .collect();
    let mut world = World::new();
    let gw = areka_placement::test_support::spawn_first_seat_windows(
        &mut world,
        &placements,
        &GhostTitles::from_scope_titles((0..3).map(|scope| (scope, format!("s{scope}")))),
    );
    give_fake_handles(&mut world, &gw);
    world.put_first_seat_state(ChainFinalized);
    (world, gw)
}

/// 幅と高さを半分にし、下端中央を保って置き直す（拡大率の相の再射影の結果の形）。
pub fn halve_keeping_bottom_center(world: &mut World, gw: &GhostWindows) {
    for scope in 0..3 {
        let mut wp = world
            .get_mut::<WindowPos>(gw.char_window(scope).expect("キャラ窓"))
            .expect("WindowPos がある");
        let wp = wp.bypass_change_detection();
        let (pos, size) = wp.position.zip(wp.size).expect("位置と大きさがある");
        let (w, h) = (size.width / 2, size.height / 2);
        let center = pos.x + size.width / 2;
        wp.position = Some(Point {
            x: center - w / 2,
            y: pos.y + size.height - h,
        });
        wp.size = Some(SizeI::new(w, h));
    }
}

/// 今の窓の位置と幅から解きの入力を作る（本番の走査と同じ形・既定の位置は無い）。
pub fn chain3_scan(world: &World) -> (Vec<ScopeChainState>, Vec<(usize, Entity, PointPx)>) {
    let gw = world.first_seat_windows();
    let mut states = Vec::new();
    let mut targets = Vec::new();
    for scope in gw.scopes() {
        let window = gw.char_window(scope).expect("キャラ窓");
        let wp = world.get::<WindowPos>(window).expect("WindowPos がある");
        let (pos, size) = wp.position.zip(wp.size).expect("位置と大きさがある");
        states.push(ScopeChainState {
            scope,
            current_x: pos.x,
            width: size.width,
            default_x: None,
        });
        targets.push((scope, window, PointPx { x: pos.x, y: pos.y }));
    }
    (states, targets)
}

pub fn chain3_pos(world: &World, gw: &GhostWindows, scope: usize) -> (i32, i32) {
    let p = pos_of(world, gw.char_window(scope).expect("キャラ窓")).expect("position がある");
    (p.x, p.y)
}

// ── 200% で覚えて記憶から戻した組 ──────────────────────────────────────────────

/// 組の判断の行の本文（`finalize_chain_once_with` の info）。
#[cfg(test)]
pub(crate) const PAIR_LINE: &str = "記憶から戻した組の判断";

/// 200% で覚えた並び（下端に接地・相方は本体の左に隣り合う）を、200% の大きさの配置にする。
/// 置き直しで 100% の絵を出すと、下端の中央を保って今の幅で立つ（記憶から戻した形と同じ）。
#[cfg(test)]
pub(crate) fn remembered_placements() -> Vec<ScopePlacement> {
    let high = [HIGH_SIZE_0, HIGH_SIZE_1];
    let body_x = 1600;
    [(0usize, body_x), (1, body_x - HIGH_SIZE_1.0 as i32)]
        .into_iter()
        .map(|(scope, x)| {
            let char_size = SizePx {
                w: high[scope].0 as i32,
                h: high[scope].1 as i32,
            };
            let char_pos = PointPx {
                x,
                y: WORK_AREA.bottom - char_size.h,
            };
            let balloon_offset = PointPx { x: -230, y: 0 };
            ScopePlacement {
                scope,
                char_pos,
                char_size,
                balloon_pos: PointPx {
                    x: char_pos.x + balloon_offset.x,
                    y: char_pos.y,
                },
                balloon_size: SizePx { w: 223, h: 158 },
                balloon_offset,
                balloon_offset_base: OffsetBase::unpinned(balloon_offset),
                balloon_limit: false,
                anchor: Anchor::Bottom,
                balloon_keyword_base: None,
            }
        })
        .collect()
}

/// 全スコープを記憶から戻した形（相方に `mark`）で窓を立て、置き直しの指令を捨てる。
/// 並べ直しは回さない（呼び手が記録を捕まえて回す）。
#[cfg(test)]
pub(crate) fn seat_remembered_pair(
    world: &mut World,
    placements: &[ScopePlacement],
    mark: Option<AdjacencyMark>,
    shown: &PerTargetSizes,
) {
    boot_remembered(world, placements, &[(0, None), (1, mark)].into(), shown);
    let _resnap = drain_window_pos_commands();
}

/// 本体の左端 − 相方の右端。
#[cfg(test)]
pub(crate) fn pair_gap(world: &World, width_1: u32) -> i32 {
    let gw = world.first_seat_windows();
    let x = |scope| pos_of(world, gw.char_window(scope).unwrap()).unwrap().x;
    x(0) - (x(1) + width_1 as i32)
}

pub fn bare_world() -> World {
    let (mut world, _) = resnap_world();
    let rect = RectI {
        left: 31,
        top: 17,
        right: 2574,
        bottom: 1444,
    };
    world.spawn(Monitor {
        handle: 1,
        bounds: rect,
        work_area: rect,
        dpi: 96,
        is_primary: true,
    });
    world.put_first_seat_state(placement_basis(Default::default(), 2));
    world
}

pub fn world_with_kanade() -> (World, Receiver<KanadeMsg>) {
    let mut world = bare_world();
    let rx = attach_kanade(&mut world);
    (world, rx)
}

/// 最初の席のゴーストを kanade の送り口だけを持つものにし、届いた伝言の受け手を返す。
pub fn attach_kanade(world: &mut World) -> Receiver<KanadeMsg> {
    let (tx, rx) = mpsc::channel();
    let ghost = SeatGhost::for_test(Some(tx), PathBuf::new());
    put_in_seat_map(world, GhostSeatId::FIRST, ghost);
    rx
}

/// 受け手に届いた照会へ `outcome` で答え、聞かれた語の並びを返す。
pub fn answer(rx: &Receiver<KanadeMsg>, outcome: impl Fn(&str) -> ResourceOutcome) -> Vec<String> {
    let Ok(KanadeMsg::ResourceQuery { ids, reply }) = rx.try_recv() else {
        panic!("照会が送られていない");
    };
    let names = ids.iter().map(|id| id.as_str().to_owned()).collect();
    let answers = ids
        .into_iter()
        .map(|id| {
            let o = outcome(id.as_str());
            (id, o)
        })
        .collect();
    reply.send(answers).expect("受け手が在る");
    names
}
