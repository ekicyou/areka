//! 起動・並び・吸い付き・寄せ・見える範囲・大きさと倍率と作業領域の変化で、キャラクターとバルーンの
//! 立つ矩形が、窓の余白の有無と幅で変わらないこと。

use std::collections::BTreeMap;

use areka_placement::follow::Anchored;
use areka_placement::reset_pos::reset_window_positions;
use areka_placement::resolver::{Anchor, RectPx};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatStateForTest as _;
use wintf::ecs::{InsetsPx, RectI};

use crate::frame::display_scaling_boot_test_support::{Material, boot};
use crate::frame::shared_test_support::{
    HIGH_DPI, HIGH_SIZE_0, HIGH_SIZE_1, LOW_DPI, LOW_SIZE_0, LOW_SIZE_1, boot_remembered_at,
    change_scale, char_width, char_x, high_sizes, low_sizes, sizes,
};
use crate::frame::test_support::{
    FakeReports, FrameHarness, SPAWN_SIZE_1, placement_basis, s2_monitors_with_work_area,
    s2_taskbar_hidden_work_area, s2_work_area_for_dpi,
};
use crate::overflow_parity_test_support::{Desk, Step, same_with_every_margin, step};
use crate::target_map::{balloon_target, shell_target};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

/// 起動の直後（最初の面を出す前）の 2 体を引き取る。
fn just_spawned(margin: InsetsPx) -> (FrameHarness, Desk) {
    let mut harness = FrameHarness::new();
    harness.set_monitor_sources_for_dpi(LOW_DPI);
    harness.set_monitor_table_for_dpi(LOW_DPI);
    harness
        .world
        .put_first_seat_state(placement_basis(BTreeMap::new(), 2));
    let mut desk = Desk::adopt(&mut harness.world, margin);
    desk.settle(&mut harness.world, "窓を作る");
    (harness, desk)
}

/// 配置の相を 1 フレーム回して `name` で控える。
fn frame(harness: &mut FrameHarness, desk: &mut Desk, name: &str) {
    harness.advance_frame();
    harness.run_placement_phases(&mut FakeReports::default());
    desk.settle(&mut harness.world, name);
}

fn gap(step: &Step) -> i32 {
    step.character(0).left - step.character(1).right
}

#[test]
fn a_start_an_arrangement_and_a_snapping_drag_stand_the_same_with_every_margin() {
    let work = s2_work_area_for_dpi(LOW_DPI);
    let steps = same_with_every_margin(|margin| {
        let (mut harness, mut desk) = just_spawned(margin);
        harness.run_resnap(&low_sizes());
        desk.settle(&mut harness.world, "初めの表示");
        harness.run_chain_finalize(&low_sizes());
        desk.settle(&mut harness.world, "起動の並べ");
        let partner = harness.char_window(1);
        desk.drag(&mut harness.world, partner, (-300, -170));
        desk.settle(&mut harness.world, "相方を浮かせて離す");
        assert!(reset_window_positions(&mut harness.world, SEAT));
        desk.settle(&mut harness.world, "並べ直し");
        desk.finish()
    });
    assert_ne!(
        gap(step(&steps, "初めの表示")),
        0,
        "前提: 並べる前は隙間がある"
    );
    assert_eq!(gap(step(&steps, "起動の並べ")), 0);
    let dropped = step(&steps, "相方を浮かせて離す");
    assert_eq!(gap(dropped), 300, "横には動いた");
    assert_eq!(dropped.character(1).bottom, work.bottom, "下端に吸い付く");
    assert_eq!(gap(step(&steps, "並べ直し")), 0);
}

/// 隙間なく並べると作業領域を出る相方は、反対の側へ回り、どちらにも入らなければ端へ寄る。
#[test]
fn a_partner_kept_in_the_work_area_stands_the_same_with_every_margin() {
    let work = s2_work_area_for_dpi(LOW_DPI);
    let wide = (1100, LOW_SIZE_1.1);
    let middle = (work.left + work.right - LOW_SIZE_0.0 as i32) / 2;
    for (body_left, partner) in [(work.left + 40, LOW_SIZE_1), (middle, wide)] {
        let shown = sizes(LOW_SIZE_0, partner);
        let steps = same_with_every_margin(|margin| {
            let (mut harness, mut desk) = just_spawned(margin);
            harness.run_resnap(&shown);
            desk.settle(&mut harness.world, "初めの表示");
            let body = harness.char_window(0);
            let by = body_left - char_x(&harness, 0);
            desk.drag(&mut harness.world, body, (by, 0));
            desk.settle(&mut harness.world, "本体を動かす");
            harness.run_chain_finalize(&shown);
            desk.settle(&mut harness.world, "起動の並べ");
            desk.finish()
        });
        let placed = step(&steps, "起動の並べ");
        let (body, beside) = (placed.character(0), placed.character(1));
        assert!(
            body.left - (partner.0 as i32) < work.left,
            "前提: 隙間なく左に並べると作業領域を出る"
        );
        let want = if partner == wide {
            work.left
        } else {
            body.right
        };
        assert_eq!(beside.left, want, "相方の大きさ {partner:?}");
    }
}

/// 左の端に少しだけ残して置いた本体が、小さい面に替わって見えなくなるところを、見える所へ戻す。
#[test]
fn a_window_kept_in_sight_stands_the_same_with_every_margin() {
    let work = s2_work_area_for_dpi(LOW_DPI);
    let steps = same_with_every_margin(|margin| {
        let (mut harness, mut desk) = just_spawned(margin);
        let body = harness.char_window(0);
        let width = char_width(&harness, 0);
        let by = work.left + 20 - width - char_x(&harness, 0);
        desk.drag(&mut harness.world, body, (by, 0));
        desk.settle(&mut harness.world, "左の端に少し残す");
        harness.run_resnap(&sizes((300, 600), SPAWN_SIZE_1));
        desk.settle(&mut harness.world, "小さい面");
        desk.finish()
    });
    let left = step(&steps, "左の端に少し残す").character(0);
    assert_eq!(left.right, work.left + 20);
    let center = (left.left + left.right) / 2;
    assert!(
        center + 150 < work.left,
        "前提: 下端の中央を保つだけでは見えなくなる"
    );
    assert_eq!(step(&steps, "小さい面").character(0).left, work.left);
}

#[test]
fn every_edge_follows_its_work_area_the_same_with_every_margin() {
    let visible = s2_work_area_for_dpi(LOW_DPI);
    let hidden = s2_taskbar_hidden_work_area(LOW_DPI);
    let cases = [
        (Anchor::Bottom, hidden),
        (
            Anchor::Top,
            RectPx {
                top: visible.top + 48,
                ..hidden
            },
        ),
        (
            Anchor::Left,
            RectPx {
                left: visible.left + 48,
                ..hidden
            },
        ),
        (
            Anchor::Right,
            RectPx {
                right: visible.right - 48,
                ..hidden
            },
        ),
    ];
    for (anchor, moved) in cases {
        let steps = same_with_every_margin(|margin| {
            let (mut harness, mut desk) = just_spawned(margin);
            let partner = harness.char_window(1);
            harness.world.entity_mut(partner).insert(Anchored(anchor));
            desk.drag(&mut harness.world, partner, (90, -260));
            desk.settle(&mut harness.world, "端に付ける");
            harness.set_monitor_table(s2_monitors_with_work_area(LOW_DPI, moved));
            frame(&mut harness, &mut desk, "タスクバーを移す");
            desk.finish()
        });
        let edge = |at: RectI, area: RectPx| match anchor {
            Anchor::Top => (at.top, area.top),
            Anchor::Left => (at.left, area.left),
            Anchor::Right => (at.right, area.right),
            _ => (at.bottom, area.bottom),
        };
        for (name, area) in [("端に付ける", visible), ("タスクバーを移す", moved)] {
            let (got, want) = edge(step(&steps, name).character(1), area);
            assert_eq!(got, want, "{anchor:?}・{name}");
        }
    }
}

#[test]
fn surface_sizes_and_monitor_scales_stand_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let mut harness = FrameHarness::new();
        let mut source = FakeReports::default();
        boot_remembered_at(&mut harness, &mut source, LOW_DPI, LOW_SIZE_0, LOW_SIZE_1);
        let mut desk = Desk::adopt(&mut harness.world, margin);
        desk.settle(&mut harness.world, "100%");
        harness.run_resnap(&sizes((501, 611), LOW_SIZE_1));
        desk.settle(&mut harness.world, "サーフェスの大きさ");
        harness.run_resnap(&low_sizes());
        desk.settle(&mut harness.world, "サーフェスを戻す");

        change_scale(
            &mut harness,
            &mut source,
            HIGH_DPI,
            HIGH_SIZE_0,
            HIGH_SIZE_1,
        );
        desk.scale_margin(&mut harness.world, 2, 1);
        desk.settle(&mut harness.world, "200%");
        harness.run_chain_realign(&high_sizes());
        desk.settle(&mut harness.world, "200% の並べ直し");
        change_scale(&mut harness, &mut source, LOW_DPI, LOW_SIZE_0, LOW_SIZE_1);
        desk.scale_margin(&mut harness.world, 1, 2);
        harness.run_chain_realign(&low_sizes());
        desk.settle(&mut harness.world, "100% へ戻す");
        desk.finish()
    });
    let first = step(&steps, "100%").character(0);
    let grown = step(&steps, "サーフェスの大きさ").character(0);
    assert_eq!(
        (grown.right - grown.left, grown.bottom),
        (501, first.bottom)
    );
    assert_eq!(
        step(&steps, "サーフェスを戻す").character(0).bottom,
        first.bottom
    );
    let high = step(&steps, "200% の並べ直し");
    assert_eq!(
        high.character(0).right - high.character(0).left,
        HIGH_SIZE_0.0 as i32
    );
    assert_eq!(
        high.character(0).bottom,
        s2_work_area_for_dpi(HIGH_DPI).bottom
    );
    assert_eq!((gap(high), gap(step(&steps, "100% へ戻す"))), (0, 0));
}

/// 本番の起動の準備から組んだ席で、表示倍率・面・モニタの倍率・見えていない間の倍率を変える。
#[test]
fn a_booted_ghost_whose_zoom_changes_stands_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let mut seat = boot(&Material::default(), 100, 96);
        let mut desk = Desk::adopt(&mut seat.world, margin);
        desk.settle(&mut seat.world, "起動");
        seat.change_zoom(150);
        desk.scale_margin(&mut seat.world, 3, 2);
        desk.settle(&mut seat.world, "表示の倍率 150%");
        seat.show_char_face(0, (509, 761));
        desk.settle(&mut seat.world, "別の大きさの面");
        seat.move_to_dpi(144);
        desk.scale_margin(&mut seat.world, 3, 2);
        desk.settle(&mut seat.world, "モニタの倍率 150%");
        seat.hide(&[shell_target(0), balloon_target(0)]);
        seat.change_zoom(100);
        desk.settle(&mut seat.world, "隠れている間の表示の倍率");
        seat.show(&[shell_target(0), balloon_target(0)]);
        desk.scale_margin(&mut seat.world, 2, 3);
        desk.settle(&mut seat.world, "もう一度見せる");
        desk.finish()
    });
    let width = |name: &str| {
        let at = step(&steps, name).character(0);
        at.right - at.left
    };
    assert_eq!(width("別の大きさの面"), (509 * 3 + 1) / 2);
    assert!(width("モニタの倍率 150%") > width("別の大きさの面"));
    assert!(width("隠れている間の表示の倍率") < width("モニタの倍率 150%"));
    let ground = step(&steps, "起動").character(0).bottom;
    assert!(steps.iter().all(|s| s.character(0).bottom == ground));
}
