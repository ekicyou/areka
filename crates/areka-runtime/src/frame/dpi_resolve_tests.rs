//! 画面を移って、合計の上限でキャラクターとバルーンの描く倍率の変わり方が違ったときの、標準の位置の解き直しの決定論テスト。

use std::collections::BTreeMap;
use std::sync::mpsc::channel;

use areka_emo_present::DisplayZoom;
use areka_emo_present::presenter::NativeExtent;
use areka_placement::display_scaling::{DisplayScaling, seat_display_scaling};
use areka_placement::follow::{OffsetRescale, on_balloon_drag, rescale_follow_offset};
use areka_placement::reseed::apply_shell_descript;
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::resolver::PointPx;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatStateForTest, seat_windows};
use wintf::ecs::drag::DragEvent;
use wintf::ecs::pointer::Phase;
use wintf::ecs::{DPI, Point, WindowPos};

use super::super::display_scaling_test_support::FakeZoomPresenter;
use super::super::test_support::{FakeReports, FrameHarness, placement_basis, pos_of, size_of};
use super::super::transition_test_support::{follow_of, settle_at};
use crate::scaling_write::ScalingChange;

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const BALLOON_WIDTH: i32 = 300;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

/// DPI 96・100% に落ち着き、`standard` なら全スコープのバルーンを標準の位置に据え（でなければ利用者が動かしたまま）、
/// 表示倍率を `shell` にした席と、その表示層。
fn at_96(shell: u16, balloon_sync: bool, standard: bool) -> (FrameHarness, FakeZoomPresenter) {
    let mut harness = FrameHarness::new();
    harness.world.put_first_seat_state(DisplayScaling {
        balloon_sync,
        ..DisplayScaling::default()
    });
    settle_at(&mut harness, &mut FakeReports::default(), 96);
    harness
        .world
        .put_first_seat_state(placement_basis(BTreeMap::new(), 2));
    for scope in harness.scopes().to_vec() {
        let balloon = harness.balloon_window(scope);
        let mut window_pos = harness.world.get_mut::<WindowPos>(balloon).expect("窓");
        if let Some(size) = window_pos.size.as_mut() {
            size.width = BALLOON_WIDTH;
        }
        for window in [harness.char_window(scope), harness.balloon_window(scope)] {
            let size = size_of(&harness.world, window).expect("窓の大きさ");
            harness.world.entity_mut(window).insert(NativeExtent {
                w: size.width as u32,
                h: size.height as u32,
            });
        }
    }
    if standard {
        resolve_standard_again(&mut harness);
    }
    let mut fake = FakeZoomPresenter::of(&harness);
    if shell != 100 {
        let (tx, rx) = channel();
        tx.send(ScalingChange::Shell(zoom(shell))).expect("受け口");
        harness.advance_frame();
        harness.run_display_scaling_phase(&mut fake, &rx);
    }
    let _ = harness.drain_writes();
    (harness, fake)
}

/// 窓の今の大きさから、シェルの差し替えと同じ道で全スコープの標準の位置を解き直す。
fn resolve_standard_again(harness: &mut FrameHarness) {
    let basis = harness
        .world
        .first_seat_state::<DefaultPlacementBasis>()
        .cloned()
        .expect("材料");
    let windows = seat_windows(&harness.world, SEAT).cloned().expect("席の窓");
    apply_shell_descript(
        &mut harness.world,
        &windows,
        &basis.source,
        &basis.balloon,
        &[],
    );
}

fn move_to(harness: &mut FrameHarness, fake: &mut FakeZoomPresenter, dpi: u16) {
    harness.set_monitor_table_for_dpi(dpi);
    harness.set_window_dpi(dpi);
    harness.advance_frame();
    harness.run_placement_phases(fake);
}

fn offsets(harness: &FrameHarness) -> Vec<PointPx> {
    harness
        .scopes()
        .iter()
        .map(|&scope| follow_of(harness, scope).offset())
        .collect()
}

/// 今のずれの基準から、DPI `dpi` へ比だけで付け直した値（今の DPI の相の動き）。
fn by_ratio_to(harness: &FrameHarness, dpi: u16) -> Vec<PointPx> {
    let scaling = seat_display_scaling(&harness.world, SEAT);
    harness
        .scopes()
        .iter()
        .map(|&scope| {
            let follow = follow_of(harness, scope);
            let shell = scaling.zooms(scope as u32).shell;
            match rescale_follow_offset(&follow.base(), DPI::from_dpi(dpi, dpi), shell) {
                OffsetRescale::Rescaled { offset, .. } | OffsetRescale::Anchored { offset, .. } => {
                    offset
                }
                OffsetRescale::Unchanged => follow.base().offset,
                OffsetRescale::Unresolved { reason } => panic!("比を組めない: {reason:?}"),
            }
        })
        .collect()
}

#[test]
fn at_400_unsynced_an_unmoved_balloon_follows_the_balloon_size_across_screens() {
    let (mut harness, mut fake) = at_96(400, false, true);
    let at_96_offsets = offsets(&harness);
    assert_eq!(
        at_96_offsets[0].x, -BALLOON_WIDTH,
        "前提: バルーンはキャラクターの左に接する"
    );

    move_to(&mut harness, &mut fake, 192);
    let at_192 = offsets(&harness);
    assert_eq!(
        at_192[0].x,
        -2 * BALLOON_WIDTH,
        "バルーンが 2 倍になった分だけずれる"
    );
    resolve_standard_again(&mut harness);
    assert_eq!(at_192, offsets(&harness), "192 で起動した位置");

    move_to(&mut harness, &mut fake, 96);
    assert_eq!(offsets(&harness), at_96_offsets, "96 へ戻ると元のずれ");
}

/// 利用者がスコープ `scope` のバルーンを右下へずらした形にする（単独ドラッグのハンドラを本番の引数で呼ぶ）。
fn drag_balloon(harness: &mut FrameHarness, scope: usize) {
    let balloon = harness.balloon_window(scope);
    let at = pos_of(&harness.world, balloon).expect("バルーンの位置");
    harness
        .world
        .get_mut::<WindowPos>(balloon)
        .expect("窓")
        .position = Some(Point {
        x: at.x + 30,
        y: at.y + 20,
    });
    let ev = Phase::Bubble(DragEvent {
        target: balloon,
        start_position: Point::new(0, 0),
        position: Point::new(0, 0),
        timestamp: std::time::Instant::now(),
    });
    assert!(!on_balloon_drag(&mut harness.world, balloon, balloon, &ev));
}

#[test]
fn at_400_unsynced_a_balloon_the_user_moved_changes_only_by_the_ratio() {
    let (mut harness, mut fake) = at_96(400, false, true);
    drag_balloon(&mut harness, 0);
    let by_ratio = by_ratio_to(&harness, 192);

    move_to(&mut harness, &mut fake, 192);
    let at_192 = offsets(&harness);
    assert_eq!(at_192[0], by_ratio[0], "利用者がずらした物は比だけ");
    assert_ne!(at_192[1], by_ratio[1], "動かしていない物は比だけでない");

    resolve_standard_again(&mut harness);
    assert_eq!(
        at_192[1],
        offsets(&harness)[1],
        "動かしていない物は 192 で起動した位置"
    );
}

#[test]
fn moves_without_different_cap_keep_the_dpi_ratio_behaviour() {
    // (表示倍率, 連携, 移る先の DPI): 100% 以下・連携の入・上限に掛からない移り。
    for (shell, sync, dpi) in [
        (50, false, 192),
        (100, false, 192),
        (400, true, 192),
        (150, false, 144),
    ] {
        let (mut harness, mut fake) = at_96(shell, sync, true);
        let expected = by_ratio_to(&harness, dpi);

        move_to(&mut harness, &mut fake, dpi);

        assert_eq!(
            offsets(&harness),
            expected,
            "shell={shell} sync={sync} dpi={dpi}"
        );
    }
}
