//! render_surface: 続く失敗の記録の間引き

use super::render::{FailureLog, forget_failures_on_device_lost, note_failure};
use crate::bindings::{E_FAIL, E_INVALIDARG};
use bevy_ecs::prelude::*;

fn entities() -> (Entity, Entity) {
    let mut world = World::new();
    (world.spawn_empty().id(), world.spawn_empty().id())
}

#[test]
fn same_stage_and_hresult_is_reported_once() {
    let (a, _) = entities();
    let mut log = FailureLog::default();
    assert!(
        note_failure(&mut log, a, "composite", E_FAIL),
        "1 回目は error! の番"
    );
    assert!(
        !note_failure(&mut log, a, "composite", E_FAIL),
        "2 回目は debug! の番"
    );
    assert!(
        !note_failure(&mut log, a, "composite", E_FAIL),
        "3 回目も debug! の番"
    );
}

#[test]
fn different_stage_or_hresult_is_reported_again() {
    let (a, _) = entities();
    let mut log = FailureLog::default();
    assert!(note_failure(&mut log, a, "composite", E_FAIL));
    assert!(
        note_failure(&mut log, a, "EndDraw", E_FAIL),
        "段が違えば error!"
    );
    assert!(
        note_failure(&mut log, a, "EndDraw", E_INVALIDARG),
        "HRESULT が違えば error!"
    );
    assert!(
        note_failure(&mut log, a, "EndDraw", E_FAIL),
        "別の失敗で控えが消えた後はまた error!"
    );
}

#[test]
fn success_clears_the_memo() {
    let (a, _) = entities();
    let mut log = FailureLog::default();
    assert!(note_failure(&mut log, a, "composite create", E_FAIL));
    log.remove(&a);
    assert!(
        note_failure(&mut log, a, "composite create", E_FAIL),
        "成功の後はまた error!"
    );
}

#[test]
fn memo_is_per_surface() {
    let (a, b) = entities();
    let mut log = FailureLog::default();
    assert!(note_failure(&mut log, a, "composite", E_FAIL));
    assert!(
        note_failure(&mut log, b, "composite", E_FAIL),
        "別の描画面は別の控え"
    );
    log.remove(&b);
    assert!(
        !note_failure(&mut log, a, "composite", E_FAIL),
        "別の描画面の成功は控えを消さない"
    );
}

#[test]
fn device_loss_clears_the_memo() {
    let (a, b) = entities();
    let mut log = FailureLog::default();
    assert!(note_failure(&mut log, a, "composite", E_FAIL));
    assert!(note_failure(&mut log, b, "EndDraw", E_FAIL));
    forget_failures_on_device_lost(&mut log);
    assert!(
        note_failure(&mut log, a, "composite", E_FAIL),
        "装置を作り直した後の最初の失敗はまた error!"
    );
    assert!(note_failure(&mut log, b, "EndDraw", E_FAIL));
}

// ========== 描き直しの量の記録 ==========

use super::render::{DamageRecord, damage_record, log_damage};
use crate::ecs::graphics::damage::{ComposePlan, FullReason, PartialPlan, RegionShift};
use crate::ecs::graphics::visual::PxRect;
use crate::ecs::test_support::capture_under_filter;

fn px(left: i32, top: i32, right: i32, bottom: i32) -> PxRect {
    PxRect {
        left,
        top,
        right,
        bottom,
    }
}

fn partial_plan() -> PartialPlan {
    PartialPlan {
        rects: vec![px(0, 0, 4, 2), px(0, 8, 4, 10)],
        shifts: vec![RegionShift {
            src: px(0, 2, 4, 10),
            dst: (0, 0),
        }],
        items_redrawn: 3,
        area: 16,
        shift_area: 32,
        exposed_area: 8,
        present_rect: px(0, 0, 4, 10),
    }
}

/// 記録の 1 行を捕まえる（target `wintf::damage` の debug だけを開ける）。
fn line(rec: &DamageRecord) -> String {
    capture_under_filter("wintf::damage=debug", || {
        log_damage("Surface#1", rec, 12, 34)
    })
}

#[test]
fn full_record_has_reason_and_whole_surface() {
    let rec = damage_record(&ComposePlan::Full(FullReason::Scale), 5, (10, 20), None);
    assert_eq!(
        rec,
        DamageRecord {
            mode: "full",
            reason: Some("scale"),
            items_redrawn: 5,
            items: 5,
            area: 200,
            surface_area: 200,
            shift_area: 0,
            exposed_area: 0,
            present_area: 200,
        }
    );
    let log = line(&rec);
    for field in [
        "[render_surface] damage",
        "entity=Surface#1",
        "mode=\"full\"",
        "reason=\"scale\"",
        "items_redrawn=5",
        "items=5",
        "area=200",
        "surface_area=200",
        "shift_area=0",
        "exposed_area=0",
        "present_area=200",
        "compose_us=12",
        "present_us=34",
    ] {
        assert!(log.contains(field), "欄 {field} が無い: {log}");
    }
}

#[test]
fn every_full_reason_is_spelled_in_the_record() {
    for (reason, word) in [
        (FullReason::First, "first"),
        (FullReason::Recreated, "recreated"),
        (FullReason::RootList, "root_list"),
        (FullReason::Scale, "scale"),
        (FullReason::NoPrev, "no_prev"),
        (FullReason::Undecidable, "undecidable"),
        (FullReason::CoversSurface, "covers_surface"),
    ] {
        let log = line(&damage_record(&ComposePlan::Full(reason), 1, (4, 4), None));
        assert!(
            log.contains(&format!("reason=\"{word}\"")),
            "理由 {word} が無い: {log}"
        );
    }
}

#[test]
fn partial_record_splits_shift_and_exposed_area() {
    let plan = partial_plan();
    let rec = damage_record(
        &ComposePlan::Partial(plan.clone()),
        7,
        (4, 10),
        Some(plan.present_rect),
    );
    assert_eq!(
        rec,
        DamageRecord {
            mode: "partial",
            reason: None,
            items_redrawn: 3,
            items: 7,
            area: 16,
            surface_area: 40,
            shift_area: 32,
            exposed_area: 8,
            present_area: 40,
        }
    );
    let log = line(&rec);
    for field in [
        "mode=\"partial\"",
        "items_redrawn=3",
        "items=7",
        "area=16",
        "shift_area=32",
        "exposed_area=8",
    ] {
        assert!(log.contains(field), "欄 {field} が無い: {log}");
    }
    assert!(!log.contains("reason="), "範囲だけに理由は無い: {log}");
    // 前の写しを終えていない回は全面を写す（present_area は描画面の面積）。
    let whole = damage_record(&ComposePlan::Partial(plan), 7, (8, 10), None);
    assert_eq!(whole.present_area, 80);
}

#[test]
fn present_only_record_copies_without_redraw() {
    let rec = damage_record(&ComposePlan::PresentOnly, 4, (10, 10), None);
    assert_eq!(
        (
            rec.mode,
            rec.reason,
            rec.items_redrawn,
            rec.area,
            rec.present_area
        ),
        ("present", None, 0, 0, 100)
    );
    let log = line(&rec);
    assert!(log.contains("mode=\"present\""), "{log}");
    assert!(log.contains("present_area=100"), "{log}");
}

#[test]
fn skip_record_counts_an_undrawn_round() {
    let rec = damage_record(&ComposePlan::Skip, 4, (10, 10), None);
    assert_eq!(
        (rec.mode, rec.items_redrawn, rec.area, rec.present_area),
        ("skip", 0, 0, 0)
    );
    let log = line(&rec);
    assert!(log.contains("mode=\"skip\""), "{log}");
    assert!(log.contains("items=4"), "{log}");
}

#[test]
fn record_is_silent_unless_damage_debug_is_open() {
    let rec = damage_record(&ComposePlan::Skip, 0, (1, 1), None);
    let log = capture_under_filter("info", || log_damage("Surface#1", &rec, 0, 0));
    assert!(
        !log.contains("[render_surface] damage"),
        "info では出ない: {log}"
    );
}

/// 根の変換の選び: 部分の列（`device_px`）は恒等、ほかは配置の拡大（自動で上げた持ち主の描画面に
/// DPI の拡大を二重に掛けない）。
#[test]
fn segment_tree_replays_with_identity_root_transform() {
    use super::render::replay_transform;
    use crate::ecs::graphics::DrawTree;
    use crate::ecs::layout::GlobalArrangement;
    use windows_numerics::Matrix3x2;
    let global = GlobalArrangement {
        transform: Matrix3x2::scale(1.25, 1.25) * Matrix3x2::translation(7.0, 3.0),
        ..Default::default()
    };
    let scale = Matrix3x2::scale(1.25, 1.25);
    let root_tree = DrawTree::default();
    let segment = DrawTree {
        device_px: true,
        ..Default::default()
    };
    assert_eq!(
        replay_transform(&global, None, None),
        scale,
        "命令の列だけの持ち主"
    );
    assert_eq!(
        replay_transform(&global, Some(&root_tree), None),
        scale,
        "根の木"
    );
    assert_eq!(
        replay_transform(&global, Some(&segment), None),
        Matrix3x2::identity(),
        "部分の列は恒等"
    );
}

mod prepare {
    use super::super::render::prepare_composite;
    use crate::ecs::graphics::composite::SurfaceComposite;
    use crate::ecs::graphics::visual::emit_test_support::warp_dc;
    use crate::ecs::graphics::{SurfaceCompositePool, SurfaceGraphics};

    #[test]
    fn empty_surface_takes_a_container_of_the_same_dc_from_the_pool() {
        let dc = warp_dc();
        let mut pool = SurfaceCompositePool::default();
        let pooled = SurfaceComposite::new(&dc, (8, 8)).unwrap();
        let bitmap = pooled.bitmap().clone();
        pool.put(pooled);
        let mut surface = SurfaceGraphics::default();
        let got = prepare_composite(&mut surface, Some(&mut pool), &dc, (6, 4)).unwrap();
        assert_eq!(got.bitmap(), &bitmap, "共有の控えの入れ物を使い回す");
        assert_eq!(got.size(), (6, 4));
        assert!(pool.items().is_empty());
    }

    #[test]
    fn container_of_another_dc_is_not_used() {
        let (dc, other) = (warp_dc(), warp_dc());
        let mut pool = SurfaceCompositePool::default();
        let pooled = SurfaceComposite::new(&other, (8, 8)).unwrap();
        let bitmap = pooled.bitmap().clone();
        pool.put(pooled);
        let mut surface = SurfaceGraphics::default();
        let got = prepare_composite(&mut surface, Some(&mut pool), &dc, (6, 4)).unwrap();
        assert_ne!(got.bitmap(), &bitmap, "較正: ほかの DC の入れ物は作り直す");
        assert!(got.made_by(&dc));
        let without_pool = prepare_composite(&mut surface, None, &dc, (6, 4)).unwrap();
        assert!(without_pool.made_by(&dc), "控えが無くても作る");
    }
}

/// 負の倍率: 外接枠・描画面の大きさ・描画面の中で裏返した絵（WARP）。
mod mirror {
    use super::super::init::calculate_surface_size_from_global_arrangement;
    use super::super::render::replay_transform;
    use crate::ecs::graphics::DrawCommand;
    use crate::ecs::graphics::composite::{SurfaceComposite, compose_planned};
    use crate::ecs::graphics::damage::{ComposePlan, FullReason};
    use crate::ecs::graphics::visual::Visual;
    use crate::ecs::graphics::visual::emit_test_support::*;
    use crate::ecs::layout::{Arrangement, GlobalArrangement, LayoutScale, Size};
    use bevy_ecs::hierarchy::ChildOf;
    use bevy_ecs::prelude::*;
    use windows_numerics::Matrix3x2;

    const W: u32 = 40;
    const H: u32 = 20;

    fn global(sx: f32, sy: f32) -> GlobalArrangement {
        GlobalArrangement::default()
            * Arrangement {
                scale: LayoutScale { x: sx, y: sy },
                size: Size {
                    width: 32.0,
                    height: 16.0,
                },
                ..Default::default()
            }
    }

    /// 32×16 の根の左上に赤、右下に青（左右・上下のどちらにも対称でない）。
    fn tree(world: &mut World) -> (Entity, Entity) {
        let root = world
            .spawn((Visual::default(), at(0.0, 0.0, 32.0, 16.0)))
            .id();
        let red = world
            .spawn((
                Visual::default(),
                at(2.0, 2.0, 6.0, 6.0),
                solid(rect(0.0, 0.0, 6.0, 6.0), RED),
                ChildOf(root),
            ))
            .id();
        world.spawn((
            Visual::default(),
            at(20.0, 9.0, 5.0, 4.0),
            solid(rect(0.0, 0.0, 5.0, 4.0), BLUE),
            ChildOf(root),
        ));
        (root, red)
    }

    fn full(g: &GlobalArrangement, commands: &[DrawCommand]) -> Pixels {
        let dc = warp_dc();
        let size = calculate_surface_size_from_global_arrangement(g).expect("描画面ができる");
        let mut slot = Some(SurfaceComposite::new(&dc, size).unwrap());
        let (plan, _) = compose_planned(
            &mut slot,
            &dc,
            Some(FullReason::First),
            replay_transform(g, None, None),
            None,
            commands,
            size,
        )
        .unwrap();
        assert_eq!(plan, ComposePlan::Full(FullReason::First));
        Pixels {
            width: size.0,
            bytes: slot.unwrap().read_all(warp_device()).unwrap(),
        }
    }

    #[test]
    fn negative_axis_replays_with_a_flip_inside_the_surface() {
        assert_eq!(
            replay_transform(&global(-1.25, 1.25), None, None),
            Matrix3x2 {
                m11: -1.25,
                m12: 0.0,
                m21: 0.0,
                m22: 1.25,
                m31: 40.0,
                m32: 0.0,
            }
        );
        assert_eq!(
            replay_transform(&global(1.25, -1.25), None, None),
            Matrix3x2 {
                m11: 1.25,
                m12: 0.0,
                m21: 0.0,
                m22: -1.25,
                m31: 0.0,
                m32: 20.0,
            }
        );
    }

    #[test]
    fn zero_axis_makes_no_surface() {
        assert_eq!(
            calculate_surface_size_from_global_arrangement(&global(0.0, 1.25)),
            None
        );
        assert_eq!(
            calculate_surface_size_from_global_arrangement(&global(-1.25, 0.0)),
            None
        );
    }

    #[test]
    fn negative_scale_draws_the_mirrored_picture_in_the_same_box() {
        let mut world = World::new();
        let (root, _) = tree(&mut world);
        let commands = tree_commands(&mut world, root, None);
        let upright_g = global(1.25, 1.25);
        let upright = full(&upright_g, &commands);
        for (sx, sy) in [(-1.25f32, 1.25f32), (1.25, -1.25), (-1.25, -1.25)] {
            let g = global(sx, sy);
            assert!(
                g.bounds.left <= g.bounds.right && g.bounds.top <= g.bounds.bottom,
                "倍率 ({sx}, {sy}) の外接枠が裏返っていない: {:?}",
                g.bounds
            );
            assert_eq!(g.bounds, upright_g.bounds, "正の倍率と同じ外接枠");
            let got = full(&g, &commands);
            assert_eq!(got.width, W);
            let mut differs = false;
            for y in 0..H {
                for x in 0..W {
                    let mx = if sx < 0.0 { W - 1 - x } else { x };
                    let my = if sy < 0.0 { H - 1 - y } else { y };
                    pixel_near(&got, upright.at(mx, my), x, y);
                    differs |= got.at(x, y) != upright.at(x, y);
                }
            }
            assert!(differs, "較正: 倍率 ({sx}, {sy}) の絵は裏返す前と違う");
        }
    }

    /// 裏返した描画面の範囲だけの描き直しが、全部の描き直しと同じ画素になる。
    #[test]
    fn mirrored_partial_redraw_matches_full() {
        let mut world = World::new();
        let (root, red) = tree(&mut world);
        let mut frames = TreeFrames::new(&mut world);
        let g = global(-1.25, 1.25);
        let size = calculate_surface_size_from_global_arrangement(&g).unwrap();
        let dc = warp_dc();
        let mut slot = Some(SurfaceComposite::new(&dc, size).unwrap());
        let before = frames.commands(&mut world, root, None);
        let root_transform = replay_transform(&g, None, None);
        compose_planned(
            &mut slot,
            &dc,
            Some(FullReason::First),
            root_transform,
            None,
            &before,
            size,
        )
        .unwrap();
        slot.as_mut().unwrap().mark_presented();
        world.entity_mut(red).insert(at(5.0, 4.0, 6.0, 6.0));
        let now = frames.commands(&mut world, root, None);
        let (plan, _) =
            compose_planned(&mut slot, &dc, None, root_transform, None, &now, size).unwrap();
        assert!(
            matches!(plan, ComposePlan::Partial(_)),
            "範囲だけの描き直し: {plan:?}"
        );
        let got = slot.unwrap().read_all(warp_device()).unwrap();
        assert!(got == full(&g, &now).bytes, "全部の描き直しと同じ画素");
    }
}
