use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, channel};

use areka_emo_present::{DisplayZoom, ScaleRatio, TargetId};
use areka_placement::descript_window_keys::{BalloonSyncScale, read_balloon_syncscale};
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatStateForTest;
use areka_sylphya::WriteOutcome;
use bevy_ecs::entity::Entity;
use wintf::ecs::SizeI;

use super::super::display_scaling_test_support::FakeZoomPresenter;
use super::super::scale_notice::plan_scale_notices;
use super::super::shared_test_support::wiring;
use super::super::test_support::{FakeReports, FrameHarness, capture_logs, size_of};
use super::super::transition_test_support::settle_at;
use super::super::{balloon_target, shell_target};
use super::{relink_after_shell_switch, run_display_scaling_phase};
use crate::scaling_write::{ScalingChange, notify_if_written};

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

fn ratio(num: u32, den: u32) -> ScaleRatio {
    ScaleRatio::new(num, den).expect("0 でない")
}

fn notices(changes: &[ScalingChange]) -> Receiver<ScalingChange> {
    let (tx, rx) = channel();
    for change in changes {
        tx.send(*change).expect("受け口は生きている");
    }
    rx
}

/// DPI 96 に落ち着いたハーネスと、その窓の大きさを元の大きさにした偽の表示層。
fn settled_with(scaling: DisplayScaling) -> (FrameHarness, FakeZoomPresenter) {
    let mut harness = FrameHarness::new();
    harness.world.put_first_seat_state(scaling);
    settle_at(&mut harness, &mut FakeReports::default(), 96);
    let fake = FakeZoomPresenter::of(&harness);
    (harness, fake)
}

fn settled() -> (FrameHarness, FakeZoomPresenter) {
    settled_with(DisplayScaling::default())
}

fn windows_of(harness: &FrameHarness) -> Vec<(TargetId, Entity)> {
    let mut out = Vec::new();
    for scope in harness.scopes().to_vec() {
        let id = u32::try_from(scope).expect("小さいスコープ");
        out.push((shell_target(id), harness.char_window(scope)));
        out.push((balloon_target(id), harness.balloon_window(scope)));
    }
    out
}

fn expected_size(fake: &FakeZoomPresenter, target: TargetId, scale: ScaleRatio) -> SizeI {
    let (w, h) = fake.target(target).native;
    let (w, h) = scale.scaled_extent(w, h);
    SizeI::new(w as i32, h as i32)
}

fn seat_scaling(harness: &FrameHarness) -> DisplayScaling {
    harness
        .world
        .first_seat_state::<DisplayScaling>()
        .cloned()
        .expect("席の表示倍率")
}

#[test]
fn raising_to_150_redraws_and_resizes_every_window_in_one_frame_keeping_the_bottom_center() {
    let (mut harness, mut fake) = settled();
    let grounds: Vec<_> = harness
        .scopes()
        .iter()
        .map(|&scope| harness.ground_point(scope))
        .collect();
    let rx = notices(&[ScalingChange::Shell(zoom(150))]);

    let logs = capture_logs(|| {
        harness.advance_frame();
        harness.run_display_scaling_phase(&mut fake, &rx);
    });

    assert_eq!(
        fake.redraws,
        vec![
            shell_target(0),
            shell_target(1),
            balloon_target(0),
            balloon_target(1)
        ],
        "キャラクターを全部、その後にバルーンの順で 1 回ずつ描き直す"
    );
    for (target, window) in windows_of(&harness) {
        assert_eq!(fake.target(target).zoom, zoom(150), "{target:?}");
        assert_eq!(fake.target(target).applied, ratio(3, 2), "{target:?}");
        assert_eq!(
            size_of(&harness.world, window),
            Some(expected_size(&fake, target, ratio(3, 2))),
            "{target:?}: 絵と窓の大きさがそろっていない"
        );
    }
    for (scope, before) in harness.scopes().iter().zip(grounds) {
        assert_eq!(harness.ground_point(*scope), before, "scope {scope}");
    }
    assert_eq!(seat_scaling(&harness).shell, zoom(150));
    let changed: Vec<_> = logs
        .iter()
        .filter(|line| line.contains("display_scaling_changed"))
        .collect();
    assert_eq!(changed.len(), 1, "{logs:#?}");
    assert!(changed[0].starts_with("level=INFO "), "{}", changed[0]);
    assert!(changed[0].contains("shell_after=150"), "{}", changed[0]);
}

#[test]
fn with_balloon_sync_off_the_balloons_are_left_untouched() {
    let (mut harness, mut fake) = settled_with(DisplayScaling {
        balloon_sync: false,
        ..DisplayScaling::default()
    });
    let balloon_sizes: Vec<_> = harness
        .scopes()
        .iter()
        .map(|&scope| size_of(&harness.world, harness.balloon_window(scope)))
        .collect();
    let rx = notices(&[ScalingChange::Shell(zoom(150))]);

    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &rx);

    assert_eq!(fake.redraws, vec![shell_target(0), shell_target(1)]);
    assert!(fake.hidden_resizes.is_empty());
    for (scope, before) in harness.scopes().to_vec().into_iter().zip(balloon_sizes) {
        let target = balloon_target(u32::try_from(scope).expect("小さいスコープ"));
        assert_eq!(fake.target(target).zoom, DisplayZoom::FULL);
        assert_eq!(fake.target(target).applied, ScaleRatio::ONE);
        assert_eq!(
            size_of(&harness.world, harness.balloon_window(scope)),
            before
        );
    }
}

#[test]
fn the_same_value_does_not_redraw() {
    let (mut harness, mut fake) = settled();
    let rx = notices(&[ScalingChange::Shell(DisplayZoom::FULL)]);

    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &rx);

    assert!(fake.redraws.is_empty(), "{:?}", fake.redraws);
    assert!(fake.hidden_resizes.is_empty());
    assert!(harness.drain_writes().is_empty());
}

#[test]
fn a_value_capped_to_the_same_draw_scale_does_not_redraw_but_is_kept() {
    let mut harness = FrameHarness::new();
    settle_at(&mut harness, &mut FakeReports::default(), 192);
    harness.world.put_first_seat_state(DisplayScaling {
        shell: zoom(300),
        ..DisplayScaling::default()
    });
    let mut fake = FakeZoomPresenter::of(&harness);
    assert_eq!(fake.target(shell_target(0)).applied, ratio(4, 1));
    let rx = notices(&[ScalingChange::Shell(zoom(400))]);

    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &rx);

    assert!(fake.redraws.is_empty(), "{:?}", fake.redraws);
    assert!(fake.hidden_resizes.is_empty());
    assert!(harness.drain_writes().is_empty());
    assert_eq!(seat_scaling(&harness).shell, zoom(400));
    for (target, _) in windows_of(&harness) {
        assert_eq!(fake.target(target).zoom, zoom(400), "{target:?}");
    }
}

#[test]
fn a_change_waits_for_the_dpi_reconcile_and_lands_in_the_frame_it_resolves() {
    let (mut harness, mut fake) = settled();
    // 窓だけが 144 になり、画面の表は 96 のまま（整合待ち）。
    harness.set_window_dpi(144);
    let rx = notices(&[ScalingChange::Shell(zoom(150))]);

    harness.advance_frame();
    harness.run_placement_phases(&mut fake);
    harness.run_display_scaling_phase(&mut fake, &rx);

    let char0 = harness.char_window(0);
    assert!(
        harness.world.get::<DpiSyncHold>(char0).is_some(),
        "前提: 待っている"
    );
    assert!(fake.redraws.is_empty(), "{:?}", fake.redraws);
    assert_eq!(seat_scaling(&harness).shell, DisplayZoom::FULL);

    harness.set_monitor_table_for_dpi(144);
    harness.advance_frame();
    harness.run_placement_phases(&mut fake);
    harness.run_display_scaling_phase(&mut fake, &rx);

    assert_eq!(seat_scaling(&harness).shell, zoom(150));
    for (target, window) in windows_of(&harness) {
        assert!(harness.world.get::<DpiSyncHold>(window).is_none());
        assert_eq!(fake.target(target).applied, ratio(9, 4), "{target:?}");
        assert_eq!(
            size_of(&harness.world, window),
            Some(expected_size(&fake, target, ratio(9, 4))),
            "{target:?}"
        );
    }
}

#[test]
fn after_a_failed_redraw_a_different_value_redraws_and_recovers() {
    let (mut harness, mut fake) = settled();
    let char0 = harness.char_window(0);
    let before = size_of(&harness.world, char0);
    fake.fail_next.insert(shell_target(0));

    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &notices(&[ScalingChange::Shell(zoom(150))]));

    assert!(!fake.redraws.contains(&shell_target(0)));
    assert_eq!(fake.target(shell_target(0)).applied, ScaleRatio::ONE);
    assert_eq!(size_of(&harness.world, char0), before);

    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &notices(&[ScalingChange::Shell(zoom(200))]));

    assert_eq!(fake.target(shell_target(0)).applied, ratio(2, 1));
    assert_eq!(
        size_of(&harness.world, char0),
        Some(expected_size(&fake, shell_target(0), ratio(2, 1)))
    );
}

#[test]
fn a_hidden_window_is_resized_without_a_redraw() {
    let (mut harness, mut fake) = settled();
    fake.target_mut(balloon_target(0)).visible = false;

    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &notices(&[ScalingChange::Shell(zoom(150))]));

    assert_eq!(fake.hidden_resizes, vec![balloon_target(0)]);
    assert!(!fake.redraws.contains(&balloon_target(0)));
    assert_eq!(fake.target(balloon_target(0)).applied, ScaleRatio::ONE);
    assert_eq!(
        size_of(&harness.world, harness.balloon_window(0)),
        Some(expected_size(&fake, balloon_target(0), ratio(3, 2)))
    );
}

#[test]
fn before_attach_the_notice_stays_in_the_receiver() {
    let mut harness = FrameHarness::new();
    let (_tx, mut wiring) = wiring();
    notify_if_written(
        WriteOutcome::Written,
        &wiring.scaling_sender(),
        ScalingChange::Shell(zoom(150)),
    );

    run_display_scaling_phase(&mut wiring, GhostSeatId::FIRST, &mut harness.world);

    assert_eq!(seat_scaling(&harness).shell, DisplayZoom::FULL);
    assert_eq!(wiring.scaling_notices().count(), 1);
}

fn forced_on_scope_zero() -> BalloonSyncScale {
    let shell_kv = BTreeMap::from([("sakura.balloon.syncscale".to_owned(), "true".to_owned())]);
    read_balloon_syncscale(&BTreeMap::new(), &shell_kv)
}

fn scale_events(fake: &FakeZoomPresenter) -> Vec<(&'static str, u32)> {
    plan_scale_notices(&fake.scale_changes)
        .events
        .into_iter()
        .map(|event| (event.id, event.scope))
        .collect()
}

#[test]
fn a_shell_switch_that_brings_a_forced_sync_scales_only_that_balloon_and_raises_one_balloon_event()
{
    let before = DisplayScaling {
        shell: zoom(150),
        balloon_sync: false,
        ..DisplayScaling::default()
    };
    let (mut harness, mut fake) = settled_with(before.clone());
    let forced = forced_on_scope_zero();

    harness.advance_frame();
    relink_after_shell_switch(
        &mut fake,
        &mut harness.capped,
        GhostSeatId::FIRST,
        &mut harness.world,
        forced.clone(),
    );

    assert_eq!(fake.target(balloon_target(0)).zoom, zoom(150));
    assert_eq!(fake.target(balloon_target(1)).zoom, DisplayZoom::FULL);
    assert_eq!(
        size_of(&harness.world, harness.balloon_window(0)),
        Some(expected_size(&fake, balloon_target(0), ratio(3, 2)))
    );
    assert_eq!(
        fake.redraws,
        vec![balloon_target(0)],
        "差し替えたシェルは描き直さない"
    );
    assert_eq!(scale_events(&fake), vec![("OnBalloonScaling", 0)]);
    assert_eq!(
        seat_scaling(&harness),
        DisplayScaling { forced, ..before },
        "覚えている連携の値（切）は変えない"
    );
}

#[test]
fn a_shell_switch_that_drops_the_forced_sync_returns_that_balloon_to_full_size_once() {
    let before = DisplayScaling {
        shell: zoom(150),
        balloon_sync: false,
        forced: forced_on_scope_zero(),
    };
    let (mut harness, mut fake) = settled_with(before.clone());

    harness.advance_frame();
    relink_after_shell_switch(
        &mut fake,
        &mut harness.capped,
        GhostSeatId::FIRST,
        &mut harness.world,
        BalloonSyncScale::default(),
    );
    relink_after_shell_switch(
        &mut fake,
        &mut harness.capped,
        GhostSeatId::FIRST,
        &mut harness.world,
        BalloonSyncScale::default(),
    );

    assert_eq!(fake.target(balloon_target(0)).zoom, DisplayZoom::FULL);
    assert_eq!(
        fake.redraws,
        vec![balloon_target(0)],
        "同じ強制の差し替えでは描き直さない"
    );
    assert_eq!(scale_events(&fake), vec![("OnBalloonScaling", 0)]);
    assert_eq!(
        seat_scaling(&harness),
        DisplayScaling {
            forced: BalloonSyncScale::default(),
            ..before
        }
    );
}
