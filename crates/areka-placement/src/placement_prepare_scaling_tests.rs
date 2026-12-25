//! 覚えた表示倍率で起動の準備をすると、最初の窓の大きさと位置から効き、席と窓に設定がそろう檻。
//!
//! 検体は emo2 の絵を写した 2 スコープの合成（作者の基準はどちらも 96）。本体は画面の下端に付き、
//! 相方は付かない（`kero.seriko.alignmenttodesktop,free`）。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use areka_emo_compose::ScaleRatio;
use areka_emo_present::DisplayZoom;
use areka_emo_present::presenter::NativeExtent;
use areka_ghost::sylphya_wiring::profile_areka_root;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistScope, ScopeRoots, save_scope};
use bevy_ecs::prelude::*;
use wintf::ecs::DPI;

use super::*;
use crate::display_scaling::{DisplayScaling, StandardSizes};
use crate::follow::{MonitorSnapshot, OffsetBase};
use crate::persist::{char_pos_entries, load_restored_state, restore_and_judge};
use crate::raise_on_talk::seat_raise_on_talk;
use crate::resolver::{PointPx, SizePx};
use crate::sample_test_support::{
    BALLOON0_H, BALLOON0_W, SCOPE0_H, SCOPE0_W, balloon_root, emo2_root,
};
use crate::seat::{GhostSeatIndex, GhostSeatNames};
use crate::seat_windows::{SeatWindowsSeed, seat_windows, seed_seat_windows_state};
use crate::source::tests::unique_temp_dir;
use crate::spawn::spawn_ghost_windows;
use crate::test_support::{WA, synth_declared_dpi_ghost, with_com_initialized};

/// 覚えた本体の下端の中央の x と、相方の左上。
const BOTTOM_CENTER_X: i32 = 1500;
const FREE_TOP_LEFT: PointPx = PointPx { x: 20, y: 30 };
/// 合成の相方の面（emo2 の `shell/master/surface10.png`）の元の大きさ。
const SCOPE1_W: i32 = 427;
const SCOPE1_H: i32 = 463;

fn ghost(root: &Path, memory: Vec<(PersistKey, String)>) -> (PathBuf, PathBuf) {
    let (ghost_root, balloon) = synth_declared_dpi_ghost(
        root,
        &emo2_root(),
        &balloon_root(),
        "96",
        "96",
        Some((20, -10)),
    );
    let shell = ghost_root.join("shell").join("master").join("descript.txt");
    let mut text = fs::read_to_string(&shell).expect("shell descript");
    text.push_str("kero.seriko.alignmenttodesktop,free\n");
    fs::write(&shell, text).expect("shell descript");
    if !memory.is_empty() {
        let roots = ScopeRoots {
            ghost: Some(profile_areka_root(&ghost_root.join("ghost").join("master"))),
            ..ScopeRoots::default()
        };
        save_scope(PersistScope::Ghost, &roots, &fs_backend(), memory);
    }
    (ghost_root, balloon)
}

fn remembered_150() -> Vec<(PersistKey, String)> {
    let mut memory = vec![(PersistKey::DisplayZoom, "150".to_string())];
    memory.extend(char_pos_entries(
        0,
        PointPx {
            x: BOTTOM_CENTER_X,
            y: 0,
        },
    ));
    memory.extend(char_pos_entries(1, FREE_TOP_LEFT));
    memory
}

fn prepare(root: &Path, balloon: &Path, dpi: u32) -> PreparedPlacement {
    prepare_ghost_windows_with_work_area(root, balloon, WA, Some(dpi)).expect("準備は通る")
}

fn scaled(k: ScaleRatio, w: i32, h: i32) -> SizePx {
    let (w, h) = k.scaled_extent(w as u32, h as u32);
    SizePx {
        w: w as i32,
        h: h as i32,
    }
}

/// 150% を覚えた根の準備は、覚えていない根を `dpi × 1.5` の画面で準備したのと同じ大きさと位置になる。
fn check_sizes_and_standard_positions(dpi: u32, k: ScaleRatio) {
    with_com_initialized(|| {
        let temp = unique_temp_dir(&format!("prepare-scaling-{dpi}"));
        let (root, balloon) = ghost(temp.path(), remembered_150());
        let plain_temp = unique_temp_dir(&format!("prepare-scaling-plain-{dpi}"));
        let (plain_root, plain_balloon) = ghost(plain_temp.path(), Vec::new());

        let zoomed = prepare(&root, &balloon, dpi);
        let plain = prepare(&plain_root, &plain_balloon, dpi * 3 / 2);

        assert_eq!(zoomed.scaling.scaling.shell, DisplayZoom::new(150).unwrap());
        assert_eq!(
            zoomed.placements[0].char_size,
            scaled(k, SCOPE0_W, SCOPE0_H)
        );
        assert_eq!(
            zoomed.placements[1].char_size,
            scaled(k, SCOPE1_W, SCOPE1_H)
        );
        assert_eq!(
            zoomed.placements[0].balloon_size,
            scaled(k, BALLOON0_W, BALLOON0_H)
        );
        assert_eq!(zoomed.placements.len(), plain.placements.len());
        for (z, p) in zoomed.placements.iter().zip(&plain.placements) {
            assert_eq!(
                (
                    z.char_pos,
                    z.char_size,
                    z.balloon_pos,
                    z.balloon_size,
                    z.balloon_offset
                ),
                (
                    p.char_pos,
                    p.char_size,
                    p.balloon_pos,
                    p.balloon_size,
                    p.balloon_offset
                ),
                "scope {}",
                z.scope
            );
        }
    });
}

#[test]
fn remembered_150_sizes_and_positions_from_the_first_frame_at_dpi_96() {
    check_sizes_and_standard_positions(96, ScaleRatio::new(3, 2).unwrap());
}

#[test]
fn remembered_150_sizes_and_positions_from_the_first_frame_at_dpi_144() {
    check_sizes_and_standard_positions(144, ScaleRatio::new(9, 4).unwrap());
}

/// 窓を作ると、席に覚えた設定、窓に採寸の元の大きさと標準の位置の材料がそろう。
fn check_seat_and_window_parts(dpi: u32) {
    with_com_initialized(|| {
        let temp = unique_temp_dir(&format!("prepare-scaling-seed-{dpi}"));
        let (root, balloon) = ghost(temp.path(), remembered_150());
        let prepared = prepare(&root, &balloon, dpi);

        let mut world = World::new();
        let names = GhostSeatNames {
            name: "えも".to_string(),
            sakura_name: "むらさき".to_string(),
        };
        let seat = GhostSeatIndex::allocate(&mut world, names).0;
        spawn_ghost_windows(&mut world, seat, &prepared.placements, &prepared.titles);
        seed_seat_windows_state(
            &mut world,
            seat,
            SeatWindowsSeed {
                clamped: false,
                default_basis: prepared.default_basis,
                sticky_window_raw: None,
                balloon_dontmove: &BTreeSet::new(),
                restored_scopes: &BTreeMap::new(),
                scaling: prepared.scaling,
                raise_on_talk: prepared.raise_on_talk,
                balloon_settled: &prepared.balloon_settled,
            },
        );

        let seat_entity = world.resource::<GhostSeatIndex>().entity(seat).unwrap();
        let on_seat = world.get::<DisplayScaling>(seat_entity).expect("席の設定");
        assert_eq!(on_seat.shell, DisplayZoom::new(150).unwrap());
        assert!(on_seat.balloon_sync);

        let extent = |w: i32, h: i32| NativeExtent {
            w: w as u32,
            h: h as u32,
        };
        let gw = seat_windows(&world, seat).unwrap().clone();
        for (scope, char_extent) in [
            (0, extent(SCOPE0_W, SCOPE0_H)),
            (1, extent(SCOPE1_W, SCOPE1_H)),
        ] {
            let char_window = gw.char_window(scope).unwrap();
            let balloon_window = gw.balloon_window(scope).unwrap();
            let balloon_extent = *world
                .get::<NativeExtent>(balloon_window)
                .expect("バルーンの元の大きさ");
            assert_eq!(world.get::<NativeExtent>(char_window), Some(&char_extent));
            assert_eq!(
                world.get::<StandardSizes>(char_window),
                Some(&StandardSizes {
                    char: char_extent,
                    balloon: balloon_extent,
                })
            );
        }
        assert_eq!(
            world.get::<NativeExtent>(gw.balloon_window(0).unwrap()),
            Some(&extent(BALLOON0_W, BALLOON0_H))
        );
    });
}

#[test]
fn seeding_puts_the_setting_on_the_seat_and_both_sizes_on_the_windows_at_dpi_96() {
    check_seat_and_window_parts(96);
}

#[test]
fn seeding_puts_the_setting_on_the_seat_and_both_sizes_on_the_windows_at_dpi_144() {
    check_seat_and_window_parts(144);
}

/// 下端に付く本体は覚えた下端の中央に新しい大きさで、付かない相方は覚えた左上に出る。
fn check_restored_positions(dpi: u32, k: ScaleRatio) {
    with_com_initialized(|| {
        let temp = unique_temp_dir(&format!("prepare-scaling-restore-{dpi}"));
        let (root, balloon) = ghost(temp.path(), remembered_150());
        let prepared = prepare(&root, &balloon, dpi);
        let desk = MonitorSnapshot {
            work_areas: vec![WA],
        };

        let (merged, _) =
            restore_and_judge(prepared.placements, &load_restored_state(&root), &desk);

        let size0 = scaled(k, SCOPE0_W, SCOPE0_H);
        assert_eq!(merged[0].char_size, size0);
        assert_eq!(
            merged[0].char_pos,
            PointPx {
                x: BOTTOM_CENTER_X - size0.w / 2,
                y: WA.bottom - size0.h,
            }
        );
        assert_eq!(merged[1].char_size, scaled(k, SCOPE1_W, SCOPE1_H));
        assert_eq!(merged[1].char_pos, FREE_TOP_LEFT);
    });
}

#[test]
fn restored_characters_keep_bottom_center_or_top_left_at_dpi_96() {
    check_restored_positions(96, ScaleRatio::new(3, 2).unwrap());
}

#[test]
fn restored_characters_keep_bottom_center_or_top_left_at_dpi_144() {
    check_restored_positions(144, ScaleRatio::new(9, 4).unwrap());
}

#[test]
fn the_standard_offset_base_carries_the_remembered_zoom() {
    with_com_initialized(|| {
        let temp = unique_temp_dir("prepare-scaling-offset-base");
        let (root, balloon) = ghost(temp.path(), remembered_150());
        let prepared = prepare(&root, &balloon, 144);
        for p in &prepared.placements {
            assert_eq!(
                p.balloon_offset_base,
                OffsetBase {
                    offset: p.balloon_offset,
                    dpi: Some(DPI::from_dpi(144, 144)),
                    zoom: DisplayZoom::new(150).unwrap(),
                },
                "scope {}",
                p.scope
            );
        }
    });
}

/// 覚えた「話すときに手前に出る」が準備の結果に載り、同じ席へ据え直すと新しい値に替わる。
#[test]
fn seeding_the_seat_again_replaces_the_remembered_raise_on_talk() {
    with_com_initialized(|| {
        let mut world = World::new();
        let names = GhostSeatNames {
            name: "えも".to_string(),
            sakura_name: "むらさき".to_string(),
        };
        let seat = GhostSeatIndex::allocate(&mut world, names).0;
        let mut first = None;
        for (i, (remembered, expected)) in [(Some("false"), false), (None, true)]
            .into_iter()
            .enumerate()
        {
            let temp = unique_temp_dir(&format!("prepare-raise-on-talk-{i}"));
            let memory = remembered
                .map(|v| (PersistKey::RaiseOnTalk, v.to_string()))
                .into_iter()
                .collect();
            let (root, balloon) = ghost(temp.path(), memory);
            let prepared = prepare(&root, &balloon, 96);
            assert_eq!(prepared.raise_on_talk, expected, "{remembered:?}");

            if i == 0 {
                spawn_ghost_windows(&mut world, seat, &prepared.placements, &prepared.titles);
            }
            seed_seat_windows_state(
                &mut world,
                seat,
                SeatWindowsSeed {
                    clamped: false,
                    default_basis: prepared.default_basis,
                    sticky_window_raw: None,
                    balloon_dontmove: &BTreeSet::new(),
                    restored_scopes: &BTreeMap::new(),
                    scaling: prepared.scaling,
                    raise_on_talk: prepared.raise_on_talk,
                    balloon_settled: &prepared.balloon_settled,
                },
            );
            let setting = seat_raise_on_talk(&world, seat);
            assert_eq!(setting.is_on(), expected, "{remembered:?}");
            first.get_or_insert(setting);
        }
        assert!(
            !first.expect("最初に据えた値").is_on(),
            "据え直しは前に据えた値の持ち手へ届かない"
        );
    });
}
