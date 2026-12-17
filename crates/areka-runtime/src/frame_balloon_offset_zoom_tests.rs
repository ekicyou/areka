//! ずれの付け直しが席の表示倍率と今の DPI の 2 つで計算され、値が変われば大きさが変わらなくてもバルーンが寄る檻。

use areka_emo_present::DisplayZoom;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::follow::{BalloonFollow, OffsetBase};
use areka_placement::resolver::PointPx;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};

use super::balloon_offset_follow::{OffsetFollowOutcome, rescale_balloon_follow_offset};
use super::shared_test_support::BASE_OFFSETS;
use super::test_support::{FakeReports, FrameHarness};
use super::transition_test_support::{offset_of, settle_at, transition_to, window_pos_of};
use super::*;
use wintf::ecs::DPI;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

fn set_seat_zoom(harness: &mut FrameHarness, percent: u16) {
    let seat = harness
        .world
        .resource::<GhostSeatIndex>()
        .entity(GhostSeatId::FIRST)
        .expect("席の entity");
    harness.world.entity_mut(seat).insert(DisplayScaling {
        shell: zoom(percent),
        ..DisplayScaling::default()
    });
}

fn balloon_offset_on_screen(harness: &FrameHarness, scope: usize) -> PointPx {
    let c = window_pos_of(harness, harness.char_window(scope));
    let b = window_pos_of(harness, harness.balloon_window(scope));
    PointPx {
        x: b.x - c.x,
        y: b.y - c.y,
    }
}

#[test]
fn a_remembered_base_takes_only_the_zoom_difference_and_reports_a_change() {
    let mut world = World::new();
    let balloon = world.spawn_empty().id();
    let base = OffsetBase::unpinned(PointPx { x: -200, y: 30 });
    let char_window = world
        .spawn((BalloonFollow::new(balloon, base), DPI::from_dpi(96, 96)))
        .id();

    let outcome = rescale_balloon_follow_offset(&mut world, char_window, 0, zoom(150));

    assert_eq!(outcome, OffsetFollowOutcome::Changed);
    let follow = world.get::<BalloonFollow>(char_window).expect("追従");
    assert_eq!(follow.offset(), PointPx { x: -300, y: 45 });
    assert_eq!(
        follow.base(),
        OffsetBase {
            dpi: Some(DPI::from_dpi(96, 96)),
            ..base
        }
    );
}

#[test]
fn the_seat_zoom_moves_the_balloon_even_when_no_size_changes() {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    set_seat_zoom(&mut harness, 150);
    harness.set_monitor_sources_for_dpi(96);
    harness.set_monitor_table_for_dpi(96);
    harness.set_window_dpi(96);
    harness.advance_frame();
    harness.run_placement_phases(&mut source);

    let expected = [PointPx { x: -618, y: -38 }, PointPx { x: 428, y: -29 }];
    for scope in harness.scopes().to_vec() {
        assert_eq!(offset_of(&harness, scope), expected[scope], "scope {scope}");
        assert_eq!(
            balloon_offset_on_screen(&harness, scope),
            expected[scope],
            "scope {scope}: バルーンが新しいずれの所へ寄っていない"
        );
    }
}

#[test]
fn a_dpi_move_uses_the_seat_zoom_against_the_base_zoom() {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, 96);
    assert_eq!(offset_of(&harness, 0), BASE_OFFSETS[0]);
    set_seat_zoom(&mut harness, 150);

    transition_to(&mut harness, &mut source, 144);

    assert_eq!(offset_of(&harness, 0), PointPx { x: -927, y: -56 });
    assert_eq!(offset_of(&harness, 1), PointPx { x: 641, y: -43 });
}
