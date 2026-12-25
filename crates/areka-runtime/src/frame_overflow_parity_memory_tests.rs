//! 覚えた位置の往復と、バルーンの位置・覚えたずれが、窓の余白の有無と幅で変わらないこと。

use std::collections::BTreeMap;

use areka_placement::persist::{restore_and_judge, restored_scope_marks};
use areka_placement::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use areka_placement::script_balloon::{
    OffsetAxis, ScriptAlign, ScriptOffset, apply_script_balloon_align, apply_script_balloon_offset,
};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatStateForTest as _, SeatWindowsForTest as _};
use areka_placement::spawn::BalloonLimit;
use areka_sylphya::PersistKey;
use bevy_ecs::world::World;
use wintf::ecs::DPI;

use crate::frame::persist_test_support::{
    PersistStore, boot_remembered, persist_world, prep_placements, shown_sizes, spawn_shown,
    work_area_snapshot,
};
use crate::frame::shared_test_support::{LOW_DPI, steady_harness};
use crate::frame::test_support::{FakeReports, placement_basis, s2_neighbor_work_area};
use crate::frame::transition_test_support::neighbor_at;
use crate::overflow_parity_test_support::{Desk, same_with_every_margin, step};
use crate::target_map::balloon_target;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn entries(store: &PersistStore) -> Vec<(PersistKey, String)> {
    let mut entries: Vec<_> = store.load().into_iter().collect();
    entries.sort_by_key(|(key, _)| format!("{key:?}"));
    entries
}

fn remembered(store: &PersistStore) -> Vec<String> {
    entries(store)
        .iter()
        .map(|(key, value)| format!("{key:?}={value}"))
        .collect()
}

fn windows(world: &World, scope: usize) -> [bevy_ecs::entity::Entity; 2] {
    let windows = world.first_seat_windows();
    [windows.char_window(scope), windows.balloon_window(scope)].map(|w| w.expect("窓"))
}

/// 動かして覚え、余白だけを替え、覚えた値から立て直す。
#[test]
fn a_remembered_ghost_comes_back_to_the_same_place_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let store = PersistStore::fake();
        let mut world = persist_world();
        store.wire(&mut world);
        spawn_shown(&mut world, &prep_placements(), &shown_sizes());
        let mut desk = Desk::adopt(&mut world, margin);
        desk.settle(&mut world, "初めの表示");
        let [body, balloon] = windows(&world, 0);
        let [partner, _] = windows(&world, 1);
        desk.drag(&mut world, body, (-133, -90));
        desk.drag(&mut world, partner, (-317, -70));
        desk.settle(&mut world, "キャラクターを動かす");
        desk.note_remembered(remembered(&store));
        desk.drag(&mut world, balloon, (-45, 37));
        desk.settle(&mut world, "バルーンを動かす");
        desk.note_remembered(remembered(&store));
        desk.scale_margin(&mut world, 2, 1);
        desk.settle(&mut world, "余白だけを替える");
        desk.note_remembered(remembered(&store));
        let mut steps = desk.finish();

        let saved = entries(&store);
        let (placements, clamped) =
            restore_and_judge(prep_placements(), &saved, &work_area_snapshot());
        assert!(!clamped, "前提: 作業領域の中に戻る");
        let marks = restored_scope_marks(&saved, &placements);
        let mut world = persist_world();
        store.wire(&mut world);
        boot_remembered(&mut world, &placements, &marks, &shown_sizes());
        let mut desk = Desk::adopt(&mut world, margin);
        desk.settle(&mut world, "次の起動");
        desk.note_remembered(remembered(&store));
        steps.extend(desk.finish());
        steps
    });
    let (first, moved) = (step(&steps, "初めの表示"), step(&steps, "バルーンを動かす"));
    assert_eq!(moved.character(0).left, first.character(0).left - 133);
    assert_eq!(moved.character(1).left, first.character(1).left - 317);
    assert_eq!(moved.balloon(0).top, first.balloon(0).top + 37);
    let characters_only = step(&steps, "キャラクターを動かす");
    assert!(!characters_only.remembered.is_empty(), "前提: 位置を覚えた");
    assert_ne!(moved.remembered, characters_only.remembered, "ずれを覚えた");
    for name in ["余白だけを替える", "次の起動"] {
        let later = step(&steps, name);
        assert_eq!(later.remembered, moved.remembered, "{name}");
        for scope in [0, 1] {
            assert_eq!(later.character(scope), moved.character(scope), "{name}");
            assert_eq!(later.balloon(scope), moved.balloon(scope), "{name}");
        }
    }
}

/// 隣の画面の拡大率。
const NEIGHBOR_DPI: u16 = 144;
/// 隣の画面でのバルーンの大きさ。
const RESIZED: (u32, u32) = (335, 237);

/// 台本が置いて利用者が動かしたバルーンを、拡大率の違う画面へ移し、本体を動かし、隣の画面の端で寄せる。
#[test]
fn a_script_placed_balloon_moved_to_another_scale_stands_the_same_with_every_margin() {
    let neighbor = s2_neighbor_work_area();
    let steps = same_with_every_margin(|margin| {
        let store = PersistStore::fake();
        let mut harness = steady_harness();
        store.wire(&mut harness.world);
        harness.set_monitor_sources_for_dpi(LOW_DPI);
        harness.set_monitor_table(neighbor_at(NEIGHBOR_DPI));
        harness
            .world
            .put_first_seat_state(placement_basis(BTreeMap::new(), 2));
        reset_balloon_positions(&mut harness.world, SEAT, BalloonResetTrigger::Script);
        let balloon = harness.balloon_window(0);
        harness.world.entity_mut(balloon).insert(BalloonLimit(true));
        let mut desk = Desk::adopt(&mut harness.world, margin);
        harness.run_placement_phases(&mut FakeReports::default());
        desk.settle(&mut harness.world, "標準の位置");

        let world = &mut harness.world;
        assert!(apply_script_balloon_align(
            world,
            SEAT,
            0,
            ScriptAlign::Center,
            true
        ));
        let offset = ScriptOffset {
            x: OffsetAxis::Absolute(60),
            y: OffsetAxis::Absolute(-15),
        };
        assert!(apply_script_balloon_offset(world, SEAT, 0, offset, true));
        desk.settle(world, "台本が置く");
        desk.drag(world, balloon, (1200, 80));
        desk.settle(world, "隣の画面へドラッグ");
        desk.note_remembered(remembered(&store));

        world
            .entity_mut(balloon)
            .insert(DPI::from_dpi(NEIGHBOR_DPI, NEIGHBOR_DPI));
        let mut source = FakeReports::default();
        source.refresh.insert(balloon_target(0).0, RESIZED);
        harness.advance_frame();
        harness.run_placement_phases(&mut source);
        harness.run_reconcile(&mut source);
        desk.settle(&mut harness.world, "隣の画面の倍率");

        let body = harness.char_window(0);
        desk.drag(&mut harness.world, body, (260, 0));
        desk.settle(&mut harness.world, "本体を動かす");
        desk.drag(&mut harness.world, balloon, (2000, 0));
        desk.settle(&mut harness.world, "隣の画面の右端で寄せる");
        desk.note_remembered(remembered(&store));
        desk.finish()
    });
    let at = |name: &str| step(&steps, name).balloon(0);
    assert_ne!(at("台本が置く"), at("標準の位置"));
    assert_eq!(at("隣の画面へドラッグ").left, at("台本が置く").left + 1200);
    assert!(
        at("隣の画面へドラッグ").left >= neighbor.left,
        "前提: 隣の画面に居る"
    );
    let scaled = at("隣の画面の倍率");
    assert_eq!(
        (scaled.right - scaled.left, scaled.bottom - scaled.top),
        (RESIZED.0 as i32, RESIZED.1 as i32)
    );
    assert_eq!(at("本体を動かす").left, scaled.left + 260);
    assert_eq!(at("隣の画面の右端で寄せる").right, neighbor.right);
    let remembered = &step(&steps, "隣の画面へドラッグ").remembered;
    assert!(!remembered.is_empty(), "前提: ずれを覚えた");
    assert_ne!(
        remembered,
        &step(&steps, "隣の画面の右端で寄せる").remembered
    );
}
