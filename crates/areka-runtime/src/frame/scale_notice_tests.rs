//! 計画の檻（純粋）。

use super::*;
use areka_emo_present::{ScaleRatio, TargetId};

fn scale(num: u32, den: u32, dpi: u16) -> AppliedScale {
    AppliedScale {
        ratio: ScaleRatio::new(num, den).unwrap(),
        dpi_x: Some(dpi),
        tag: areka_emo_present::TagScale::ONE,
    }
}

fn change(target: u32, before: Option<AppliedScale>, after: AppliedScale) -> ScaleChange {
    ScaleChange {
        target: TargetId(target),
        before,
        after,
    }
}

fn refs(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn first_determined_record_writes_only() {
    let after = scale(3, 2, 144);
    let plan = plan_scale_notices(&[change(0, None, after)]);
    assert_eq!(plan.writes, vec![(0, TargetWindow::Shell, after)]);
    assert!(plan.events.is_empty());
}

#[test]
fn body_scale_change_raises_on_shell_scaling() {
    let after = scale(2, 1, 192);
    let plan = plan_scale_notices(&[change(0, Some(scale(3, 2, 144)), after)]);
    assert_eq!(plan.writes, vec![(0, TargetWindow::Shell, after)]);
    assert_eq!(
        plan.events,
        vec![ScaleEvent {
            id: "OnShellScaling",
            scope: 0,
            references: refs(&["200", "150", "200", "150", "0"]),
        }]
    );
}

#[test]
fn scope_one_only() {
    let after = scale(2, 1, 192);
    let plan = plan_scale_notices(&[change(2, Some(scale(1, 1, 96)), after)]);
    assert_eq!(plan.writes, vec![(1, TargetWindow::Shell, after)]);
    assert_eq!(plan.events.len(), 1);
    assert_eq!(plan.events[0].id, "OnShellScaling");
    assert_eq!(plan.events[0].scope, 1);
}

#[test]
fn balloon_only_raises_on_balloon_scaling() {
    let after = scale(3, 2, 144);
    let plan = plan_scale_notices(&[change(1, Some(scale(1, 1, 96)), after)]);
    assert_eq!(plan.writes, vec![(0, TargetWindow::Balloon, after)]);
    assert_eq!(
        plan.events,
        vec![ScaleEvent {
            id: "OnBalloonScaling",
            scope: 0,
            references: refs(&["150", "100", "150", "100", "0"]),
        }]
    );
}

#[test]
fn same_percent_with_only_dpi_differing_writes_only() {
    let after = scale(1, 1, 192);
    let plan = plan_scale_notices(&[change(0, Some(scale(1, 1, 96)), after)]);
    assert_eq!(plan.writes, vec![(0, TargetWindow::Shell, after)]);
    assert!(plan.events.is_empty());
}

#[test]
fn two_changes_in_one_frame_fold_to_one() {
    let last = scale(2, 1, 192);
    let plan = plan_scale_notices(&[
        change(0, Some(scale(1, 1, 96)), scale(3, 2, 144)),
        change(0, Some(scale(3, 2, 144)), last),
    ]);
    assert_eq!(plan.writes, vec![(0, TargetWindow::Shell, last)]);
    assert_eq!(plan.events.len(), 1);
    assert_eq!(
        plan.events[0].references,
        refs(&["200", "100", "200", "100", "0"])
    );
}

#[test]
fn returned_to_original_writes_only() {
    let original = scale(1, 1, 96);
    let plan = plan_scale_notices(&[
        change(0, Some(original), scale(3, 2, 144)),
        change(0, Some(scale(3, 2, 144)), original),
    ]);
    assert_eq!(plan.writes, vec![(0, TargetWindow::Shell, original)]);
    assert!(plan.events.is_empty());
}

#[test]
fn multiple_windows_follow_target_order() {
    let before = Some(scale(1, 1, 96));
    let after = scale(2, 1, 192);
    // 積まれた順はばらばら・計画は TargetId の昇順（スコープの若い順・シェル → バルーン）。
    let plan = plan_scale_notices(&[
        change(3, before, after),
        change(1, before, after),
        change(2, before, after),
        change(0, before, after),
    ]);
    let writes: Vec<_> = plan.writes.iter().map(|(s, w, _)| (*s, *w)).collect();
    assert_eq!(
        writes,
        vec![
            (0, TargetWindow::Shell),
            (0, TargetWindow::Balloon),
            (1, TargetWindow::Shell),
            (1, TargetWindow::Balloon),
        ]
    );
    let events: Vec<_> = plan.events.iter().map(|e| (e.id, e.scope)).collect();
    assert_eq!(
        events,
        vec![
            ("OnShellScaling", 0),
            ("OnBalloonScaling", 0),
            ("OnShellScaling", 1),
            ("OnBalloonScaling", 1),
        ]
    );
}

#[test]
fn five_references_are_after_before_after_before_scope() {
    // 120/144 → 83.33・135/120 → 112.5（前後が別の数で並びの取り違えを見分ける）。
    let plan = plan_scale_notices(&[change(5, Some(scale(120, 144, 96)), scale(135, 120, 144))]);
    assert_eq!(
        plan.events,
        vec![ScaleEvent {
            id: "OnBalloonScaling",
            scope: 2,
            references: refs(&["112.5", "83.33", "112.5", "83.33", "2"]),
        }]
    );
}

fn world_with_seam(
    withheld: fn(&World, GhostSeatId) -> bool,
) -> (World, GhostSeatId, std::sync::mpsc::Receiver<KanadeMsg>) {
    let mut world = World::new();
    let seat = areka_placement::test_support::ensure_first_seat(&mut world);
    let (tx, rx) = std::sync::mpsc::channel();
    world.insert_resource(ScaleEventSeam(tx));
    world.insert_resource(SessionHooks {
        events_withheld: withheld,
        ..crate::session_hooks::NO_BODY
    });
    (world, seat, rx)
}

fn one_event() -> Vec<ScaleEvent> {
    plan_scale_notices(&[change(0, Some(scale(1, 1, 96)), scale(2, 1, 192))]).events
}

#[test]
fn scale_event_is_withheld_when_the_hook_says_so() {
    let (world, seat, rx) = world_with_seam(|_, _| true);
    let ((), events) = log_capture_kit::capture(|| raise_scale_events(&world, seat, one_event()));
    assert_eq!(rx.try_iter().count(), 0);
    assert!(
        events.iter().any(
            |e| e.field_str("event") == Some("ghost_swap_event_withheld")
                && e.field_str("name") == Some("OnShellScaling")
        ),
        "{events:?}"
    );
}

#[test]
fn scale_event_is_sent_when_the_hook_does_not_withhold() {
    let (world, seat, rx) = world_with_seam(|_, _| false);
    raise_scale_events(&world, seat, one_event());
    assert_eq!(rx.try_iter().count(), 1);
}

fn tagged(base: AppliedScale, x: f64, y: f64) -> AppliedScale {
    AppliedScale {
        tag: areka_emo_present::TagScale::from_percent(x, y).expect("有限"),
        ..base
    }
}

#[test]
fn a_tag_only_change_writes_the_tag_and_raises_nothing() {
    let base = scale(3, 2, 144);
    let after = tagged(base, -200.0, 50.0);
    let plan = plan_scale_notices(&[
        change(0, Some(base), after),
        change(1, Some(base), tagged(base, 50.0, 50.0)),
    ]);
    assert_eq!(plan.writes[0], (0, TargetWindow::Shell, after));
    assert_eq!(plan.writes.len(), 2);
    assert!(plan.events.is_empty(), "{:?}", plan.events);
}

#[test]
fn a_zoom_change_during_a_tag_change_references_exclude_the_tag() {
    let plan = plan_scale_notices(&[change(
        0,
        Some(tagged(scale(1, 1, 96), 150.0, 120.0)),
        tagged(scale(3, 2, 96), 175.0, 130.0),
    )]);
    assert_eq!(
        plan.events,
        vec![ScaleEvent {
            id: "OnShellScaling",
            scope: 0,
            references: refs(&["150", "100", "150", "100", "0"]),
        }]
    );
}

#[test]
fn a_zoom_change_during_a_tag_change_is_withheld_while_hidden() {
    let (world, seat, rx) = world_with_seam(|_, _| true);
    let events = plan_scale_notices(&[change(
        0,
        Some(tagged(scale(1, 1, 96), 150.0, 150.0)),
        tagged(scale(3, 2, 96), 175.0, 175.0),
    )])
    .events;
    assert_eq!(events.len(), 1);
    raise_scale_events(&world, seat, events);
    assert_eq!(rx.try_iter().count(), 0);
}
