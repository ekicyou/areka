use super::*;
use crate::easing::{EasingFunction, EasingName};
use crate::runtime::keyframe_types::{
    KeyframePoint, KeyframeRejection, KeyframeSample, PointValue, SampleValue,
};
use crate::runtime::types::EvaluatedValue;
use crate::time::testing::{at_ms, ms};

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
