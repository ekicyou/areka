//! 1 度も表示していないスコープ 2 以降の窓を鎖の走査が待たないことと、初めて表示した巡の詰め直しの檻。
//!
//! 4 スコープの窓（下端に接地・どれも離して置く・記憶なし）を作り、絵の出たスコープだけ大きさを
//! 返す偽の寸の源で、本番と同じ順（再スナップ → 鎖の確定の相）を回す。

use std::collections::BTreeMap;

use areka_placement::chain_finalize::{AdjacencyMark, ChainFinalized};
use areka_placement::chain_realign::{ChainRealignPending, arm_chain_realign, snapshot_char_rects};
use areka_placement::follow::OffsetBase;
use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatStateForTest as _, SeatWindowsForTest as _};
use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::change_detection::DetectChangesMut;
use wintf::ecs::{Point, WindowPos};

use super::persist_test_support::{
    PersistStore, WORK_AREA, boot_remembered, persist_world, spawn_shown,
};
use super::test_support::{PerTargetSizes, pos_of};
use super::*;

/// 窓を作った時の左上の x と大きさ（スコープ順）。
const PREP: [(i32, (i32, i32)); 4] = [
    (1800, (400, 600)),
    (1000, (300, 500)),
    (300, (200, 400)),
    (100, (150, 300)),
];

/// 出ている絵の大きさ。スコープ 2・3 は窓を作った時と幅が違う。
const SHOWN: [(u32, u32); 4] = [(400, 600), (300, 500), (250, 400), (180, 300)];

fn placements() -> Vec<ScopePlacement> {
    PREP.iter()
        .enumerate()
        .map(|(scope, &(x, (w, h)))| {
            let char_pos = PointPx {
                x,
                y: WORK_AREA.bottom - h,
            };
            let balloon_offset = PointPx { x: -230, y: 0 };
            ScopePlacement {
                scope,
                char_pos,
                char_size: SizePx { w, h },
                balloon_pos: PointPx {
                    x: x + balloon_offset.x,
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

/// `shown` のスコープだけ絵が出ている寸の源。
fn sizes(shown: &[usize]) -> PerTargetSizes {
    PerTargetSizes::new((0..4).map(|s| (s, shown.contains(&s).then_some(SHOWN[s]))))
}

/// 本番の巡と同じ順: 再スナップ → 鎖の確定の相。
fn tick(source: &PerTargetSizes, world: &mut World) {
    resnap_with(source, GhostSeatId::FIRST, world);
    finalize_chain_once_with(source, GhostSeatId::FIRST, world);
}

fn x_of(world: &World, scope: usize) -> i32 {
    let window = world
        .first_seat_windows()
        .char_window(scope)
        .expect("キャラ窓");
    pos_of(world, window).expect("位置").x
}

fn saved_x(store: &PersistStore, scope: u32) -> Option<String> {
    store
        .load()
        .get(&PersistKey::WindowPos {
            scope,
            axis: Axis::X,
        })
        .cloned()
}

/// 起動: スコープ 0・1 だけ絵が出ていれば鎖を確定し、スコープ 2・3 は動かさず記憶にも書かない。
fn boot(world: &mut World) -> PersistStore {
    let store = PersistStore::fake();
    store.wire(world);
    spawn_shown(world, &placements(), &sizes(&[0, 1]));
    tick(&sizes(&[0, 1]), world);
    store
}

#[test]
fn unshown_extra_scopes_hold_neither_the_boot_finalize_nor_the_save() {
    let mut world = persist_world();
    let store = boot(&mut world);

    assert!(
        world.first_seat_state::<ChainFinalized>().is_some(),
        "スコープ 2・3 の絵を待たずに確定する"
    );
    assert_eq!(
        x_of(&world, 1),
        1800 - 300,
        "スコープ 1 はスコープ 0 の左隣へ"
    );
    assert_eq!(x_of(&world, 2), 300, "未表示のスコープ 2 は動かさない");
    assert_eq!(x_of(&world, 3), 100, "未表示のスコープ 3 は動かさない");
    assert!(saved_x(&store, 0).is_some(), "スコープ 0 の位置を書く");
    assert!(saved_x(&store, 1).is_some(), "スコープ 1 の位置を書く");
    assert_eq!(saved_x(&store, 2), None, "未表示の窓の仮の位置は書かない");
    assert_eq!(saved_x(&store, 3), None, "未表示の窓の仮の位置は書かない");
    store.finish();
}

#[test]
fn first_show_packs_from_the_nearest_shown_lower_window_with_the_actual_width() {
    let mut world = persist_world();
    let store = boot(&mut world);

    tick(&sizes(&[0, 1, 3]), &mut world);
    assert_eq!(
        x_of(&world, 3),
        1500 - 180,
        "基準は番号の小さい側で直前の表示済みの窓（スコープ 1）・幅は出ている絵の幅"
    );
    assert_eq!(
        x_of(&world, 2),
        300,
        "未表示のスコープ 2 は基準にも動かす先にもならない"
    );
    let scope3_first = saved_x(&store, 3);
    assert!(scope3_first.is_some(), "初めて表示した窓の位置を書く");
    assert_eq!(saved_x(&store, 2), None);

    tick(&sizes(&[0, 1, 2, 3]), &mut world);
    assert_eq!(
        x_of(&world, 2),
        1500 - 250,
        "スコープ 2 はスコープ 1 の左隣へ"
    );
    assert_eq!(
        x_of(&world, 3),
        1250 - 180,
        "番号の大きい側のスコープ 3 もスコープ 2 の左隣へ詰め直す"
    );
    assert!(saved_x(&store, 2).is_some(), "スコープ 2 の位置を書く");
    assert_ne!(
        saved_x(&store, 3),
        scope3_first,
        "詰め直したスコープ 3 の位置を書き直す"
    );

    tick(&sizes(&[0, 1, 2, 3]), &mut world);
    assert_eq!(x_of(&world, 3), 1070, "詰め直しは初めての表示の巡だけ");
    store.finish();
}

#[test]
fn restored_windows_do_not_move_on_first_show() {
    let mut world = persist_world();
    let store = PersistStore::fake();
    store.wire(&mut world);
    let restored = BTreeMap::from([(3, Some(AdjacencyMark::Left))]);
    boot_remembered(&mut world, &placements(), &restored, &sizes(&[0, 1]));
    tick(&sizes(&[0, 1]), &mut world);
    assert!(world.first_seat_state::<ChainFinalized>().is_some());

    tick(&sizes(&[0, 1, 3]), &mut world);
    let restored_x = x_of(&world, 3);
    assert_ne!(
        restored_x,
        1500 - 180,
        "記憶から戻した窓は覚えた印があっても付け直さない"
    );

    tick(&sizes(&[0, 1, 2, 3]), &mut world);
    assert_eq!(x_of(&world, 2), 1500 - 250, "既定の位置のままの窓は詰める");
    assert_eq!(x_of(&world, 3), restored_x, "記憶から戻した窓は動かさない");
    store.finish();
}

#[test]
fn user_moved_windows_do_not_move_on_first_show() {
    let mut world = persist_world();
    let store = boot(&mut world);
    tick(&sizes(&[0, 1, 3]), &mut world);
    assert_eq!(x_of(&world, 3), 1320, "前提: スコープ 3 は詰まっている");

    let window = world.first_seat_windows().char_window(3).expect("キャラ窓");
    {
        let mut wp = world.get_mut::<WindowPos>(window).expect("WindowPos");
        let wp = wp.bypass_change_detection();
        let y = wp.position.expect("位置").y;
        wp.position = Some(Point { x: 40, y });
    }

    tick(&sizes(&[0, 1, 2, 3]), &mut world);
    assert_eq!(x_of(&world, 2), 1500 - 250, "初めて表示した窓は詰める");
    assert_eq!(x_of(&world, 3), 40, "利用者が動かした窓は動かさない");
    store.finish();
}

#[test]
fn scale_realign_does_not_wait_for_unshown_extra_scopes() {
    let mut world = persist_world();
    let store = boot(&mut world);
    let before = snapshot_char_rects(&world, GhostSeatId::FIRST);
    arm_chain_realign(&mut world, GhostSeatId::FIRST, before);
    assert!(world.first_seat_state::<ChainRealignPending>().is_some());

    realign_chain_once_with_source(&sizes(&[0, 1]), GhostSeatId::FIRST, &mut world);

    assert!(
        world.first_seat_state::<ChainRealignPending>().is_none(),
        "未表示のスコープ 2・3 を待たずに詰め直して武装を解く"
    );
    assert_eq!(x_of(&world, 2), 300, "未表示の窓は詰め直しで動かさない");
    store.finish();
}
