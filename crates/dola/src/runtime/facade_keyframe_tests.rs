use super::*;
use crate::document::DolaDocument;
use crate::easing::{EasingFunction, EasingName};
use crate::runtime::instance_state::InstanceState;
use crate::runtime::keyframe_types::{
    FillMode, IterationCount, IterationDelay, KeyframePoint, KeyframeRejection, KeyframeSample,
    PointValue, SampleValue,
};
use crate::runtime::types::{DirectRejection, DirectRequest, DirectTarget};
use crate::runtime::types::{EvaluatedValue, StartResult};
use crate::storyboard::{Storyboard, StoryboardEntry};
use crate::time::TimeScale;
use crate::time::testing::{at_ms, delta_ms, ms};
use crate::transition::{TransitionDef, TransitionRef, TransitionValue};
use crate::value::DynamicValue;
use crate::variable::AnimationVariableDef;
use std::collections::{BTreeMap, BTreeSet};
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

fn typed_document() -> DolaDocument {
    let float = || AnimationVariableDef::Float {
        initial: 0.0,
        min: None,
        max: None,
    };
    DolaDocument {
        schema_version: "1.0".to_string(),
        variable: BTreeMap::from([
            ("x".to_string(), float()),
            ("y".to_string(), float()),
            ("z".to_string(), float()),
            (
                "n".to_string(),
                AnimationVariableDef::Integer {
                    initial: 0,
                    min: None,
                    max: None,
                },
            ),
            (
                "obj".to_string(),
                AnimationVariableDef::Object {
                    initial: DynamicValue::Null,
                },
            ),
        ]),
        transition: BTreeMap::new(),
        storyboard: BTreeMap::from([(
            "doc".to_string(),
            Storyboard {
                time_scale: 1.0,
                loop_count: 1,
                interruption_policy: crate::storyboard::InterruptionPolicy::Trim,
                loop_offset: None,
                entry: vec![StoryboardEntry {
                    variable: Some("z".to_string()),
                    transition: Some(TransitionRef::Inline(TransitionDef {
                        from: Some(TransitionValue::Scalar(0.0)),
                        to: Some(TransitionValue::Scalar(1.0)),
                        duration: Some(ms(1000)),
                        ..Default::default()
                    })),
                    ..Default::default()
                }],
            },
        )]),
    }
}

fn documented() -> DolaRuntime {
    let mut rt = DolaRuntime::with_seed(0);
    rt.load_document(typed_document()).expect("loads");
    rt
}

fn rejection(result: Result<StartResult, RuntimeError>) -> (String, KeyframeRejection) {
    match result {
        Err(RuntimeError::KeyframeRejected { variable, reason }) => (variable, reason),
        other => panic!("expected a rejection: {other:?}"),
    }
}

fn rejected_reason(rt: &mut DolaRuntime, request: KeyframeRequest) -> KeyframeRejection {
    let variable = request.variable.clone();
    let (rejected_variable, reason) = rejection(rt.start_keyframe(request));
    assert_eq!(rejected_variable, variable);
    reason
}

fn reason_of(request: KeyframeRequest) -> KeyframeRejection {
    rejected_reason(&mut DolaRuntime::with_seed(0), request)
}

fn with_points(points: Vec<KeyframePoint>) -> KeyframeRequest {
    linear("x", points, 0)
}

fn full_ramp() -> Vec<KeyframePoint> {
    vec![point(0.0, 10.0), point(1.0, 20.0)]
}

#[test]
fn builder_defaults_play_back_with_ease_and_no_document() {
    let mut rt = DolaRuntime::with_seed(0);
    let request = KeyframeRequest::new("x", full_ramp(), ms(1000), at_ms(0));
    assert_eq!(request.time_scale, TimeScale::ONE);
    assert_eq!(request.delay, delta_ms(0));
    assert_eq!(request.iterations, count(1));
    assert_eq!(request.iteration_delay, IterationDelay::None);
    assert_eq!(request.fill_mode, FillMode::None);
    assert_eq!(request.range, None);

    let result = rt
        .start_keyframe(request)
        .expect("accepted without a document");
    assert_eq!(result.end_time, Some(at_ms(1000)));

    rt.tick(at_ms(0));
    assert_eq!(rt.value("x"), Some(&applied(10.0)));
    rt.tick(at_ms(500));
    match rt.value("x") {
        Some(EvaluatedValue::Keyframe(KeyframeSample::Applied {
            value: SampleValue::Scalar(v),
            weight,
        })) => {
            assert!(*v > 15.0 && *v < 20.0, "ease runs ahead of linear: {v}");
            assert_eq!(*weight, 1.0);
        }
        other => panic!("expected an applied scalar: {other:?}"),
    }
    rt.tick(at_ms(1000));
    assert_eq!(rt.value("x"), Some(&UNAPPLIED));
}

#[test]
fn missing_edge_point_is_rejected() {
    for points in [
        vec![],
        vec![point(0.0, 1.0)],
        vec![point(1.0, 1.0)],
        vec![point(0.0, 1.0), point(0.5, 2.0)],
        vec![point(0.25, 1.0), point(0.75, 2.0)],
    ] {
        assert_eq!(
            reason_of(with_points(points)),
            KeyframeRejection::MissingEdgePoint
        );
    }
}

#[test]
fn offset_out_of_range_or_not_finite_is_rejected() {
    for bad in [1.5, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut points = full_ramp();
        points.push(point(bad, 15.0));
        assert_eq!(
            reason_of(with_points(points)),
            KeyframeRejection::OffsetOutOfRange,
            "offset={bad}"
        );
    }
}

#[test]
fn not_finite_number_is_rejected() {
    let pair = |v: [f64; 2]| KeyframePoint {
        offset: 1.0,
        value: PointValue::Pair(v),
        easing: None,
    };
    let pair_start = KeyframePoint {
        offset: 0.0,
        value: PointValue::Pair([0.0, 0.0]),
        easing: None,
    };
    let quad = |v: [f64; 4]| KeyframePoint {
        offset: 1.0,
        value: PointValue::Quad(v),
        easing: None,
    };
    let quad_start = KeyframePoint {
        offset: 0.0,
        value: PointValue::Quad([0.0; 4]),
        easing: None,
    };
    for points in [
        vec![point(0.0, f64::NAN), point(1.0, 1.0)],
        vec![point(0.0, 0.0), point(1.0, f64::INFINITY)],
        vec![pair_start.clone(), pair([1.0, f64::NAN])],
        vec![quad_start.clone(), quad([1.0, 2.0, f64::NEG_INFINITY, 4.0])],
    ] {
        assert_eq!(reason_of(with_points(points)), KeyframeRejection::NotFinite);
    }
    for range in [f64::NAN..=1.0, 0.0..=f64::INFINITY] {
        let mut request = with_points(full_ramp());
        request.range = Some(range);
        assert_eq!(reason_of(request), KeyframeRejection::NotFinite);
    }
}

#[test]
fn inverted_gap_range_is_rejected() {
    let mut request = with_points(full_ramp());
    request.iterations = count(2);
    request.iteration_delay = IterationDelay::Range {
        min: ms(300),
        max: ms(100),
    };
    assert_eq!(
        reason_of(request),
        KeyframeRejection::IterationDelayInverted
    );
}

#[test]
fn inverted_value_range_is_rejected() {
    let mut request = with_points(full_ramp());
    request.range = Some(5.0..=1.0);
    assert_eq!(reason_of(request), KeyframeRejection::RangeInverted);
}

#[test]
fn mixed_value_kinds_are_rejected_but_default_mixes_freely() {
    for points in [
        vec![point(0.0, 1.0), discrete_point(1.0, "a")],
        vec![
            point(0.0, 1.0),
            KeyframePoint {
                offset: 1.0,
                value: PointValue::Pair([1.0, 2.0]),
                easing: None,
            },
        ],
    ] {
        assert_eq!(
            reason_of(with_points(points)),
            KeyframeRejection::MixedValueKinds
        );
    }

    let mut rt = DolaRuntime::with_seed(0);
    let with_default = vec![
        point(0.0, 1.0),
        KeyframePoint {
            offset: 1.0,
            value: PointValue::Default,
            easing: None,
        },
    ];
    rt.start_keyframe(with_points(with_default))
        .expect("default is outside the kind check");
}

#[test]
fn document_declared_type_must_match_the_point_values() {
    let mut rt = documented();
    let scalar_on_object = linear("obj", full_ramp(), 0);
    assert_eq!(
        rejected_reason(&mut rt, scalar_on_object),
        KeyframeRejection::NotNumericVariable
    );

    for variable in ["x", "n"] {
        let discrete = KeyframeRequest::new(
            variable,
            vec![discrete_point(0.0, "a"), discrete_point(1.0, "b")],
            ms(1000),
            at_ms(0),
        );
        assert_eq!(
            rejected_reason(&mut rt, discrete),
            KeyframeRejection::NotDiscreteVariable,
            "variable={variable}"
        );
    }

    let discrete_on_object = KeyframeRequest::new(
        "obj",
        vec![discrete_point(0.0, "a"), discrete_point(1.0, "b")],
        ms(1000),
        at_ms(0),
    );
    rt.start_keyframe(discrete_on_object)
        .expect("Object accepts discrete values");
}

#[test]
fn delay_or_duration_outside_the_time_type_is_rejected() {
    let mut request = linear("x", full_ramp(), 1000);
    request.delay = TimeDelta::MAX;
    assert_eq!(reason_of(request), KeyframeRejection::TimeOutOfRange);

    let mut request = linear("x", full_ramp(), -1000);
    request.delay = TimeDelta::MIN;
    assert_eq!(reason_of(request), KeyframeRejection::TimeOutOfRange);

    let mut request = with_points(full_ramp());
    request.duration = TimeSpan::MAX;
    request.time_scale = TimeScale::new(0.5).expect("valid scale");
    assert_eq!(reason_of(request), KeyframeRejection::TimeOutOfRange);
}

#[test]
fn infinite_lap_under_the_minimum_is_rejected_with_the_lap() {
    let infinite = |duration: TimeSpan| {
        let mut request = with_points(full_ramp());
        request.duration = duration;
        request.iterations = IterationCount::Infinite;
        request
    };

    assert_eq!(
        reason_of(infinite(ms(50))),
        KeyframeRejection::TooShortInfiniteLap { lap: ms(50) }
    );
    assert_eq!(
        reason_of(infinite(ms(0))),
        KeyframeRejection::TooShortInfiniteLap { lap: ms(0) }
    );

    let mut long_gap = infinite(ms(50));
    long_gap.iteration_delay = IterationDelay::Fixed(ms(5000));
    assert_eq!(
        reason_of(long_gap),
        KeyframeRejection::TooShortInfiniteLap { lap: ms(50) }
    );

    let mut fast = infinite(ms(1000));
    fast.time_scale = TimeScale::new(20.0).expect("valid scale");
    assert_eq!(
        reason_of(fast),
        KeyframeRejection::TooShortInfiniteLap { lap: ms(50) }
    );

    DolaRuntime::with_seed(0)
        .start_keyframe(infinite(ms(100)))
        .expect("the lower bound itself is accepted");
}

#[test]
fn request_with_two_reasons_returns_the_earlier_in_design_order() {
    let inverted_gap = |mut request: KeyframeRequest| {
        request.iterations = count(2);
        request.iteration_delay = IterationDelay::Range {
            min: ms(300),
            max: ms(100),
        };
        request
    };
    let inverted_range = |mut request: KeyframeRequest| {
        request.range = Some(5.0..=1.0);
        request
    };

    assert_eq!(
        reason_of(inverted_range(with_points(vec![point(0.0, 1.0)]))),
        KeyframeRejection::MissingEdgePoint
    );
    let mut offsets = full_ramp();
    offsets.push(point(2.0, f64::NAN));
    assert_eq!(
        reason_of(with_points(offsets)),
        KeyframeRejection::OffsetOutOfRange
    );
    assert_eq!(
        reason_of(inverted_gap(with_points(vec![
            point(0.0, f64::NAN),
            point(1.0, 1.0)
        ]))),
        KeyframeRejection::NotFinite
    );
    assert_eq!(
        reason_of(inverted_gap(with_points(vec![
            point(0.0, 1.0),
            discrete_point(1.0, "a")
        ]))),
        KeyframeRejection::MixedValueKinds
    );
    assert_eq!(
        rejected_reason(
            &mut documented(),
            inverted_gap(linear("obj", full_ramp(), 0))
        ),
        KeyframeRejection::NotNumericVariable
    );
    assert_eq!(
        reason_of(inverted_range(inverted_gap(with_points(full_ramp())))),
        KeyframeRejection::IterationDelayInverted
    );

    let mut range_and_time = inverted_range(with_points(full_ramp()));
    range_and_time.delay = TimeDelta::MAX;
    range_and_time.start_time = at_ms(1000);
    assert_eq!(reason_of(range_and_time), KeyframeRejection::RangeInverted);

    let mut time_and_lap = with_points(full_ramp());
    time_and_lap.delay = TimeDelta::MAX;
    time_and_lap.start_time = at_ms(1000);
    time_and_lap.duration = ms(50);
    time_and_lap.iterations = IterationCount::Infinite;
    assert_eq!(reason_of(time_and_lap), KeyframeRejection::TimeOutOfRange);
}

#[allow(clippy::type_complexity)]
fn state_snapshot(
    rt: &DolaRuntime,
) -> (
    u64,
    Vec<(u64, InstanceState)>,
    Vec<String>,
    Vec<Option<EvaluatedValue>>,
) {
    let mut names: Vec<String> = rt
        .timeline_manager
        .variable_names()
        .map(str::to_string)
        .collect();
    names.sort();
    (
        rt.next_group_id,
        rt.instance_manager
            .instances()
            .iter()
            .map(|(gid, inst)| (*gid, inst.state))
            .collect(),
        names,
        ["x", "y", "z", "n", "obj"]
            .map(|v| rt.value(v).cloned())
            .to_vec(),
    )
}

fn busy_runtime() -> DolaRuntime {
    let mut rt = documented();
    rt.start_keyframe(ramp(0)).expect("keyframe accepted");
    rt.start_direct(DirectRequest {
        targets: vec![DirectTarget {
            variable: "y".to_string(),
            to: 100.0,
            from: Some(0.0),
        }],
        start_time: at_ms(0),
        end_time: at_ms(1000),
        easing: None,
        range: None,
        tag: 0,
    })
    .expect("direct accepted");
    rt.start("doc", at_ms(0)).expect("document accepted");
    rt.tick(at_ms(500));
    rt
}

#[test]
fn rejected_requests_leave_every_running_thing_and_the_next_id_unchanged() {
    let mut rejected_runtime = busy_runtime();
    let mut control = busy_runtime();
    let before = state_snapshot(&rejected_runtime);
    assert_eq!(before, state_snapshot(&control));

    let mut too_short = ramp(500);
    too_short.duration = ms(10);
    too_short.iterations = IterationCount::Infinite;
    let mut out_of_range = ramp(500);
    out_of_range.delay = TimeDelta::MAX;
    out_of_range.start_time = at_ms(1000);
    let mut inverted = ramp(500);
    inverted.range = Some(2.0..=1.0);
    for request in [
        linear("x", vec![point(0.0, 0.0)], 500),
        linear("y", vec![point(0.0, f64::NAN), point(1.0, 1.0)], 500),
        linear("z", vec![point(0.0, 0.0), discrete_point(1.0, "a")], 500),
        linear("obj", full_ramp(), 500),
        too_short,
        out_of_range,
        inverted,
    ] {
        rejection(rejected_runtime.start_keyframe(request));
        assert_eq!(state_snapshot(&rejected_runtime), before);
    }

    rejected_runtime.tick(at_ms(700));
    control.tick(at_ms(700));
    assert_eq!(state_snapshot(&rejected_runtime), state_snapshot(&control));
    let next = rejected_runtime
        .start_keyframe(linear("n", full_ramp(), 700))
        .expect("accepted");
    let control_next = control
        .start_keyframe(linear("n", full_ramp(), 700))
        .expect("accepted");
    assert_eq!(next.group_id, control_next.group_id);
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
