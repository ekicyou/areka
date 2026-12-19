use super::reject_tests::documented;
use super::*;
use crate::easing::{EasingFunction, EasingName};
use crate::runtime::keyframe_types::{
    FillMode, IterationCount, IterationDelay, KeyframePoint, KeyframeRejection, KeyframeSample,
    PointValue, SampleValue,
};
use crate::runtime::types::EvaluatedValue;
use crate::runtime::types::{DirectRejection, DirectRequest, DirectTarget};
use crate::time::TimeScale;
use crate::time::testing::{at_ms, delta_ms, ms};
use crate::value::DynamicValue;
use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::rc::Rc;

pub(super) fn point(offset: f64, value: f64) -> KeyframePoint {
    KeyframePoint {
        offset,
        value: PointValue::Scalar(value),
        easing: None,
    }
}

pub(super) fn linear(variable: &str, points: Vec<KeyframePoint>, start_ms: i64) -> KeyframeRequest {
    let mut request = KeyframeRequest::new(variable, points, ms(1000), at_ms(start_ms));
    request.easing = EasingFunction::Named(EasingName::Linear);
    request
}

pub(super) fn applied(value: f64) -> EvaluatedValue {
    EvaluatedValue::Keyframe(KeyframeSample::Applied {
        value: SampleValue::Scalar(value),
        weight: 1.0,
    })
}

#[test]
fn starts_without_document_and_reads_value_on_same_tick() {
    let mut rt = DolaRuntime::with_seed(0);
    let result = rt
        .start_keyframe(linear("x", vec![point(0.0, 10.0), point(1.0, 20.0)], 0))
        .expect("accepted without a document");
    assert_eq!(result.group_id, 1);
    assert_eq!(result.end_time, Some(at_ms(1000)));
    assert!(result.affected_group_ids.is_empty());

    rt.tick(at_ms(0));
    assert_eq!(rt.value("x"), Some(&applied(10.0)));
    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&applied(15.0)));
}

#[test]
fn rejected_request_changes_nothing() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(linear("x", vec![point(0.0, 10.0), point(1.0, 20.0)], 0))
        .expect("accepted");
    rt.tick(at_ms(500));

    let err = rt
        .start_keyframe(linear("x", vec![point(0.0, 0.0)], 500))
        .expect_err("no point at offset 1");
    assert!(matches!(
        err,
        RuntimeError::KeyframeRejected { ref variable, reason: KeyframeRejection::MissingEdgePoint }
            if variable == "x"
    ));
    assert_eq!(rt.value("x"), Some(&applied(15.0)));

    rt.tick(at_ms(600));
    assert_eq!(rt.value("x"), Some(&applied(16.0)));
    let next = rt
        .start_keyframe(linear("y", vec![point(0.0, 0.0), point(1.0, 1.0)], 600))
        .expect("accepted");
    assert_eq!(next.group_id, 2);
}

#[test]
fn restart_on_same_variable_reports_the_cut_playback() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(linear("x", vec![point(0.0, 10.0), point(1.0, 20.0)], 0))
        .expect("accepted");
    let second = rt
        .start_keyframe(linear("x", vec![point(0.0, 50.0), point(1.0, 60.0)], 500))
        .expect("accepted");
    assert_eq!(second.affected_group_ids, vec![1]);
    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&applied(50.0)));
}

pub(super) const UNAPPLIED: EvaluatedValue = EvaluatedValue::Keyframe(KeyframeSample::Unapplied);

pub(super) fn ramp(start_ms: i64) -> KeyframeRequest {
    linear("x", vec![point(0.0, 10.0), point(1.0, 20.0)], start_ms)
}

pub(super) fn count(n: u32) -> IterationCount {
    IterationCount::Finite(NonZeroU32::new(n).expect("non-zero"))
}

fn held(rt: &DolaRuntime) -> Option<EvaluatedValue> {
    rt.value("x").cloned()
}

pub(super) fn discrete_point(offset: f64, text: &str) -> KeyframePoint {
    KeyframePoint {
        offset,
        value: PointValue::Discrete(DynamicValue::String(text.to_string())),
        easing: None,
    }
}

fn discrete_text(rt: &DolaRuntime) -> Option<String> {
    match rt.value("x") {
        Some(EvaluatedValue::Keyframe(KeyframeSample::Applied {
            value: SampleValue::Discrete(rc),
            ..
        })) => match rc.as_ref() {
            DynamicValue::String(s) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn positive_delay_holds_delay_state_until_first_iteration() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.delay = delta_ms(500);
    request.fill_mode = FillMode::Backwards;
    rt.start_keyframe(request).expect("accepted");

    rt.tick(at_ms(0));
    assert_eq!(rt.value("x"), Some(&applied(10.0)));
    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&applied(10.0)));
    rt.tick(at_ms(1000));
    assert_eq!(rt.value("x"), Some(&applied(15.0)));
}

#[test]
fn positive_delay_without_backwards_fill_is_unapplied() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.delay = delta_ms(500);
    rt.start_keyframe(request).expect("accepted");

    rt.tick(at_ms(0));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn negative_delay_shows_mid_value_on_request_tick() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.delay = delta_ms(-300);
    let result = rt.start_keyframe(request).expect("accepted");
    assert_eq!(result.end_time, Some(at_ms(700)));

    rt.tick(at_ms(0));
    assert_eq!(rt.value("x"), Some(&applied(13.0)));
}

#[test]
fn negative_delay_beyond_whole_is_finished_on_first_tick() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.delay = delta_ms(-2000);
    request.fill_mode = FillMode::Forwards;
    rt.start_keyframe(request).expect("accepted");

    rt.tick(at_ms(0));
    assert!(!rt.has_instances());
    assert_eq!(rt.value("x"), Some(&applied(20.0)));

    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.delay = delta_ms(-2000);
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(0));
    assert!(!rt.has_instances());
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn fixed_gap_places_iteration_starts_and_whole_end_by_formula() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.delay = delta_ms(200);
    request.iterations = count(3);
    request.iteration_delay = IterationDelay::Fixed(ms(500));
    let result = rt.start_keyframe(request).expect("accepted");
    assert_eq!(result.end_time, Some(at_ms(200 + 3 * 1000 + 2 * 500)));

    for (t, expected) in [
        (200, Some(10.0)),
        (1199, Some(19.99)),
        (1500, None),
        (1699, None),
        (1700, Some(10.0)),
        (3199, None),
        (3200, Some(10.0)),
        (4199, Some(19.99)),
        (4200, None),
    ] {
        rt.tick(at_ms(t));
        match (expected, rt.value("x")) {
            (None, Some(v)) => assert_eq!(v, &UNAPPLIED, "t={t}"),
            (
                Some(e),
                Some(EvaluatedValue::Keyframe(KeyframeSample::Applied {
                    value: SampleValue::Scalar(v),
                    ..
                })),
            ) => {
                assert!((v - e).abs() < 0.02, "t={t}: {v} vs {e}");
            }
            (e, v) => panic!("t={t}: expected {e:?}, got {v:?}"),
        }
    }
}

#[test]
fn range_gap_with_repeats_and_infinite_have_no_whole_end() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.iterations = count(2);
    request.iteration_delay = IterationDelay::Range {
        min: ms(100),
        max: ms(300),
    };
    assert_eq!(rt.start_keyframe(request).expect("accepted").end_time, None);

    let mut request = ramp(0);
    request.iterations = IterationCount::Infinite;
    assert_eq!(rt.start_keyframe(request).expect("accepted").end_time, None);

    let mut request = ramp(0);
    request.iterations = count(1);
    request.iteration_delay = IterationDelay::Range {
        min: ms(100),
        max: ms(300),
    };
    assert_eq!(
        rt.start_keyframe(request).expect("accepted").end_time,
        Some(at_ms(1000))
    );
}

fn range_gap_request() -> KeyframeRequest {
    let mut request = ramp(0);
    request.iterations = count(5);
    request.iteration_delay = IterationDelay::Range {
        min: ms(100),
        max: ms(900),
    };
    request
}

fn value_sequence(seed: u64) -> Vec<Option<EvaluatedValue>> {
    let mut rt = DolaRuntime::with_seed(seed);
    rt.start_keyframe(range_gap_request()).expect("accepted");
    (0..=100)
        .map(|i| {
            rt.tick(at_ms(i * 100));
            held(&rt)
        })
        .collect()
}

#[test]
fn range_gap_same_seed_gives_same_value_sequence() {
    let first = value_sequence(42);
    assert_eq!(first, value_sequence(42));
    assert!(first.contains(&Some(UNAPPLIED)));
    assert!(first.iter().any(|v| *v == Some(applied(10.0))));
}

fn past_gaps_request(start_ms: i64, delay_ms: i64) -> KeyframeRequest {
    let mut request = ramp(start_ms);
    request.delay = delta_ms(delay_ms);
    request.iterations = count(4);
    request.iteration_delay = IterationDelay::Range {
        min: ms(500),
        max: ms(1500),
    };
    request
}

fn playing_state(rt: &DolaRuntime) -> (u64, TimePoint, Option<EvaluatedValue>) {
    let instance = rt.instance_manager.get(1).expect("still playing");
    (instance.loops_completed, instance.loop_start, held(rt))
}

#[test]
fn negative_delay_chooses_past_range_gaps_on_first_tick() {
    let mut starts = BTreeSet::new();
    let (mut saw_applied, mut saw_unapplied) = (false, false);
    for seed in 0..8 {
        let mut rt = DolaRuntime::with_seed(seed);
        rt.start_keyframe(past_gaps_request(0, -4000))
            .expect("accepted");
        rt.tick(at_ms(0));
        let (completed, loop_start, value) = playing_state(&rt);

        assert_eq!(completed, 2, "seed={seed}");
        assert!(
            (at_ms(-4000 + 2 * 1000 + 2 * 500)..=at_ms(-4000 + 2 * 1000 + 2 * 1500))
                .contains(&loop_start),
            "seed={seed}: {loop_start:?}"
        );
        if loop_start <= at_ms(0) {
            saw_applied = true;
            let p = (at_ms(0) - loop_start)
                .ratio_of(delta_ms(1000))
                .expect("non-zero lap");
            match value {
                Some(EvaluatedValue::Keyframe(KeyframeSample::Applied {
                    value: SampleValue::Scalar(v),
                    ..
                })) => assert!((v - (10.0 + 10.0 * p)).abs() < 1e-9, "seed={seed}: {v}"),
                other => panic!("seed={seed}: expected applied, got {other:?}"),
            }
        } else {
            saw_unapplied = true;
            assert_eq!(value, Some(UNAPPLIED), "seed={seed}");
        }

        let mut stepped = DolaRuntime::with_seed(seed);
        stepped
            .start_keyframe(past_gaps_request(-4000, 0))
            .expect("accepted");
        for t in (-4000..0).step_by(16) {
            stepped.tick(at_ms(t));
        }
        stepped.tick(at_ms(0));
        assert_eq!(
            playing_state(&stepped),
            (completed, loop_start, value),
            "seed={seed}"
        );

        starts.insert(loop_start);
    }
    assert!(starts.len() >= 2, "{starts:?}");
    assert!(saw_applied && saw_unapplied);
}

#[test]
fn zero_length_lap_finishes_at_first_iteration_start() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(500);
    request.duration = ms(0);
    request.iterations = count(3);
    request.iteration_delay = IterationDelay::Fixed(ms(1000));
    request.fill_mode = FillMode::Forwards;
    let result = rt.start_keyframe(request).expect("accepted");
    assert_eq!(result.end_time, Some(at_ms(500)));

    rt.tick(at_ms(500));
    assert!(!rt.has_instances());
    assert_eq!(rt.value("x"), Some(&applied(20.0)));
}

#[test]
fn one_tick_across_laps_and_gaps_gives_that_times_value() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.iterations = count(5);
    request.iteration_delay = IterationDelay::Fixed(ms(500));
    rt.start_keyframe(request).expect("accepted");

    rt.tick(at_ms(3700));
    assert_eq!(rt.value("x"), Some(&applied(17.0)));
    let instance = rt.instance_manager.get(1).expect("playing");
    assert_eq!(instance.loops_completed, 2);
    assert_eq!(instance.loop_start, at_ms(3000));
}

#[test]
fn tick_interval_does_not_move_iteration_starts() {
    let run = |request: KeyframeRequest, step: i64| {
        let mut rt = DolaRuntime::with_seed(3);
        rt.start_keyframe(request).expect("accepted");
        let mut t = 0;
        while t < 3700 {
            rt.tick(at_ms(t));
            t += step;
        }
        rt.tick(at_ms(3700));
        let instance = rt.instance_manager.get(1).expect("playing");
        (instance.loops_completed, instance.loop_start, held(&rt))
    };
    let fixed = || {
        let mut request = ramp(0);
        request.iterations = IterationCount::Infinite;
        request.iteration_delay = IterationDelay::Fixed(ms(500));
        request
    };
    let ranged = || {
        let mut request = ramp(0);
        request.iterations = IterationCount::Infinite;
        request.iteration_delay = IterationDelay::Range {
            min: ms(100),
            max: ms(900),
        };
        request
    };
    for make in [fixed as fn() -> KeyframeRequest, ranged] {
        let jump = run(make(), 10_000);
        assert_eq!(jump, run(make(), 700));
        assert_eq!(jump, run(make(), 16));
    }
}

#[test]
fn looped_discrete_track_switches_exactly_at_point_times() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = KeyframeRequest::new(
        "x",
        vec![
            discrete_point(0.0, "a"),
            discrete_point(0.5, "b"),
            discrete_point(1.0, "c"),
        ],
        ms(1000),
        at_ms(0),
    );
    request.iterations = count(2);
    rt.start_keyframe(request).expect("accepted");

    for (t, expected) in [
        (0, "a"),
        (499, "a"),
        (500, "b"),
        (999, "b"),
        (1000, "a"),
        (1499, "a"),
        (1500, "b"),
    ] {
        rt.tick(at_ms(t));
        assert_eq!(discrete_text(&rt).as_deref(), Some(expected), "t={t}");
    }
}

#[test]
fn intern_table_does_not_grow_after_playback_ends() {
    let mut rt = DolaRuntime::with_seed(0);
    let request = KeyframeRequest::new(
        "x",
        vec![discrete_point(0.0, "a"), discrete_point(1.0, "b")],
        ms(1000),
        at_ms(0),
    );
    rt.start_keyframe(request).expect("accepted");

    rt.tick(at_ms(0));
    let weak = match rt.value("x") {
        Some(EvaluatedValue::Keyframe(KeyframeSample::Applied {
            value: SampleValue::Discrete(rc),
            ..
        })) => Rc::downgrade(rc),
        other => panic!("expected a discrete value, got {other:?}"),
    };
    rt.tick(at_ms(2000));
    assert!(!rt.has_instances());
    assert!(weak.upgrade().is_none());
}

#[test]
fn value_by_name_is_last_ticked_time_and_changes_only_when_changed() {
    let mut rt = DolaRuntime::with_seed(0);
    let id = rt.subscribe("x");
    rt.start_keyframe(ramp(0)).expect("accepted");

    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&applied(15.0)));
    assert_eq!(rt.last_result().changes, vec![(id, applied(15.0))]);
    rt.tick(at_ms(500));
    assert!(rt.last_result().changes.is_empty());
    rt.tick(at_ms(700));
    assert_eq!(rt.value("x"), Some(&applied(17.0)));
    assert_eq!(rt.last_result().changes, vec![(id, applied(17.0))]);

    let mut rt = DolaRuntime::with_seed(0);
    let id = rt.subscribe("x");
    let request = KeyframeRequest::new(
        "x",
        vec![discrete_point(0.0, "a"), discrete_point(1.0, "b")],
        ms(1000),
        at_ms(0),
    );
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(0));
    assert_eq!(rt.last_result().changes.len(), 1);
    assert_eq!(rt.last_result().changes[0].0, id);
    rt.tick(at_ms(100));
    assert!(rt.last_result().changes.is_empty());
    rt.tick(at_ms(1000));
    assert_eq!(rt.last_result().changes, vec![(id, UNAPPLIED)]);
}

#[test]
fn finite_count_above_i32_max_is_clamped_to_i32_max_iterations() {
    let huge = |n: u32| {
        let mut request = ramp(0);
        request.iterations = count(n);
        request
    };
    let mut rt = DolaRuntime::with_seed(0);
    let clamped = rt.start_keyframe(huge(u32::MAX)).expect("accepted");
    let at_max = DolaRuntime::with_seed(0)
        .start_keyframe(huge(i32::MAX as u32))
        .expect("accepted");
    assert_eq!(clamped.end_time, Some(at_ms(i64::from(i32::MAX) * 1000)));
    assert_eq!(clamped.end_time, at_max.end_time);
}

#[test]
fn integer_variable_keeps_the_keyframe_value_unrounded() {
    let mut rt = documented();
    let request = linear("n", vec![point(0.0, 1.0), point(1.0, 2.5)], 0);
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(500));
    assert_eq!(rt.value("n"), Some(&applied(1.75)));
}

fn faded(value: f64, weight: f64) -> EvaluatedValue {
    EvaluatedValue::Keyframe(KeyframeSample::Applied {
        value: SampleValue::Scalar(value),
        weight,
    })
}

#[test]
fn stop_in_the_middle_leaves_the_variable_unapplied() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    rt.stop_keyframe("x");
    assert_eq!(held(&rt), Some(UNAPPLIED));
    rt.tick(at_ms(600));
    assert_eq!(held(&rt), Some(UNAPPLIED));
}

#[test]
fn fade_lowers_the_weight_per_tick_then_becomes_unapplied() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    rt.fade_keyframe(
        "x",
        at_ms(500),
        ms(1000),
        Some(EasingFunction::Named(EasingName::Linear)),
        7,
    );
    rt.tick(at_ms(1000));
    assert_eq!(held(&rt), Some(faded(15.0, 0.5)));
    rt.tick(at_ms(1250));
    assert_eq!(held(&rt), Some(faded(15.0, 0.25)));
    rt.tick(at_ms(1500));
    assert_eq!(held(&rt), Some(UNAPPLIED));
}

#[test]
fn fade_with_zero_length_stops_at_once() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    rt.fade_keyframe("x", at_ms(500), ms(0), None, 7);
    assert_eq!(held(&rt), Some(UNAPPLIED));
    rt.tick(at_ms(600));
    assert_eq!(held(&rt), Some(UNAPPLIED));
}

fn direct_from_current(to: f64, start_ms: i64) -> DirectRequest {
    DirectRequest {
        targets: vec![DirectTarget {
            variable: "x".to_string(),
            to,
            from: None,
        }],
        start_time: at_ms(start_ms),
        end_time: at_ms(start_ms + 1000),
        easing: None,
        range: None,
        tag: 0,
    }
}

#[test]
fn conclude_tagged_leaves_infinite_playback_and_does_not_count_it() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp(0);
    request.iterations = IterationCount::Infinite;
    request.tag = 5;
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(500));

    assert_eq!(rt.conclude_tagged(5), 0);
    rt.tick(at_ms(600));
    assert_eq!(held(&rt), Some(applied(16.0)));
}

#[test]
fn direct_change_starts_from_a_keyframe_value_of_weight_one() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    rt.start_direct(direct_from_current(100.0, 500))
        .expect("weight one is a starting point");
    rt.tick(at_ms(500));
    assert_eq!(rt.value("x"), Some(&EvaluatedValue::Float(15.0)));
}

#[test]
fn direct_change_without_start_is_rejected_for_unapplied_keyframe_value() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));
    rt.stop_keyframe("x");

    let err = rt
        .start_direct(direct_from_current(100.0, 600))
        .expect_err("unapplied has no starting point");
    assert!(matches!(
        err,
        RuntimeError::DirectRejected {
            reason: DirectRejection::NoStartValue,
            ..
        }
    ));
    assert_eq!(held(&rt), Some(UNAPPLIED));
}

#[test]
fn stop_variable_on_keyframe_leaves_unapplied() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp(0)).expect("accepted");
    rt.tick(at_ms(500));

    rt.stop_variable("x", at_ms(500));
    assert_eq!(held(&rt), Some(UNAPPLIED));
    rt.tick(at_ms(600));
    assert_eq!(held(&rt), Some(UNAPPLIED));
}

#[test]
fn next_change_waits_for_the_end_of_the_delay_and_runs_every_frame_inside_an_iteration() {
    let mut rt = DolaRuntime::with_seed(0);
    assert_eq!(rt.next_change(), NextChange::Never);
    let mut request = linear("x", vec![point(0.0, 0.0), point(1.0, 1.0)], 0);
    request.delay = delta_ms(500);
    rt.start_keyframe(request).expect("accepted");
    assert_eq!(rt.next_change(), NextChange::EveryFrame);

    rt.tick(at_ms(100));
    assert_eq!(rt.next_change(), NextChange::At(at_ms(500)));
    rt.tick(at_ms(600));
    assert_eq!(rt.next_change(), NextChange::EveryFrame);
    rt.tick(at_ms(1500));
    assert_eq!(rt.next_change(), NextChange::Never);
}

#[test]
fn next_change_answers_the_next_point_inside_a_discrete_iteration() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(linear(
        "x",
        vec![
            discrete_point(0.0, "a"),
            discrete_point(0.25, "b"),
            discrete_point(1.0, "c"),
        ],
        0,
    ))
    .expect("accepted");
    rt.tick(at_ms(100));
    assert_eq!(rt.next_change(), NextChange::At(at_ms(250)));
    rt.tick(at_ms(300));
    assert_eq!(rt.next_change(), NextChange::At(at_ms(1000)));
}

#[test]
fn next_change_is_every_frame_while_a_direct_change_runs() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(linear("x", vec![point(0.0, 0.0), point(1.0, 1.0)], 5000))
        .expect("accepted");
    let mut direct = direct_from_current(1.0, 0);
    direct.targets[0].variable = "y".to_string();
    direct.targets[0].from = Some(0.0);
    rt.start_direct(direct).expect("accepted");
    rt.tick(at_ms(100));
    assert_eq!(rt.next_change(), NextChange::EveryFrame);
}

fn assert_answer_is_the_first_switching_tick(
    duration_ms: u32,
    offset: f64,
    scale: f64,
    pause_ticks: i64,
) {
    let case =
        format!("duration {duration_ms} ms, offset {offset}, scale {scale}, pause {pause_ticks}");
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = KeyframeRequest::new(
        "x",
        vec![
            discrete_point(0.0, "a"),
            discrete_point(offset, "b"),
            discrete_point(1.0, "c"),
        ],
        ms(duration_ms),
        at_ms(0),
    );
    request.time_scale = TimeScale::new(scale).expect("valid scale");
    let group_id = rt.start_keyframe(request).expect("accepted").group_id;
    rt.tick(at_ms(0));
    if pause_ticks > 0 {
        let since = at_ms(0) + TimeDelta::from_ticks(1);
        rt.pause(group_id, since).expect("pause");
        let resumed = since + TimeDelta::from_ticks(pause_ticks);
        rt.resume(group_id, resumed).expect("resume");
        rt.tick(resumed);
    }
    let NextChange::At(answer) = rt.next_change() else {
        panic!("{case}: expected a time, got {:?}", rt.next_change());
    };
    rt.tick(answer - TimeDelta::from_ticks(1));
    assert_eq!(
        discrete_text(&rt).as_deref(),
        Some("a"),
        "{case}: one tick before"
    );
    rt.tick(answer);
    assert_eq!(
        discrete_text(&rt).as_deref(),
        Some("b"),
        "{case}: at the answer"
    );
}

#[test]
fn next_change_answers_the_tick_where_a_rounded_up_point_switches() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(linear(
        "x",
        vec![
            discrete_point(0.0, "a"),
            discrete_point(0.07, "b"),
            discrete_point(1.0, "c"),
        ],
        0,
    ))
    .expect("accepted");
    rt.tick(at_ms(0));
    assert_eq!(rt.next_change(), NextChange::At(at_ms(70)));
    rt.tick(at_ms(70) - TimeDelta::from_ticks(1));
    assert_eq!(discrete_text(&rt).as_deref(), Some("a"));
    rt.tick(at_ms(70));
    assert_eq!(discrete_text(&rt).as_deref(), Some("b"));
}

#[test]
fn next_change_is_the_first_switching_tick_across_offsets_durations_scales_and_pauses() {
    for duration_ms in [1, 3, 7, 100, 333, 1000, 1001, 4999, 60000] {
        for k in [1, 7, 70, 123, 290, 333, 500, 577, 999] {
            let offset = f64::from(k) / 1000.0;
            for (scale, pause_ticks) in [(1.0, 0), (1.0, 37), (0.3, 0), (2.5, 11), (7.0, 0)] {
                assert_answer_is_the_first_switching_tick(duration_ms, offset, scale, pause_ticks);
            }
        }
    }
}
