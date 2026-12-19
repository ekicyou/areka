use super::*;

use crate::easing::EasingName;
use crate::runtime::types::EvaluatedValue;

fn css(s: &str) -> EasingFunction {
    EasingFunction::Css(s.parse().unwrap())
}

fn linear() -> EasingFunction {
    css("linear")
}

fn track(points: Vec<(f64, TrackValue, Option<EasingFunction>)>) -> PointTrack {
    PointTrack::new(points, linear(), FillMode::None, None)
}

fn applied(value: SampleValue, weight: f64) -> KeyframeSample {
    KeyframeSample::Applied { value, weight }
}

fn s(v: f64) -> TrackValue {
    TrackValue::Scalar(v)
}

fn discrete(n: i64) -> Rc<DynamicValue> {
    Rc::new(DynamicValue::Integer(n))
}

#[test]
fn points_are_sorted_and_the_last_of_equal_offsets_wins() {
    let t = track(vec![
        (1.0, s(10.0), None),
        (0.0, s(0.0), None),
        (0.5, s(5.0), None),
        (0.5, s(7.0), None),
    ]);
    assert_eq!(t.sample(0.5), applied(SampleValue::Scalar(7.0), 1.0));
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(3.5), 1.0));
    assert_eq!(t.sample(0.75), applied(SampleValue::Scalar(8.5), 1.0));
}

#[test]
fn segment_uses_start_point_easing_then_request_easing_never_offset_one_easing() {
    let ease_in = css("ease-in");
    let t = track(vec![
        (0.0, s(0.0), Some(ease_in.clone())),
        (0.5, s(10.0), None),
        (1.0, s(20.0), Some(css("steps(1)"))),
    ]);
    let e = apply_easing(0.5, Some(&ease_in));
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(10.0 * e), 1.0));
    assert_eq!(t.sample(0.75), applied(SampleValue::Scalar(15.0), 1.0));
}

#[test]
fn exactly_on_a_point_returns_its_value_without_easing() {
    let t = track(vec![
        (0.0, s(0.0), Some(css("steps(1)"))),
        (0.5, s(10.0), Some(css("steps(1, jump-start)"))),
        (1.0, s(20.0), None),
    ]);
    assert_eq!(t.sample(0.0), applied(SampleValue::Scalar(0.0), 1.0));
    assert_eq!(t.sample(0.5), applied(SampleValue::Scalar(10.0), 1.0));

    let d = track(vec![
        (0.0, s(0.0), None),
        (0.5, TrackValue::Default, None),
        (1.0, s(20.0), None),
    ]);
    assert_eq!(d.sample(0.5), KeyframeSample::Unapplied);
}

#[test]
fn default_start_weights_by_progress() {
    let t = track(vec![(0.0, TrackValue::Default, None), (1.0, s(10.0), None)]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(10.0), 0.25));
}

#[test]
fn default_end_weights_by_remaining_progress() {
    let t = track(vec![(0.0, s(10.0), None), (1.0, TrackValue::Default, None)]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(10.0), 0.75));
}

#[test]
fn default_on_both_ends_is_unapplied() {
    let t = track(vec![
        (0.0, TrackValue::Default, None),
        (0.5, TrackValue::Default, None),
        (1.0, s(1.0), None),
    ]);
    assert_eq!(t.sample(0.25), KeyframeSample::Unapplied);
}

#[test]
fn weight_reaching_zero_becomes_unapplied() {
    let t = track(vec![
        (0.0, s(10.0), Some(css("steps(1, jump-start)"))),
        (1.0, TrackValue::Default, None),
    ]);
    assert_eq!(t.sample(0.5), KeyframeSample::Unapplied);
}

#[test]
fn back_overshoot_reaches_value_and_weight_and_range_only_clamps_numbers() {
    let back = EasingFunction::Named(EasingName::BackIn);
    let e = apply_easing(0.25, Some(&back));
    assert!(e < 0.0);

    let free = track(vec![
        (0.0, s(0.0), Some(back.clone())),
        (1.0, s(10.0), None),
    ]);
    assert_eq!(
        free.sample(0.25),
        applied(SampleValue::Scalar(10.0 * e), 1.0)
    );

    let ranged = PointTrack::new(
        vec![(0.0, s(0.0), Some(back.clone())), (1.0, s(10.0), None)],
        linear(),
        FillMode::None,
        Some(0.0..=10.0),
    );
    assert_eq!(ranged.sample(0.25), applied(SampleValue::Scalar(0.0), 1.0));

    let weighted = PointTrack::new(
        vec![
            (0.0, TrackValue::Default, Some(back.clone())),
            (1.0, s(20.0), None),
        ],
        linear(),
        FillMode::None,
        Some(0.0..=10.0),
    );
    assert_eq!(weighted.sample(0.25), applied(SampleValue::Scalar(10.0), e));
}

#[test]
fn steps_from_default_stay_unapplied_until_the_first_step() {
    let t = track(vec![
        (0.0, TrackValue::Default, Some(css("steps(2)"))),
        (1.0, s(5.0), None),
    ]);
    assert_eq!(t.sample(0.25), KeyframeSample::Unapplied);
    assert_eq!(t.sample(0.75), applied(SampleValue::Scalar(5.0), 0.5));
}

#[test]
fn bundles_share_one_progress() {
    let ease_in = css("ease-in");
    let e = apply_easing(0.5, Some(&ease_in));
    let pair = track(vec![
        (0.0, TrackValue::Pair([0.0, 10.0]), Some(ease_in.clone())),
        (1.0, TrackValue::Pair([10.0, 30.0]), None),
    ]);
    assert_eq!(
        pair.sample(0.5),
        applied(
            SampleValue::Pair([lerp(0.0, 10.0, e), lerp(10.0, 30.0, e)]),
            1.0
        )
    );

    let quad = PointTrack::new(
        vec![
            (0.0, TrackValue::Quad([0.0, 0.0, 0.0, 0.0]), Some(ease_in)),
            (1.0, TrackValue::Quad([10.0, 20.0, 30.0, 40.0]), None),
        ],
        linear(),
        FillMode::None,
        Some(0.0..=5.0),
    );
    assert_eq!(
        quad.sample(0.5),
        applied(SampleValue::Quad([10.0 * e, 5.0, 5.0, 5.0]), 1.0)
    );
}

#[test]
fn bundle_default_is_one_point_for_all_numbers() {
    let t = track(vec![
        (0.0, TrackValue::Default, None),
        (1.0, TrackValue::Pair([3.0, 4.0]), None),
    ]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Pair([3.0, 4.0]), 0.25));
}

#[test]
fn discrete_values_switch_exactly_at_points() {
    let (a, b, c) = (discrete(1), discrete(2), discrete(3));
    let t = track(vec![
        (0.0, TrackValue::Discrete(Rc::clone(&a)), None),
        (0.5, TrackValue::Discrete(Rc::clone(&b)), None),
        (1.0, TrackValue::Discrete(Rc::clone(&c)), None),
    ]);
    assert_eq!(
        t.sample(0.25),
        applied(SampleValue::Discrete(Rc::clone(&a)), 1.0)
    );
    assert_eq!(
        t.sample(0.4999),
        applied(SampleValue::Discrete(Rc::clone(&a)), 1.0)
    );
    assert_eq!(
        t.sample(0.5),
        applied(SampleValue::Discrete(Rc::clone(&b)), 1.0)
    );
    assert_eq!(t.sample(0.75), applied(SampleValue::Discrete(b), 1.0));
}

#[test]
fn discrete_default_is_unapplied_while_shown() {
    let (a, c) = (discrete(1), discrete(3));
    let t = track(vec![
        (0.0, TrackValue::Discrete(Rc::clone(&a)), None),
        (0.5, TrackValue::Default, None),
        (1.0, TrackValue::Discrete(c), None),
    ]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Discrete(a), 1.0));
    assert_eq!(t.sample(0.5), KeyframeSample::Unapplied);
    assert_eq!(t.sample(0.75), KeyframeSample::Unapplied);
}

#[test]
fn keyframe_arm_equality() {
    let one = || EvaluatedValue::Keyframe(applied(SampleValue::Scalar(1.0), 1.0));
    let unapplied = || EvaluatedValue::Keyframe(KeyframeSample::Unapplied);
    assert_eq!(one(), one());
    assert_eq!(unapplied(), unapplied());
    assert_ne!(one(), unapplied());
    assert_ne!(
        one(),
        EvaluatedValue::Keyframe(applied(SampleValue::Scalar(1.0), 0.5))
    );
    assert_ne!(one(), EvaluatedValue::Float(1.0));
    assert_ne!(unapplied(), EvaluatedValue::Float(0.0));
}

#[test]
fn only_discrete_and_default_points() {
    let d = track(vec![
        (0.0, TrackValue::Discrete(discrete(1)), None),
        (1.0, TrackValue::Default, None),
    ]);
    assert!(d.only_discrete_and_default());
    let n = track(vec![(0.0, TrackValue::Default, None), (1.0, s(1.0), None)]);
    assert!(!n.only_discrete_and_default());
}

#[test]
fn next_offset_after_a_fraction() {
    let t = track(vec![
        (0.0, s(0.0), None),
        (0.5, s(1.0), None),
        (1.0, s(2.0), None),
    ]);
    assert_eq!(t.next_offset_after(0.0), Some(0.5));
    assert_eq!(t.next_offset_after(0.25), Some(0.5));
    assert_eq!(t.next_offset_after(0.5), Some(1.0));
    assert_eq!(t.next_offset_after(1.0), None);
}
