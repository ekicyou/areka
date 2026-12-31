use super::stack;
use crate::keyframe::{Axes, Composition, KeyframeTarget as Target};

const WEIGHTS: [f64; 3] = [0.0, 0.25, 1.0];

/// 3 つの当て具合の答えを並べて比べる。期待値はどれも 2 進で正確な数。
fn check(targets: &[Target], composition: Composition, under: f64, value: f64, expected: [f64; 3]) {
    for target in targets {
        let got = WEIGHTS.map(|weight| stack(target, composition, under, value, weight));
        assert_eq!(got, expected, "{target:?} {composition:?}");
    }
}

fn additive() -> Vec<Target> {
    let mut targets = vec![Target::Rotate];
    for axes in [Axes::Both, Axes::X, Axes::Y] {
        targets.extend([Target::Translate(axes), Target::Skew(axes)]);
    }
    targets
}

fn multiplicative() -> Vec<Target> {
    let mut targets = vec![Target::Alpha];
    targets.extend([Axes::Both, Axes::X, Axes::Y].map(Target::Scaling));
    targets
}

#[test]
fn add_sums_offsets_and_angles() {
    check(&additive(), Composition::Add, 10.0, 4.0, [10.0, 11.0, 14.0]);
}

#[test]
fn add_multiplies_scaling_and_alpha() {
    check(
        &multiplicative(),
        Composition::Add,
        0.5,
        3.0,
        [0.5, 0.75, 1.5],
    );
    check(
        &multiplicative(),
        Composition::Add,
        2.0,
        -1.0,
        [2.0, 1.0, -2.0],
    );
}

#[test]
fn replace_interpolates_from_under_for_every_target() {
    let mut targets = additive();
    targets.extend(multiplicative());
    targets.extend([Target::Clipping, Target::Image]);
    check(&targets, Composition::Replace, 10.0, 4.0, [10.0, 8.5, 4.0]);
}

/// 切り抜きと画像は置き換えだけなので、`add` で呼んでも置き換えと同じ答えになる。
#[test]
fn add_on_clipping_and_image_answers_as_replace() {
    let targets = [Target::Clipping, Target::Image];
    check(&targets, Composition::Add, 10.0, 4.0, [10.0, 8.5, 4.0]);
}

#[test]
fn overshooting_weight_and_negative_values_are_not_clamped() {
    let got = [
        stack(&Target::Rotate, Composition::Add, 10.0, -4.0, 1.5),
        stack(&Target::Alpha, Composition::Add, 1.0, 0.0, 1.5),
        stack(
            &Target::Scaling(Axes::X),
            Composition::Replace,
            1.0,
            -1.0,
            1.5,
        ),
        stack(&Target::Alpha, Composition::Replace, 0.0, 1.0, -0.5),
    ];
    assert_eq!(got, [4.0, -0.5, -2.0, -0.5]);
}
