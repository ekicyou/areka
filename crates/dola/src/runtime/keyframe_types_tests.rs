use super::*;

fn applied(value: SampleValue, weight: f64) -> KeyframeSample {
    KeyframeSample::Applied { value, weight }
}

#[test]
fn request_defaults() {
    let r = KeyframeRequest::new("x", vec![], TimeSpan::from_millis(500), TimePoint::ZERO);
    assert_eq!(r.easing, EasingFunction::Css("ease".parse().unwrap()));
    assert_eq!(r.time_scale, TimeScale::ONE);
    assert_eq!(r.delay, TimeDelta::ZERO);
    assert_eq!(r.iterations, IterationCount::Finite(NonZeroU32::MIN));
    assert_eq!(r.iteration_delay, IterationDelay::None);
    assert_eq!(r.fill_mode, FillMode::None);
    assert_eq!(r.range, None);
    assert_eq!(r.tag, 0);
    assert_eq!(IterationCount::default(), r.iterations);
}

#[test]
fn discrete_equality_is_pointer_identity() {
    let a = Rc::new(DynamicValue::Integer(1));
    let same = SampleValue::Discrete(Rc::clone(&a));
    let other = SampleValue::Discrete(Rc::new(DynamicValue::Integer(1)));
    assert_eq!(same, SampleValue::Discrete(a));
    assert_ne!(same, other);
}

#[test]
fn sample_equality() {
    assert_eq!(KeyframeSample::Unapplied, KeyframeSample::Unapplied);
    assert_eq!(
        applied(SampleValue::Scalar(1.0), 0.5),
        applied(SampleValue::Scalar(1.0), 0.5)
    );
    assert_ne!(
        applied(SampleValue::Scalar(1.0), 0.5),
        applied(SampleValue::Scalar(1.0), 1.0)
    );
    assert_ne!(
        applied(SampleValue::Scalar(1.0), 1.0),
        applied(SampleValue::Pair([1.0, 1.0]), 1.0)
    );
    assert_ne!(
        applied(SampleValue::Scalar(1.0), 1.0),
        KeyframeSample::Unapplied
    );
}
