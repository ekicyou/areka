//! 重ねる順・軸への振り分け・収め方・絵に掛ける順のテスト。

use super::*;
use crate::keyframe::Axes::{Both, X, Y};
use Composition::{Add, Replace};
use KeyframeTarget::{Alpha, Rotate, Scaling, Skew, Translate};

/// 対象・重ね方・値（1 軸の名前は 1 つ目だけ）・当て具合。
type Motion = (KeyframeTarget, Composition, [f64; 2], f64);

const CENTER: (f64, f64) = (3.0, 4.0);

const BASIS: Basis = Basis {
    em: 12.0,
    size: (10.0, 20.0),
    source: (30.0, 40.0),
    shown: [1.0, 2.0, 3.0, 4.0],
};

fn layered(motions: &[Motion], center: (f64, f64)) -> Look {
    let mut layers = Layers::new(&BASIS);
    for (target, composition, [first, second], weight) in motions {
        let mut rows = [[0.0; 4]; 2];
        rows[0][0] = *first;
        match target {
            Translate(_) => rows[1][0] = *second,
            _ => rows[0][1] = *second,
        }
        let weight = *weight;
        layers.put(target, *composition, &Sampled { rows, weight }, &BASIS);
    }
    layers.look(center)
}

fn plain() -> Look {
    Look {
        center: Some((3.0, 4.0)),
        ..Look::default()
    }
}

#[track_caller]
fn check(motions: &[Motion], expected: Look) {
    let got = layered(motions, CENTER);
    let numbers = |look: &Look| {
        [
            look.translate.0,
            look.translate.1,
            look.scale.0,
            look.scale.1,
            look.skew.0,
            look.skew.1,
            look.rotate,
            look.opacity,
        ]
    };
    let near = numbers(&got)
        .iter()
        .zip(numbers(&expected))
        .all(|(got, expected)| (got - expected).abs() < 1e-5);
    assert!(
        near && got.center == expected.center && got.crop == expected.crop,
        "{motions:?}\n got: {got:?}\nwant: {expected:?}"
    );
}

#[test]
fn nothing_put_leaves_the_picture_as_it_is() {
    check(&[], plain());
    assert!(layered(&[], CENTER).is_identity());
}

#[test]
fn each_target_changes_only_its_own_axes() {
    let cases = [
        (Translate(Both), (5.0, 7.0), "translate"),
        (Translate(X), (5.0, 0.0), "translate"),
        (Translate(Y), (0.0, 5.0), "translate"),
        (Scaling(Both), (5.0, 7.0), "scale"),
        (Scaling(X), (5.0, 1.0), "scale"),
        (Scaling(Y), (1.0, 5.0), "scale"),
        (Skew(Both), (5.0, 7.0), "skew"),
        (Skew(X), (5.0, 0.0), "skew"),
        (Skew(Y), (0.0, 5.0), "skew"),
    ];
    for composition in [Add, Replace] {
        for (target, pair, field) in &cases {
            let second = match target {
                Translate(Both) | Scaling(Both) | Skew(Both) => 7.0,
                _ => 0.0,
            };
            let mut expected = plain();
            match *field {
                "translate" => expected.translate = *pair,
                "scale" => expected.scale = *pair,
                _ => expected.skew = *pair,
            }
            check(
                &[(target.clone(), composition, [5.0, second], 1.0)],
                expected,
            );
        }
        check(
            &[(Rotate, composition, [30.0, 0.0], 1.0)],
            Look {
                rotate: 30.0,
                ..plain()
            },
        );
        check(
            &[(Alpha, composition, [0.25, 0.0], 1.0)],
            Look {
                opacity: 0.25,
                ..plain()
            },
        );
    }
}

#[test]
fn add_sums_offsets_and_angles_and_multiplies_scaling_and_alpha() {
    check(
        &[
            (Translate(Both), Add, [1.0, 2.0], 1.0),
            (Scaling(Both), Add, [2.0, 3.0], 1.0),
            (Skew(Both), Add, [10.0, 20.0], 1.0),
            (Rotate, Add, [30.0, 0.0], 1.0),
            (Alpha, Add, [0.5, 0.0], 1.0),
            (Translate(Both), Add, [4.0, 8.0], 1.0),
            (Scaling(Both), Add, [0.5, 4.0], 1.0),
            (Skew(Both), Add, [1.0, 2.0], 1.0),
            (Rotate, Add, [-5.0, 0.0], 1.0),
            (Alpha, Add, [0.5, 0.0], 1.0),
        ],
        Look {
            translate: (5.0, 10.0),
            scale: (1.0, 12.0),
            skew: (11.0, 22.0),
            rotate: 25.0,
            opacity: 0.25,
            ..plain()
        },
    );
}

#[test]
fn the_order_of_add_and_replace_changes_the_answer() {
    let moved = (Translate(Both), Add, [1.0, 2.0], 1.0);
    let placed = (Translate(Both), Replace, [10.0, 20.0], 1.0);
    let at = |translate| Look {
        translate,
        ..plain()
    };
    check(&[moved.clone(), placed.clone()], at((10.0, 20.0)));
    check(&[placed, moved], at((11.0, 22.0)));

    let grown = (Scaling(Both), Add, [2.0, 4.0], 1.0);
    let sized = (Scaling(Both), Replace, [3.0, 5.0], 1.0);
    let sizes = |scale| Look { scale, ..plain() };
    check(&[grown.clone(), sized.clone()], sizes((3.0, 5.0)));
    check(&[sized, grown], sizes((6.0, 20.0)));
}

#[test]
fn a_one_axis_replace_leaves_the_other_axis_as_it_was() {
    let both = (Translate(Both), Add, [1.0, 2.0], 1.0);
    let at = |translate| Look {
        translate,
        ..plain()
    };
    let x = (Translate(X), Replace, [10.0, 0.0], 1.0);
    check(&[both.clone(), x.clone()], at((10.0, 2.0)));
    check(&[x, both.clone()], at((11.0, 2.0)));

    let y = (Translate(Y), Replace, [10.0, 0.0], 1.0);
    check(&[both.clone(), y.clone()], at((1.0, 10.0)));
    check(&[y, both], at((1.0, 12.0)));
}

/// `default` は、`add` では何もしない数、`replace` では前までの答え。
#[test]
fn a_partial_weight_blends_from_the_value_without_the_motion() {
    check(
        &[
            (Translate(Both), Add, [10.0, 20.0], 1.0),
            (Translate(Both), Add, [8.0, 4.0], 0.25),
            (Scaling(Both), Add, [2.0, 4.0], 1.0),
            (Scaling(Both), Add, [3.0, 0.5], 0.5),
            (Rotate, Add, [40.0, 0.0], 0.25),
            (Alpha, Add, [0.2, 0.0], 0.5),
        ],
        Look {
            translate: (12.0, 21.0),
            scale: (4.0, 3.0),
            rotate: 10.0,
            opacity: 0.6,
            ..plain()
        },
    );
    check(
        &[
            (Translate(Both), Add, [10.0, 20.0], 1.0),
            (Translate(Both), Replace, [2.0, 40.0], 0.25),
            (Scaling(Both), Add, [2.0, 4.0], 1.0),
            (Scaling(Both), Replace, [3.0, 0.0], 0.5),
            (Skew(Both), Replace, [40.0, 20.0], 0.25),
            (Alpha, Replace, [0.2, 0.0], 0.5),
        ],
        Look {
            translate: (8.0, 25.0),
            scale: (2.5, 2.0),
            skew: (10.0, 5.0),
            opacity: 0.6,
            ..plain()
        },
    );
}

#[test]
fn alpha_is_clamped_only_after_everything_is_put() {
    for (alphas, opacity) in [
        (&[0.5, 3.0, 0.5][..], 0.75),
        (&[3.0, 0.25], 0.75),
        (&[0.5, 3.0], 1.0),
        (&[-0.5], 0.0),
        (&[-0.5, -1.0], 0.5),
    ] {
        let motions: Vec<_> = alphas
            .iter()
            .map(|alpha| (Alpha, Add, [*alpha, 0.0], 1.0))
            .collect();
        check(&motions, Look { opacity, ..plain() });
    }
}

#[test]
fn overshoot_and_negative_scaling_pass_through() {
    check(
        &[
            (Translate(Both), Add, [10.0, -20.0], 1.5),
            (Scaling(Both), Replace, [-1.0, 3.0], 1.5),
            (Skew(Both), Add, [80.0, -80.0], 1.5),
            (Rotate, Add, [400.0, 0.0], 1.5),
        ],
        Look {
            translate: (15.0, -30.0),
            scale: (-2.0, 4.0),
            skew: (120.0, -120.0),
            rotate: 600.0,
            ..plain()
        },
    );
}

#[track_caller]
fn check_point(motions: &[Motion], center: (f64, f64), from: (f32, f32), to: (f32, f32)) {
    let matrix = layered(motions, center).matrix((10, 10)).unwrap();
    let (x, y) = matrix.map(from);
    assert!(
        (x - to.0).abs() < 1e-4 && (y - to.1).abs() < 1e-4,
        "{motions:?}: {:?}",
        (x, y)
    );
}

#[test]
fn a_negative_scaling_mirrors_the_picture_on_its_axis() {
    for (axes, to) in [(X, (9.0, 2.0)), (Y, (1.0, 8.0))] {
        let mirrored = [(Scaling(axes), Add, [-1.0, 0.0], 1.0)];
        check_point(&mirrored, (5.0, 5.0), (1.0, 2.0), to);
    }
}

/// (1, 1) は、倍率で (2, 1)、せん断で (3, 1)、回転で (-1, 3)、位置のずれで (9, 3)。
#[test]
fn the_picture_is_transformed_in_the_same_order_however_the_motions_are_written() {
    let mut motions = [
        (Scaling(X), Add, [2.0, 0.0], 1.0),
        (Skew(X), Add, [45.0, 0.0], 1.0),
        (Rotate, Add, [90.0, 0.0], 1.0),
        (Translate(X), Add, [10.0, 0.0], 1.0),
    ];
    for _ in 0..motions.len() {
        check_point(&motions, (0.0, 0.0), (1.0, 1.0), (9.0, 3.0));
        motions.rotate_left(1);
    }
    motions.reverse();
    check_point(&motions, (0.0, 0.0), (1.0, 1.0), (9.0, 3.0));
}
