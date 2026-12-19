use super::*;
use crate::easing::{EasingFunction, EasingName};
use crate::runtime::keyframe_types::{
    FillMode, IterationCount, IterationDelay, KeyframePoint, KeyframeRejection, KeyframeSample,
    PointValue, SampleValue,
};
use crate::runtime::types::EvaluatedValue;
use crate::time::testing::{at_ms, delta_ms, ms};
use crate::value::DynamicValue;
use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::rc::Rc;

fn point(offset: f64, value: f64) -> KeyframePoint {
    KeyframePoint {
        offset,
        value: PointValue::Scalar(value),
        easing: None,
    }
}

fn linear(variable: &str, points: Vec<KeyframePoint>, start_ms: i64) -> KeyframeRequest {
    let mut request = KeyframeRequest::new(variable, points, ms(1000), at_ms(start_ms));
    request.easing = EasingFunction::Named(EasingName::Linear);
    request
}

fn applied(value: f64) -> EvaluatedValue {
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

const UNAPPLIED: EvaluatedValue = EvaluatedValue::Keyframe(KeyframeSample::Unapplied);

fn ramp(start_ms: i64) -> KeyframeRequest {
    linear("x", vec![point(0.0, 10.0), point(1.0, 20.0)], start_ms)
}

fn count(n: u32) -> IterationCount {
    IterationCount::Finite(NonZeroU32::new(n).expect("non-zero"))
}

fn held(rt: &DolaRuntime) -> Option<EvaluatedValue> {
    rt.value("x").cloned()
}

fn discrete_point(offset: f64, text: &str) -> KeyframePoint {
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
