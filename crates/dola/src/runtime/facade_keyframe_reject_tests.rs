//! 要求の既定値と、受け付けない要求の理由・状態が変わらないことのテスト。

use super::tests::{UNAPPLIED, applied, count, discrete_point, linear, point, ramp};
use super::*;
use crate::document::DolaDocument;
use crate::runtime::instance_state::InstanceState;
use crate::runtime::keyframe_types::{
    FillMode, IterationCount, IterationDelay, KeyframePoint, KeyframeRejection, KeyframeSample,
    PointValue, SampleValue,
};
use crate::runtime::types::{DirectRequest, DirectTarget};
use crate::runtime::types::{EvaluatedValue, StartResult};
use crate::storyboard::{Storyboard, StoryboardEntry};
use crate::time::TimeScale;
use crate::time::testing::{at_ms, delta_ms, ms};
use crate::transition::{TransitionDef, TransitionRef, TransitionValue};
use crate::value::DynamicValue;
use crate::variable::AnimationVariableDef;
use std::collections::BTreeMap;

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

pub(super) fn documented() -> DolaRuntime {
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
