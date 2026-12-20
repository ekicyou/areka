//! 表示倍率の変わりで送るイベントと、`scaling` のプロパティが答える値の筋書き。

use areka_emo_present::TargetId;

use super::super::display_scaling_boot_test_support::{BootedSeat, Material, add_big_shell, boot};
use super::super::scale_notice::{ScaleEvent, plan_scale_notices};
use super::super::{balloon_target, shell_target};
use crate::scaling_write::ScalingChange;
use crate::scope_scale::{ScopeScaleCells, scaling_text};
use crate::target_map::TargetWindow;

const ZOOM: u16 = 150;

fn refs(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn event(id: &'static str, scope: u32, after: &str, before: &str) -> ScaleEvent {
    ScaleEvent {
        id,
        scope,
        references: refs(&[after, before, after, before, &scope.to_string()]),
    }
}

fn raised(seat: &mut BootedSeat) -> Vec<ScaleEvent> {
    let changes = std::mem::take(&mut seat.presenter.scale_changes);
    plan_scale_notices(&changes).events
}

fn all_scopes(id: &'static str, after: &str, before: &str) -> Vec<ScaleEvent> {
    let mut list = Vec::new();
    for scope in 0..2 {
        list.push(event(id, scope, after, before));
    }
    list
}

#[test]
fn a_zoom_change_sends_one_event_to_each_shell_and_balloon_with_references() {
    let mut seat = boot(&Material::default(), 100, 96);

    seat.change_zoom(ZOOM);

    assert_eq!(
        raised(&mut seat),
        vec![
            event("OnShellScaling", 0, "150", "100"),
            event("OnBalloonScaling", 0, "150", "100"),
            event("OnShellScaling", 1, "150", "100"),
            event("OnBalloonScaling", 1, "150", "100"),
        ]
    );
}

#[test]
fn a_zoom_change_at_a_scaled_screen_reports_the_drawn_scales() {
    let mut seat = boot(&Material::default(), 100, 144);

    seat.change_zoom(200);

    assert_eq!(
        raised(&mut seat),
        vec![
            event("OnShellScaling", 0, "300", "150"),
            event("OnBalloonScaling", 0, "300", "150"),
            event("OnShellScaling", 1, "300", "150"),
            event("OnBalloonScaling", 1, "300", "150"),
        ]
    );
}

#[test]
fn changing_only_the_balloon_sync_sends_nothing_to_the_shell() {
    let mut seat = boot(&Material::default(), ZOOM, 96);

    seat.change(&[ScalingChange::BalloonSync(false)]);

    assert_eq!(
        raised(&mut seat),
        all_scopes("OnBalloonScaling", "100", "150")
    );
}

#[test]
fn a_hidden_balloon_gets_its_event_when_it_is_shown() {
    let mut seat = boot(&Material::default(), 100, 96);
    let balloons: Vec<TargetId> = (0..2).map(balloon_target).collect();
    seat.hide(&balloons);

    seat.change_zoom(ZOOM);
    let at_change = raised(&mut seat);
    seat.run_later_phases();
    let later = raised(&mut seat);
    seat.show(&balloons);
    let at_show = raised(&mut seat);

    assert_eq!(
        at_change,
        vec![
            event("OnShellScaling", 0, "150", "100"),
            event("OnShellScaling", 1, "150", "100"),
        ]
    );
    assert!(later.is_empty(), "{later:?}");
    assert_eq!(at_show, all_scopes("OnBalloonScaling", "150", "100"));
}

#[test]
fn no_event_at_boot_ghost_switch_or_for_the_replaced_side() {
    let material = Material::default();
    let mut seat = boot(&material, ZOOM, 96);
    assert!(raised(&mut seat).is_empty(), "起動");
    seat.run_later_phases();
    assert!(raised(&mut seat).is_empty(), "起動の後の相");

    let mut other = seat.add_seat(&material, ZOOM, 96);
    assert!(
        plan_scale_notices(&std::mem::take(&mut other.presenter.scale_changes))
            .events
            .is_empty(),
        "ゴーストの切り替え（別の席の起動）"
    );

    add_big_shell(&seat);
    seat.swap_shell("big");
    assert!(raised(&mut seat).is_empty(), "差し替えたシェル");
    let balloon = seat.balloon_root.clone();
    seat.swap_balloon(&balloon);
    assert!(raised(&mut seat).is_empty(), "差し替えたバルーン");
    seat.run_later_phases();
    assert!(raised(&mut seat).is_empty(), "差し替えの後の相");
}

#[test]
fn the_same_value_sends_nothing() {
    let mut seat = boot(&Material::default(), ZOOM, 96);

    seat.change_zoom(ZOOM);
    seat.change(&[ScalingChange::BalloonSync(true)]);

    assert!(raised(&mut seat).is_empty());
}

#[test]
fn a_change_whose_capped_result_is_the_same_value_sends_nothing() {
    let mut seat = boot(&Material::default(), 200, 192);
    let shell = seat.presenter.target(shell_target(0)).applied;

    seat.change_zoom(300);

    assert_eq!(seat.presenter.target(shell_target(0)).applied, shell);
    assert!(raised(&mut seat).is_empty());
}

#[test]
fn both_scaling_properties_answer_the_drawn_scale_at_dpi_150_percent_and_zoom_200() {
    let mut seat = boot(&Material::default(), 100, 144);
    seat.change_zoom(200);

    let changes = std::mem::take(&mut seat.presenter.scale_changes);
    let table = ScopeScaleCells::default();
    for &(scope, window, value) in &plan_scale_notices(&changes).writes {
        table.set(scope, window, value);
    }

    for window in [TargetWindow::Shell, TargetWindow::Balloon] {
        let value = table.get(0, window).expect("書かれた行");
        assert_eq!(
            scaling_text(value.ratio, value.tag),
            "300,300",
            "{window:?}"
        );
    }
}
