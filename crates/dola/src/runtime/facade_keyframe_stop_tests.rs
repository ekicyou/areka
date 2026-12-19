//! 始め直し・印で飛ばす・2 通りの止め方・直接の変化への引き継ぎ・文書の変化とのぶつかりのテスト。

use super::*;
use crate::document::DolaDocument;
use crate::runtime::instance_state::InstanceState;
use crate::runtime::keyframe_types::{
    FillMode, KeyframePoint, KeyframeSample, PointValue, SampleValue,
};
use crate::runtime::types::{DirectRejection, DirectRequest, DirectTarget};
use crate::storyboard::{Storyboard, StoryboardEntry};
use crate::time::testing::{at_ms, delta_ms, ms};
use crate::transition::{TransitionDef, TransitionRef, TransitionValue};
use crate::variable::AnimationVariableDef;
use std::num::NonZeroU32;

const UNAPPLIED: EvaluatedValue = EvaluatedValue::Keyframe(KeyframeSample::Unapplied);

fn point(offset: f64, value: f64) -> KeyframePoint {
    KeyframePoint {
        offset,
        value: PointValue::Scalar(value),
        easing: None,
    }
}

fn ramp_on(variable: &str, from: f64, to: f64, start_ms: i64) -> KeyframeRequest {
    let mut request = KeyframeRequest::new(
        variable,
        vec![point(0.0, from), point(1.0, to)],
        ms(1000),
        at_ms(start_ms),
    );
    request.easing = EasingFunction::Named(EasingName::Linear);
    request
}

fn ramp(start_ms: i64) -> KeyframeRequest {
    ramp_on("x", 10.0, 20.0, start_ms)
}

fn count(n: u32) -> IterationCount {
    IterationCount::Finite(NonZeroU32::new(n).expect("non-zero"))
}

fn weighted(value: f64, weight: f64) -> EvaluatedValue {
    EvaluatedValue::Keyframe(KeyframeSample::Applied {
        value: SampleValue::Scalar(value),
        weight,
    })
}

fn applied(value: f64) -> EvaluatedValue {
    weighted(value, 1.0)
}

fn weight_of(rt: &DolaRuntime, variable: &str) -> f64 {
    match rt.value(variable) {
        Some(EvaluatedValue::Keyframe(KeyframeSample::Applied { weight, .. })) => *weight,
        other => panic!("{variable} は当てている状態のはず: {other:?}"),
    }
}

fn alive(rt: &DolaRuntime, group_id: u64) -> bool {
    rt.instance_manager.get(group_id).is_ok()
}

fn direct_to(variable: &str, to: f64, from: Option<f64>, start_ms: i64, tag: u64) -> DirectRequest {
    DirectRequest {
        targets: vec![DirectTarget {
            variable: variable.to_string(),
            to,
            from,
        }],
        start_time: at_ms(start_ms),
        end_time: at_ms(start_ms + 1000),
        easing: None,
        range: None,
        tag,
    }
}

fn linear_fade(rt: &mut DolaRuntime, at: i64, length: u32, tag: u64) {
    rt.fade_keyframe(
        "x",
        at_ms(at),
        ms(length),
        Some(EasingFunction::Named(EasingName::Linear)),
        tag,
    );
}

fn document() -> DolaDocument {
    let float = || AnimationVariableDef::Float {
        initial: 0.0,
        min: None,
        max: None,
    };
    let storyboard = |policy| Storyboard {
        time_scale: 1.0,
        loop_count: 1,
        interruption_policy: policy,
        loop_offset: None,
        entry: vec![StoryboardEntry {
            variable: Some("x".to_string()),
            transition: Some(TransitionRef::Inline(TransitionDef {
                from: Some(TransitionValue::Scalar(0.0)),
                to: Some(TransitionValue::Scalar(1.0)),
                duration: Some(ms(1000)),
                ..Default::default()
            })),
            ..Default::default()
        }],
    };
    DolaDocument {
        schema_version: "1.0".to_string(),
        variable: BTreeMap::from([("x".to_string(), float())]),
        transition: BTreeMap::new(),
        storyboard: BTreeMap::from([
            ("never".to_string(), storyboard(InterruptionPolicy::Never)),
            ("trim".to_string(), storyboard(InterruptionPolicy::Trim)),
        ]),
    }
}

fn documented() -> DolaRuntime {
    let mut rt = DolaRuntime::with_seed(0);
    rt.load_document(document()).expect("loads");
    rt
}

fn snapshot(rt: &DolaRuntime) -> (u64, Vec<(u64, InstanceState)>, Option<EvaluatedValue>) {
    (
        rt.next_group_id,
        rt.instance_manager
            .instances()
            .iter()
            .map(|(gid, inst)| (*gid, inst.state))
            .collect(),
        rt.value("x").cloned(),
    )
}

#[test]
fn second_request_on_the_same_variable_restarts_from_the_head_without_overlap() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&applied(15.0)));

    let second = rt
        .start_keyframe(ramp_on("x", 50.0, 60.0, 500))
        .expect("accepted");
    assert_eq!(second.affected_group_ids, vec![1]);
    assert!(!alive(&rt, 1));
    assert!(alive(&rt, second.group_id));

    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&applied(50.0)));
    rt.tick(at_ms(750));
    assert_eq!(rt.value("x"), Some(&applied(52.5)));
}

#[test]
fn restarting_one_variable_leaves_another_variables_playback_running() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    let other = rt
        .start_keyframe(ramp_on("y", 0.0, 100.0, 0))
        .expect("accepted")
        .group_id;
    rt.tick(at_ms(500));

    let second = rt
        .start_keyframe(ramp_on("x", 50.0, 60.0, 500))
        .expect("accepted");
    assert_eq!(second.affected_group_ids, vec![1]);
    assert!(alive(&rt, other));

    rt.tick(at_ms(750));
    assert_eq!(rt.value("y"), Some(&applied(75.0)));
    assert_eq!(rt.value("x"), Some(&applied(52.5)));
}

#[test]
fn mark_jump_ends_a_finite_playback_in_its_finished_state() {
    let mut forwards = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.tag = 5;
    request.fill_mode = FillMode::Forwards;
    forwards.start_keyframe(request).expect("accepted");
    forwards.tick(at_ms(500));

    assert_eq!(forwards.conclude_tagged(5), 1);
    assert!(!forwards.has_instances());
    assert_eq!(forwards.value("x"), Some(&applied(20.0)));
    forwards.tick(at_ms(600));
    assert_eq!(forwards.value("x"), Some(&applied(20.0)));

    let mut none = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.tag = 5;
    none.start_keyframe(request).expect("accepted");
    none.tick(at_ms(500));

    assert_eq!(none.conclude_tagged(5), 1);
    assert!(!none.has_instances());
    assert_eq!(none.value("x"), Some(&UNAPPLIED));
}

#[test]
fn mark_jump_leaves_an_infinite_playback_running_and_does_not_count_it() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut infinite = ramp(0);
    infinite.iterations = IterationCount::Infinite;
    infinite.tag = 5;
    let infinite_group = rt.start_keyframe(infinite).expect("accepted").group_id;
    let mut finite = ramp_on("y", 0.0, 100.0, 0);
    finite.tag = 5;
    finite.fill_mode = FillMode::Forwards;
    rt.start_keyframe(finite).expect("accepted");
    rt.tick(at_ms(500));

    assert_eq!(rt.conclude_tagged(5), 1);
    assert!(alive(&rt, infinite_group));
    assert_eq!(rt.value("y"), Some(&applied(100.0)));
    rt.tick(at_ms(1500));
    assert_eq!(rt.value("x"), Some(&applied(15.0)));
}

#[test]
fn mark_jump_on_a_direct_change_still_lands_on_the_end_value() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_direct(direct_to("a", 100.0, Some(0.0), 0, 3))
        .expect("accepted");
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(250));

    assert_eq!(rt.conclude_tagged(3), 1);
    assert_eq!(rt.value("a"), Some(&EvaluatedValue::Float(100.0)));
    assert_eq!(rt.value("x"), Some(&applied(12.5)));
    assert_eq!(rt.conclude_tagged(3), 0);
}

#[test]
fn immediate_stop_makes_the_variable_unapplied_mid_iteration() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    rt.stop_keyframe("x");

    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
    assert!(!rt.has_instances());
    rt.tick(at_ms(600));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn immediate_stop_makes_the_variable_unapplied_in_the_gap_between_iterations() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.iterations = count(2);
    request.iteration_delay = IterationDelay::Fixed(ms(500));
    request.fill_mode = FillMode::Forwards;
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(1200));
    assert_eq!(rt.value("x"), Some(&applied(20.0)));

    rt.stop_keyframe("x");

    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
    rt.tick(at_ms(1600));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn immediate_stop_clears_the_held_value_after_a_forwards_playback_finished() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.fill_mode = FillMode::Forwards;
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(1500));
    assert!(!rt.has_instances());
    assert_eq!(rt.value("x"), Some(&applied(20.0)));

    rt.stop_keyframe("x");

    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn immediate_stop_does_nothing_to_a_variable_driven_by_a_direct_change() {
    let mut rt = DolaRuntime::with_seed(0);
    let group = rt
        .start_direct(direct_to("a", 100.0, Some(0.0), 0, 0))
        .expect("accepted")
        .group_id;
    rt.tick(at_ms(250));

    rt.stop_keyframe("a");

    assert!(alive(&rt, group));
    assert_eq!(rt.value("a"), Some(&EvaluatedValue::Float(25.0)));
    rt.tick(at_ms(500));
    assert_eq!(rt.value("a"), Some(&EvaluatedValue::Float(50.0)));
}

#[test]
fn stopping_by_variable_name_makes_a_keyframe_playback_unapplied() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    rt.stop_variable("x", at_ms(500));

    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
    assert!(!rt.has_instances());
}

#[test]
fn stopping_by_variable_name_on_a_direct_change_keeps_the_value_at_that_time() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_direct(direct_to("a", 100.0, Some(0.0), 0, 0))
        .expect("accepted");
    rt.tick(at_ms(250));

    rt.stop_variable("a", at_ms(400));

    assert!(!rt.has_instances());
    assert_eq!(rt.value("a"), Some(&EvaluatedValue::Float(40.0)));
}

#[test]
fn fade_lowers_the_weight_from_the_value_at_that_time_then_becomes_unapplied() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    linear_fade(&mut rt, 500, 1000, 7);

    rt.tick(at_ms(1000));
    assert_eq!(rt.value("x"), Some(&weighted(15.0, 0.5)));
    rt.tick(at_ms(1250));
    assert_eq!(rt.value("x"), Some(&weighted(15.0, 0.25)));
    rt.tick(at_ms(1499));
    assert!(weight_of(&rt, "x") > 0.0);
    rt.tick(at_ms(1500));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
    assert!(!rt.has_instances());
}

#[test]
fn fade_started_from_a_lowered_weight_continues_from_that_weight() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));
    linear_fade(&mut rt, 500, 1000, 7);
    rt.tick(at_ms(1000));
    assert_eq!(rt.value("x"), Some(&weighted(15.0, 0.5)));

    linear_fade(&mut rt, 1000, 500, 8);

    rt.tick(at_ms(1250));
    assert_eq!(rt.value("x"), Some(&weighted(15.0, 0.25)));
    rt.tick(at_ms(1500));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn fade_without_a_shape_uses_ease() {
    let run = |easing: Option<EasingFunction>| {
        let mut rt = DolaRuntime::with_seed(0);
        rt.start_keyframe(ramp(0)).expect("accepted");
        rt.tick(at_ms(500));
        rt.fade_keyframe("x", at_ms(500), ms(1000), easing, 7);
        rt.tick(at_ms(1000));
        weight_of(&rt, "x")
    };

    let omitted = run(None);
    assert_eq!(omitted, run(Some(default_easing())));
    assert!(
        (omitted - 0.5).abs() > 0.1,
        "linear の 0.5 とは違う: {omitted}"
    );
    assert!(
        (omitted - (1.0 - 0.8024)).abs() < 0.01,
        "ease の 0.5 は約 0.8024: {omitted}"
    );
}

#[test]
fn fade_while_unapplied_or_with_zero_length_stops_at_once() {
    let mut delayed = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.delay = delta_ms(500);
    delayed.start_keyframe(request).expect("accepted");
    delayed.tick(at_ms(200));
    assert_eq!(delayed.value("x"), Some(&UNAPPLIED));

    linear_fade(&mut delayed, 200, 1000, 7);

    assert!(!delayed.has_instances());
    assert_eq!(delayed.value("x"), Some(&UNAPPLIED));

    let mut zero = DolaRuntime::with_seed(0);
    zero.start_keyframe(ramp(0)).expect("accepted");
    zero.tick(at_ms(500));

    linear_fade(&mut zero, 500, 0, 7);

    assert!(!zero.has_instances());
    assert_eq!(zero.value("x"), Some(&UNAPPLIED));
}

#[test]
fn mark_jump_with_the_fades_mark_ends_the_fade_and_the_old_mark_no_longer_matches() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.tag = 5;
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(500));
    linear_fade(&mut rt, 500, 1000, 7);
    rt.tick(at_ms(700));
    assert!(weight_of(&rt, "x") < 1.0);

    assert_eq!(rt.conclude_tagged(5), 0);
    assert!(rt.has_instances());
    assert_eq!(rt.conclude_tagged(7), 1);

    assert!(!rt.has_instances());
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn a_next_request_ends_a_fade_in_progress() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));
    linear_fade(&mut rt, 500, 1000, 7);
    rt.tick(at_ms(700));

    let next = rt
        .start_keyframe(ramp_on("x", 50.0, 60.0, 700))
        .expect("accepted");

    assert_eq!(next.affected_group_ids, vec![2]);
    rt.tick(at_ms(700));
    assert_eq!(rt.value("x"), Some(&applied(50.0)));
    rt.tick(at_ms(1200));
    assert_eq!(rt.value("x"), Some(&applied(55.0)));
}

#[test]
fn immediate_stop_ends_a_fade_in_progress() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));
    linear_fade(&mut rt, 500, 1000, 7);
    rt.tick(at_ms(700));

    rt.stop_keyframe("x");

    assert!(!rt.has_instances());
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
    rt.tick(at_ms(800));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn fade_after_an_iteration_end_that_was_not_ticked_starts_from_the_value_just_after_it() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.fill_mode = FillMode::Forwards;
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(500));

    linear_fade(&mut rt, 1500, 1000, 7);

    rt.tick(at_ms(2000));
    assert_eq!(rt.value("x"), Some(&weighted(20.0, 0.5)));
    rt.tick(at_ms(2500));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn fade_after_an_untouched_end_without_forwards_stops_at_once() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    linear_fade(&mut rt, 1500, 1000, 7);

    assert!(!rt.has_instances());
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn direct_change_without_a_start_begins_from_the_keyframe_value_at_that_time() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    let direct = rt
        .start_direct(direct_to("x", 100.0, None, 500, 0))
        .expect("weight one is a starting point");

    assert_eq!(direct.affected_group_ids, vec![1]);
    assert!(!alive(&rt, 1));
    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&EvaluatedValue::Float(15.0)));
    rt.tick(at_ms(1000));
    assert_eq!(rt.value("x"), Some(&EvaluatedValue::Float(57.5)));
}

#[test]
fn direct_change_during_a_default_segment_is_rejected_and_the_keyframe_continues() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.points = vec![
        point(0.0, 10.0),
        KeyframePoint {
            offset: 1.0,
            value: PointValue::Default,
            easing: None,
        },
    ];
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(500));
    assert!(weight_of(&rt, "x") < 1.0);
    let before = snapshot(&rt);

    let err = rt
        .start_direct(direct_to("x", 100.0, None, 500, 0))
        .expect_err("a value that is partly default has no starting point");

    assert!(matches!(
        err,
        RuntimeError::DirectRejected {
            reason: DirectRejection::NoStartValue,
            ..
        }
    ));
    assert_eq!(snapshot(&rt), before);
    assert!(alive(&rt, 1));
    rt.tick(at_ms(600));
    assert!(weight_of(&rt, "x") < 1.0);
}

#[test]
fn direct_change_on_a_bundle_is_rejected_and_the_keyframe_continues() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.points = vec![
        KeyframePoint {
            offset: 0.0,
            value: PointValue::Pair([0.0, 0.0]),
            easing: None,
        },
        KeyframePoint {
            offset: 1.0,
            value: PointValue::Pair([10.0, 20.0]),
            easing: None,
        },
    ];
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(500));
    let before = snapshot(&rt);

    let err = rt
        .start_direct(direct_to("x", 100.0, None, 500, 0))
        .expect_err("a bundle has no starting point");

    assert!(matches!(
        err,
        RuntimeError::DirectRejected {
            reason: DirectRejection::NoStartValue,
            ..
        }
    ));
    assert_eq!(snapshot(&rt), before);
    rt.tick(at_ms(600));
    assert_eq!(
        rt.value("x"),
        Some(&EvaluatedValue::Keyframe(KeyframeSample::Applied {
            value: SampleValue::Pair([6.0, 12.0]),
            weight: 1.0,
        }))
    );
}

#[test]
fn never_policy_document_change_rejects_a_keyframe_request_and_changes_nothing() {
    let mut rt = documented();
    let never = rt.start("never", at_ms(0)).expect("accepted").group_id;
    rt.tick(at_ms(500));
    let before = snapshot(&rt);

    let err = rt
        .start_keyframe(ramp(500))
        .expect_err("a Never document change blocks the request");

    assert!(matches!(
        err,
        RuntimeError::KeyframeRejected { ref variable, reason: KeyframeRejection::NeverInterrupt { group_id } }
            if variable == "x" && group_id == never
    ));
    assert_eq!(snapshot(&rt), before);
    rt.tick(at_ms(600));
    assert!(matches!(rt.value("x"), Some(EvaluatedValue::Float(_))));
    assert!(alive(&rt, never));
}

#[test]
fn too_short_infinite_lap_is_reported_before_a_never_conflict() {
    let mut rt = documented();
    rt.start("never", at_ms(0)).expect("accepted");
    rt.tick(at_ms(500));
    let before = snapshot(&rt);

    let mut request = ramp(500);
    request.duration = ms(50);
    request.iterations = IterationCount::Infinite;
    let err = rt.start_keyframe(request).expect_err("rejected");

    assert!(matches!(
        err,
        RuntimeError::KeyframeRejected {
            reason: KeyframeRejection::TooShortInfiniteLap { lap },
            ..
        } if lap == ms(50)
    ));
    assert_eq!(snapshot(&rt), before);
}

#[test]
fn trim_policy_document_change_cuts_the_keyframe_playback() {
    let mut rt = documented();
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(250));
    assert_eq!(rt.value("x"), Some(&applied(12.5)));

    let doc = rt.start("trim", at_ms(500)).expect("accepted");

    assert_eq!(doc.affected_group_ids, vec![1]);
    assert!(!alive(&rt, 1));
    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&EvaluatedValue::Float(0.0)));
    rt.tick(at_ms(1500));
    assert!(matches!(rt.value("x"), Some(EvaluatedValue::Float(_))));
}

#[test]
fn keyframe_request_cuts_a_running_trim_policy_document_change() {
    let mut rt = documented();
    let doc = rt.start("trim", at_ms(0)).expect("accepted");
    rt.tick(at_ms(250));
    assert!(alive(&rt, doc.group_id));

    let kf = rt.start_keyframe(ramp(500)).expect("accepted");

    assert_eq!(kf.affected_group_ids, vec![doc.group_id]);
    assert!(!alive(&rt, doc.group_id));
    rt.tick(at_ms(750));
    assert_eq!(rt.value("x"), Some(&applied(12.5)));
}
