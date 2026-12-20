//! 合計の上限で下げ始めた窓の記録（`display_zoom_capped`）が 1 回ずつ出ることの決定論テスト。

use std::sync::mpsc::{Receiver, channel};

use std::collections::BTreeMap;

use areka_emo_present::{AppliedScale, DisplayZoom, ScaleChange, ScaleRatio};
use areka_placement::descript_window_keys::read_balloon_syncscale;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatStateForTest;

use super::super::display_scaling_test_support::FakeZoomPresenter;
use super::super::test_support::{FakeReports, FrameHarness, capture_logs};
use super::super::transition_test_support::settle_at;
use super::super::{balloon_target, shell_target};
use super::relink_after_shell_switch;
use crate::scaling_write::ScalingChange;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

fn notice(percent: u16) -> Receiver<ScalingChange> {
    let (tx, rx) = channel();
    tx.send(ScalingChange::Shell(zoom(percent)))
        .expect("受け口");
    rx
}

/// 連携を切り、DPI `dpi` に落ち着いたハーネスと偽の表示層（シェルだけが上限に掛かる形）。
fn settled_at(dpi: u16) -> (FrameHarness, FakeZoomPresenter) {
    let mut harness = FrameHarness::new();
    harness.world.put_first_seat_state(DisplayScaling {
        balloon_sync: false,
        ..DisplayScaling::default()
    });
    settle_at(&mut harness, &mut FakeReports::default(), dpi);
    let fake = FakeZoomPresenter::of(&harness);
    (harness, fake)
}

fn set_zoom(harness: &mut FrameHarness, fake: &mut FakeZoomPresenter, percent: u16) -> Vec<String> {
    let rx = notice(percent);
    capture_logs(|| {
        harness.advance_frame();
        harness.run_display_scaling_phase(fake, &rx);
    })
}

/// スコープ `scope` のシェルについての記録の行。
fn capped_lines(logs: &[String], scope: u32) -> Vec<&String> {
    logs.iter()
        .filter(|line| {
            line.contains("display_zoom_capped") && line.contains(&format!("scope={scope} "))
        })
        .collect()
}

#[test]
fn the_first_cap_leaves_one_info_line_with_the_fields() {
    let (mut harness, mut fake) = settled_at(192);

    let logs = set_zoom(&mut harness, &mut fake, 400);

    let lines = capped_lines(&logs, 0);
    assert_eq!(lines.len(), 1, "{logs:#?}");
    let line = lines[0];
    assert!(line.starts_with("level=INFO "), "{line}");
    for field in [
        "ghost=",
        "window=Shell",
        "remembered=400",
        "applied=200",
        "screen_scale=200",
    ] {
        assert!(line.contains(field), "{field}: {line}");
    }
    assert_eq!(capped_lines(&logs, 1).len(), 1, "スコープごとに 1 回");
}

#[test]
fn staying_capped_leaves_no_more_lines() {
    let (mut harness, mut fake) = settled_at(192);
    set_zoom(&mut harness, &mut fake, 400);

    let logs = set_zoom(&mut harness, &mut fake, 300);

    assert!(capped_lines(&logs, 0).is_empty(), "{logs:#?}");
}

#[test]
fn capping_again_after_leaving_the_cap_leaves_one_line() {
    let (mut harness, mut fake) = settled_at(192);
    set_zoom(&mut harness, &mut fake, 400);
    let left = set_zoom(&mut harness, &mut fake, 100);
    assert!(capped_lines(&left, 0).is_empty(), "{left:#?}");

    let logs = set_zoom(&mut harness, &mut fake, 400);

    assert_eq!(capped_lines(&logs, 0).len(), 1, "{logs:#?}");
}

#[test]
fn a_window_capped_from_boot_leaves_one_line_from_the_scale_record() {
    let (mut harness, _fake) = settled_at(192);
    harness.world.put_first_seat_state(DisplayScaling {
        shell: zoom(400),
        balloon_sync: false,
        ..DisplayScaling::default()
    });
    let applied = AppliedScale {
        ratio: ScaleRatio::new(4, 1).expect("0 でない"),
        dpi_x: Some(192),
        tag: areka_emo_present::TagScale::ONE,
    };
    let record = ScaleChange {
        target: shell_target(0),
        before: None,
        after: applied,
    };

    let logs = capture_logs(|| harness.run_scale_caps(&[record]));
    assert_eq!(capped_lines(&logs, 0).len(), 1, "{logs:#?}");

    let again = capture_logs(|| harness.run_scale_caps(&[record]));
    assert!(capped_lines(&again, 0).is_empty(), "{again:#?}");
}

#[test]
fn at_400_percent_moving_dpi_96_to_192_leaves_one_line_though_the_draw_scale_stays() {
    let (mut harness, mut fake) = settled_at(96);
    let before = set_zoom(&mut harness, &mut fake, 400);
    assert!(
        capped_lines(&before, 0).is_empty(),
        "96 では上限に掛からない"
    );
    let draw_before = fake.target(shell_target(0)).applied;

    harness.set_monitor_table_for_dpi(192);
    harness.set_window_dpi(192);
    let logs = capture_logs(|| {
        harness.advance_frame();
        harness.run_placement_phases(&mut fake);
    });

    assert_eq!(
        fake.target(shell_target(0)).applied,
        draw_before,
        "描く倍率は 4 倍のまま"
    );
    assert_eq!(capped_lines(&logs, 0).len(), 1, "{logs:#?}");
    assert!(harness.capped.contains(&shell_target(0)));
}

#[test]
fn a_frame_without_dpi_changes_reads_no_seat_value_and_leaves_no_record() {
    let (mut harness, _fake) = settled_at(192);
    harness
        .world
        .take_first_seat_state::<DisplayScaling>()
        .expect("前提: 席に表示倍率の設定がある");

    let logs = capture_logs(|| {
        harness.advance_frame();
        harness.run_dpi_phase(&mut FakeReports::default());
    });

    assert!(
        !logs
            .iter()
            .any(|line| line.contains("display_scaling_missing")
                || line.contains("display_zoom_capped")),
        "{logs:#?}"
    );
}

#[test]
fn a_shell_switch_that_forces_the_sync_into_the_cap_leaves_one_line_though_the_draw_scale_stays() {
    let (mut harness, mut fake) = settled_at(384);
    harness.world.put_first_seat_state(DisplayScaling {
        shell: zoom(400),
        balloon_sync: false,
        ..DisplayScaling::default()
    });
    harness.capped.extend([shell_target(0), shell_target(1)]);
    let draw_before = fake.target(balloon_target(0)).applied;
    let shell_kv = BTreeMap::from([("sakura.balloon.syncscale".to_owned(), "true".to_owned())]);
    let forced = read_balloon_syncscale(&BTreeMap::new(), &shell_kv);

    let logs = capture_logs(|| {
        harness.advance_frame();
        relink_after_shell_switch(
            &mut fake,
            &mut harness.capped,
            GhostSeatId::FIRST,
            &mut harness.world,
            forced,
        );
    });

    assert_eq!(
        fake.target(balloon_target(0)).applied,
        draw_before,
        "描く倍率は 4 倍のまま"
    );
    let lines: Vec<&String> = logs
        .iter()
        .filter(|line| line.contains("display_zoom_capped"))
        .collect();
    assert_eq!(lines.len(), 1, "{logs:#?}");
    assert!(harness.capped.contains(&balloon_target(0)));
    assert!(!harness.capped.contains(&balloon_target(1)));
}
