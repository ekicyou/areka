use super::*;

fn css(shape: CssShape) -> CssEasing {
    CssEasing { shape }
}

fn bezier(x1: f64, y1: f64, x2: f64, y2: f64) -> CssEasing {
    css(CssShape::CubicBezier { x1, y1, x2, y2 })
}

fn steps(count: u32, position: StepPosition) -> CssEasing {
    css(CssShape::Steps { count, position })
}

fn points(stops: &[(f64, f64)]) -> CssEasing {
    css(CssShape::LinearPoints(
        stops
            .iter()
            .map(|&(output, input_percent)| LinearStop {
                output,
                input_percent,
            })
            .collect(),
    ))
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() < tolerance,
        "actual {actual}, expected {expected}"
    );
}

fn reference_bezier(x1: f64, y1: f64, x2: f64, y2: f64, progress: f64) -> f64 {
    let coord = |a: f64, b: f64, t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if coord(x1, x2, mid) < progress {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    coord(y1, y2, (lo + hi) / 2.0)
}

const KEYWORDS: [CssShape; 5] = [
    CssShape::Linear,
    CssShape::Ease,
    CssShape::EaseIn,
    CssShape::EaseOut,
    CssShape::EaseInOut,
];

#[test]
fn linear_keyword_returns_progress() {
    let easing = css(CssShape::Linear);
    for p in [0.0, 0.1, 0.5, 0.75, 1.0] {
        assert_eq!(easing.evaluate(p), p);
    }
}

#[test]
fn keywords_match_css_reference_values() {
    assert_near(css(CssShape::Ease).evaluate(0.5), 0.802403, 1e-6);
    assert_near(css(CssShape::Ease).evaluate(0.25), 0.408511, 1e-6);
    assert_near(css(CssShape::EaseIn).evaluate(0.5), 0.315357, 1e-6);
    assert_near(css(CssShape::EaseOut).evaluate(0.5), 0.684643, 1e-6);
    assert_near(css(CssShape::EaseInOut).evaluate(0.25), 0.129162, 1e-6);
}

#[test]
fn keywords_equal_their_cubic_bezier() {
    let pairs = [
        (CssShape::Ease, bezier(0.25, 0.1, 0.25, 1.0)),
        (CssShape::EaseIn, bezier(0.42, 0.0, 1.0, 1.0)),
        (CssShape::EaseOut, bezier(0.0, 0.0, 0.58, 1.0)),
        (CssShape::EaseInOut, bezier(0.42, 0.0, 0.58, 1.0)),
    ];
    for (keyword, curve) in pairs {
        let keyword = css(keyword);
        for i in 0..=20 {
            let p = f64::from(i) / 20.0;
            assert_eq!(keyword.evaluate(p), curve.evaluate(p));
        }
    }
}

#[test]
fn keywords_and_bezier_hit_zero_and_one_exactly() {
    let mut shapes: Vec<CssEasing> = KEYWORDS.into_iter().map(css).collect();
    shapes.push(bezier(0.34, 1.56, 0.64, 1.0));
    shapes.push(bezier(0.5, -2.0, 0.5, 3.0));
    for easing in shapes {
        assert_eq!(easing.evaluate(0.0), 0.0, "{easing:?}");
        assert_eq!(easing.evaluate(1.0), 1.0, "{easing:?}");
    }
}

#[test]
fn bezier_overshoot_is_not_clamped() {
    assert!(bezier(0.34, 1.56, 0.64, 1.0).evaluate(0.5) > 1.0);
    assert!(bezier(0.36, 0.0, 0.66, -0.56).evaluate(0.5) < 0.0);
}

#[test]
fn bezier_matches_reference_across_x_controls() {
    let ys = [(0.1, 1.0), (-0.5, 1.5), (2.0, -1.0), (0.0, 0.0), (1.0, 1.0)];
    for xi in 0..=10 {
        for xj in 0..=10 {
            let (x1, x2) = (f64::from(xi) / 10.0, f64::from(xj) / 10.0);
            for &(y1, y2) in &ys {
                let easing = bezier(x1, y1, x2, y2);
                for k in 1..40 {
                    let p = f64::from(k) / 40.0;
                    assert_near(
                        easing.evaluate(p),
                        reference_bezier(x1, y1, x2, y2, p),
                        1e-6,
                    );
                }
            }
        }
    }
}

#[test]
fn steps_end_and_start_samples() {
    assert_eq!(steps(4, StepPosition::End).evaluate(0.3), 0.25);
    assert_eq!(steps(4, StepPosition::JumpEnd).evaluate(0.3), 0.25);
    assert_eq!(steps(4, StepPosition::Start).evaluate(0.3), 0.5);
    assert_eq!(steps(4, StepPosition::JumpStart).evaluate(0.3), 0.5);
}

#[test]
fn steps_each_position_at_zero_middle_and_one() {
    use StepPosition::*;
    let cases = [
        (JumpStart, [0.25, 0.75, 1.0]),
        (Start, [0.25, 0.75, 1.0]),
        (JumpEnd, [0.0, 0.5, 1.0]),
        (End, [0.0, 0.5, 1.0]),
        (JumpNone, [0.0, 2.0 / 3.0, 1.0]),
        (JumpBoth, [0.2, 0.6, 1.0]),
    ];
    for (position, [at0, at_mid, at1]) in cases {
        let easing = steps(4, position);
        assert_eq!(easing.evaluate(0.0), at0, "{position:?}");
        assert_eq!(easing.evaluate(0.5), at_mid, "{position:?}");
        assert_eq!(easing.evaluate(1.0), at1, "{position:?}");
    }
}

#[test]
fn step_start_and_step_end_forms() {
    let step_start = steps(1, StepPosition::Start);
    assert_eq!(step_start.evaluate(0.0), 1.0);
    assert_eq!(step_start.evaluate(0.5), 1.0);
    let step_end = steps(1, StepPosition::End);
    assert_eq!(step_end.evaluate(0.0), 0.0);
    assert_eq!(step_end.evaluate(0.99), 0.0);
    assert_eq!(step_end.evaluate(1.0), 1.0);
    assert_eq!(steps(2, StepPosition::JumpStart).evaluate(0.0), 0.5);
}

#[test]
fn steps_with_huge_count() {
    let easing = steps(u32::MAX, StepPosition::JumpBoth);
    let v = easing.evaluate(0.5);
    assert!(v.is_finite() && (0.0..=1.0).contains(&v));
    assert_eq!(easing.evaluate(1.0), 1.0);
}

#[test]
fn linear_points_interpolate_between_points() {
    assert_eq!(
        points(&[(0.0, 0.0), (0.25, 75.0), (1.0, 100.0)]).evaluate(0.375),
        0.125
    );
    assert_near(
        points(&[(0.0, 0.0), (0.25, 75.0), (1.0, 100.0)]).evaluate(0.875),
        0.625,
        1e-12,
    );
}

#[test]
fn linear_points_extrapolate_outside_the_points() {
    let easing = points(&[(0.0, 20.0), (1.0, 80.0)]);
    assert_near(easing.evaluate(0.1), -1.0 / 6.0, 1e-12);
    assert_near(easing.evaluate(0.9), 7.0 / 6.0, 1e-12);
}

#[test]
fn linear_points_with_extreme_numbers_stay_finite() {
    let wide = points(&[(0.0, -1.7e308), (2.0, 1.7e308)]);
    assert_eq!(wide.evaluate(0.5), 1.0);
    let tall = points(&[(-1.7e308, 0.0), (1.7e308, 100.0)]);
    assert_eq!(tall.evaluate(0.0), -1.7e308);
    assert_eq!(tall.evaluate(0.5), 0.0);
    assert_eq!(tall.evaluate(1.0), 1.7e308);
    assert_eq!(points(&[(0.0, 0.0), (1e308, 100.0)]).evaluate(0.5), 5e307);
    let steep = points(&[(0.0, 0.0), (1e308, 1e-300)]);
    assert_eq!(steep.evaluate(1.0), f64::MAX);
    let steep_down = points(&[(1e308, 99.0), (-1e308, 100.0)]);
    assert_eq!(steep_down.evaluate(0.0), f64::MAX);
}

#[test]
fn linear_points_step_at_equal_inputs() {
    let easing = points(&[(0.0, 0.0), (0.0, 50.0), (1.0, 50.0), (1.0, 100.0)]);
    assert_eq!(easing.evaluate(0.25), 0.0);
    assert_eq!(easing.evaluate(0.5), 1.0);
    assert_eq!(easing.evaluate(0.75), 1.0);
}

#[test]
fn linear_points_equal_last_inputs_step_to_last_output() {
    let easing = points(&[(0.0, 0.0), (0.5, 100.0), (1.0, 100.0)]);
    assert_eq!(easing.evaluate(1.0), 1.0);
    assert_eq!(easing.evaluate(0.5), 0.25);
}

#[test]
fn out_of_range_and_non_finite_progress_is_clamped() {
    let mut shapes: Vec<CssEasing> = KEYWORDS.into_iter().map(css).collect();
    shapes.push(bezier(0.34, 1.56, 0.64, 1.0));
    shapes.push(steps(4, StepPosition::JumpBoth));
    shapes.push(points(&[(0.0, 20.0), (1.0, 80.0)]));
    for easing in shapes {
        let at0 = easing.evaluate(0.0);
        let at1 = easing.evaluate(1.0);
        assert_eq!(easing.evaluate(-1.0), at0, "{easing:?}");
        assert_eq!(easing.evaluate(f64::NEG_INFINITY), at0, "{easing:?}");
        assert_eq!(easing.evaluate(f64::NAN), at0, "{easing:?}");
        assert_eq!(easing.evaluate(2.0), at1, "{easing:?}");
        assert_eq!(easing.evaluate(f64::INFINITY), at1, "{easing:?}");
    }
}

const POSITIONS: [StepPosition; 6] = [
    StepPosition::JumpStart,
    StepPosition::JumpEnd,
    StepPosition::JumpNone,
    StepPosition::JumpBoth,
    StepPosition::Start,
    StepPosition::End,
];

fn assert_holds(easing: &CssEasing, p: f64) -> f64 {
    let end = easing.holds_until(p).unwrap();
    let value = easing.evaluate(p);
    assert!(p < end && end <= 1.0, "{easing:?} at {p}: {end}");
    for held in [p.midpoint(end), end.next_down()] {
        if held < end {
            assert_eq!(easing.evaluate(held), value, "{easing:?} at {held}");
            assert_eq!(easing.holds_until(held), Some(end), "{easing:?} at {held}");
        }
    }
    end
}

#[test]
fn steps_hold_until_the_next_step() {
    for position in POSITIONS {
        let easing = steps(4, position);
        for (p, end) in [
            (0.0, 0.25),
            (0.2, 0.25),
            (0.25, 0.5),
            (0.5, 0.75),
            (0.9, 1.0),
        ] {
            assert_eq!(easing.holds_until(p), Some(end), "{position:?} at {p}");
        }
    }
    for text in ["step-start", "step-end"] {
        let easing: CssEasing = text.parse().unwrap();
        assert_eq!(easing.holds_until(0.0), Some(1.0), "{text}");
        assert_eq!(easing.holds_until(0.7), Some(1.0), "{text}");
    }
}

#[test]
fn step_holds_end_exactly_where_the_answer_jumps() {
    for position in POSITIONS {
        for count in (2..=120).chain([1000, 4095]) {
            let easing = steps(count, position);
            let mut p = 0.0;
            let mut holds = 0;
            while p < 1.0 {
                let end = assert_holds(&easing, p);
                if end < 1.0 {
                    assert_ne!(
                        easing.evaluate(end),
                        easing.evaluate(p),
                        "{easing:?} at {end}"
                    );
                }
                p = end;
                holds += 1;
            }
            assert_eq!(holds, count, "{easing:?}");
        }
        let huge = steps(u32::MAX, position);
        for p in [0.0, 0.1, 0.5, 0.999, 1.0f64.next_down()] {
            assert_holds(&huge, p);
        }
    }
}

#[test]
fn linear_points_hold_only_on_flat_parts() {
    let plateau = points(&[
        (0.0, 0.0),
        (0.5, 30.0),
        (0.5, 40.0),
        (0.5, 70.0),
        (1.0, 100.0),
    ]);
    assert_eq!(plateau.holds_until(0.1), None);
    let end = assert_holds(&plateau, 0.3);
    assert_near(end, 0.7, 1e-15);
    assert_eq!(assert_holds(&plateau, 0.5), end);
    assert_eq!(plateau.holds_until(end), None);

    let jump = points(&[(0.0, 0.0), (0.0, 50.0), (1.0, 50.0), (1.0, 100.0)]);
    assert_eq!(assert_holds(&jump, 0.0), 0.5);
    assert_eq!(jump.evaluate(0.5), 1.0);
    assert_eq!(assert_holds(&jump, 0.5), 1.0);

    let short = points(&[(0.0, 20.0), (0.0, 40.0), (1.0, 60.0), (1.0, 60.0)]);
    assert_near(assert_holds(&short, 0.0), 0.4, 1e-15);
    assert_eq!(short.holds_until(0.5), None);
    assert_eq!(assert_holds(&short, 0.8), 1.0);

    let beyond = points(&[(0.0, 0.0), (1.0, 50.0), (1.0, 150.0), (0.0, 200.0)]);
    assert_eq!(assert_holds(&beyond, 0.6), 1.0);
}

#[test]
fn linear_holds_end_exactly_where_the_answer_jumps() {
    for i in 1..1000 {
        let easing = points(&[
            (0.0, 0.0),
            (0.0, f64::from(i) / 10.0),
            (1.0, f64::from(i) / 10.0),
            (1.0, 100.0),
        ]);
        let end = assert_holds(&easing, 0.0);
        assert_eq!(easing.evaluate(end), 1.0, "{easing:?}");
    }
}

#[test]
fn moving_shapes_and_progress_out_of_range_have_no_hold() {
    let curves = [
        bezier(0.3, 0.0, 0.7, 1.0),
        points(&[(0.0, 0.0), (1.0, 100.0)]),
    ];
    for easing in KEYWORDS.into_iter().map(css).chain(curves) {
        for p in [0.0, 0.5, 0.99] {
            assert_eq!(easing.holds_until(p), None, "{easing:?} at {p}");
        }
    }
    for p in [-0.1, 1.0, f64::NAN] {
        assert_eq!(steps(4, StepPosition::End).holds_until(p), None, "{p}");
    }
}

fn assert_round_trips(easing: &CssEasing) {
    let text = easing.to_string();
    let back: CssEasing = text.parse().unwrap_or_else(|e| panic!("{text:?}: {e}"));
    let mut expected = easing.clone();
    if let CssShape::Steps { position, .. } = &mut expected.shape
        && *position == StepPosition::JumpEnd
    {
        *position = StepPosition::End;
    }
    assert_eq!(back, expected, "{text}");
    for i in 0..=20 {
        let p = f64::from(i) / 20.0;
        assert_eq!(back.evaluate(p).to_bits(), easing.evaluate(p).to_bits());
    }
}

#[test]
fn display_round_trips_every_shape_kind() {
    let positions = [
        StepPosition::JumpStart,
        StepPosition::JumpEnd,
        StepPosition::JumpNone,
        StepPosition::JumpBoth,
        StepPosition::Start,
        StepPosition::End,
    ];
    let mut all = vec![
        css(CssShape::Linear),
        css(CssShape::Ease),
        css(CssShape::EaseIn),
        css(CssShape::EaseOut),
        css(CssShape::EaseInOut),
        bezier(0.2, 0.0, 0.0, 1.0),
        bezier(0.1, -1.5, 0.9, 2.5),
        bezier(0.0, 0.1, 1.0, 0.3),
        points(&[(0.0, 0.0), (0.5, 25.0), (1.0, 100.0)]),
        points(&[(-1.0, 0.0), (2.0, 30.0), (0.0, 30.0), (1.0, 100.0)]),
    ];
    for position in positions {
        all.push(steps(1, position));
        all.push(steps(4, position));
    }
    all.retain(|e| {
        !matches!(
            e.shape,
            CssShape::Steps {
                count: 1,
                position: StepPosition::JumpNone
            }
        )
    });
    for easing in &all {
        assert_round_trips(easing);
    }
}

#[test]
fn display_follows_css_serialization() {
    assert_eq!(css(CssShape::EaseInOut).to_string(), "ease-in-out");
    assert_eq!(
        bezier(0.2, 0.0, 0.0, 1.0).to_string(),
        "cubic-bezier(0.2, 0, 0, 1)"
    );
    assert_eq!(steps(3, StepPosition::End).to_string(), "steps(3)");
    assert_eq!(steps(3, StepPosition::JumpEnd).to_string(), "steps(3)");
    assert_eq!(
        "step-start".parse::<CssEasing>().unwrap().to_string(),
        "steps(1, start)"
    );
    assert_eq!(
        points(&[(0.0, 0.0), (1.0, 100.0)]).to_string(),
        "linear(0 0%, 1 100%)"
    );
}

#[test]
fn display_keeps_start_and_jump_start_distinct() {
    let start = steps(2, StepPosition::Start);
    let jump_start = steps(2, StepPosition::JumpStart);
    assert_ne!(start.to_string(), jump_start.to_string());
    assert_round_trips(&start);
    assert_round_trips(&jump_start);
}

#[test]
fn display_round_trips_extreme_numbers() {
    assert_round_trips(&bezier(5e-324, 1.7e308, 1.0, -1.7e308));
    assert_round_trips(&points(&[
        (-1.7e308, 0.0),
        (5e-324, 50.0),
        (1.7e308, 100.0),
    ]));
    assert_round_trips(&points(&[(0.0, -1.7e308), (1.0, 1.7e308)]));
}

mod serde_document {
    use crate::easing::{EasingFunction, EasingName, ParametricEasing};

    const NAMES: [&str; 31] = [
        "linear",
        "quadratic_in",
        "quadratic_out",
        "quadratic_in_out",
        "cubic_in",
        "cubic_out",
        "cubic_in_out",
        "quartic_in",
        "quartic_out",
        "quartic_in_out",
        "quintic_in",
        "quintic_out",
        "quintic_in_out",
        "sine_in",
        "sine_out",
        "sine_in_out",
        "circular_in",
        "circular_out",
        "circular_in_out",
        "exponential_in",
        "exponential_out",
        "exponential_in_out",
        "elastic_in",
        "elastic_out",
        "elastic_in_out",
        "back_in",
        "back_out",
        "back_in_out",
        "bounce_in",
        "bounce_out",
        "bounce_in_out",
    ];

    const CSS_TEXTS: [&str; 3] = ["cubic-bezier(0.2, 0, 0, 1)", "steps(4)", "ease-out"];

    fn assert_same_values(a: &EasingFunction, b: &EasingFunction) {
        for i in 0..=20 {
            let p = f64::from(i) / 20.0;
            assert_eq!(a.evaluate(p), b.evaluate(p), "{a:?} vs {b:?} at {p}");
        }
    }

    #[test]
    fn json_reads_css_text_and_writes_it_back() {
        for text in CSS_TEXTS {
            let json = serde_json::to_string(text).unwrap();
            let easing: EasingFunction = serde_json::from_str(&json).unwrap();
            assert!(matches!(easing, EasingFunction::Css(_)), "{text}");
            let expected: super::CssEasing = text.parse().unwrap();
            assert_eq!(easing.evaluate(0.3), expected.evaluate(0.3));
            let written = serde_json::to_string(&easing).unwrap();
            assert_eq!(written, json);
            let back: EasingFunction = serde_json::from_str(&written).unwrap();
            assert_same_values(&easing, &back);
        }
    }

    #[test]
    fn json_keeps_current_names_and_tables() {
        for name in NAMES {
            let json = format!("\"{name}\"");
            let easing: EasingFunction = serde_json::from_str(&json).unwrap();
            assert!(matches!(easing, EasingFunction::Named(_)), "{name}");
            assert_eq!(serde_json::to_string(&easing).unwrap(), json);
        }
        let cubic = r#"{"type":"cubic_bezier","x0":0.0,"x1":0.1,"x2":0.9,"x3":1.0}"#;
        let quad = r#"{"type":"quadratic_bezier","x0":0.0,"x1":1.5,"x2":1.0}"#;
        for json in [cubic, quad] {
            let easing: EasingFunction = serde_json::from_str(json).unwrap();
            assert!(matches!(easing, EasingFunction::Parametric(_)), "{json}");
            assert_eq!(serde_json::to_string(&easing).unwrap(), json);
        }
    }

    #[test]
    fn json_error_for_unreadable_text_names_the_position() {
        let err = serde_json::from_str::<EasingFunction>(r#""cubic-bezier(0.2, 0, 0""#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("at byte"), "{err}");
        let err = serde_json::from_str::<EasingFunction>(r#""easeOutBack""#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown name at byte 0"), "{err}");
    }

    #[test]
    fn upper_case_linear_reads_as_css_and_settles_on_the_name() {
        let easing: EasingFunction = serde_json::from_str(r#""LINEAR""#).unwrap();
        assert!(matches!(easing, EasingFunction::Css(_)));
        let written = serde_json::to_string(&easing).unwrap();
        let back: EasingFunction = serde_json::from_str(&written).unwrap();
        assert_eq!(back, EasingFunction::Named(EasingName::Linear));
        assert_same_values(&easing, &back);
    }

    #[test]
    fn evaluate_clamps_progress_for_every_shape() {
        let shapes = [
            EasingFunction::Named(EasingName::Linear),
            EasingFunction::Named(EasingName::CubicOut),
            EasingFunction::Parametric(ParametricEasing::CubicBezier {
                x0: 0.0,
                x1: 0.1,
                x2: 0.9,
                x3: 1.0,
            }),
            EasingFunction::Css("ease-out".parse().unwrap()),
            EasingFunction::Css("steps(4)".parse().unwrap()),
        ];
        for shape in &shapes {
            let at0 = shape.evaluate(0.0);
            let at1 = shape.evaluate(1.0);
            assert_eq!(shape.evaluate(-1.0), at0, "{shape:?}");
            assert_eq!(shape.evaluate(f64::NEG_INFINITY), at0, "{shape:?}");
            assert_eq!(shape.evaluate(f64::NAN), at0, "{shape:?}");
            assert_eq!(shape.evaluate(2.0), at1, "{shape:?}");
            assert_eq!(shape.evaluate(f64::INFINITY), at1, "{shape:?}");
        }
        assert_eq!(shapes[0].evaluate(0.25), 0.25);
        let css_value: super::CssEasing = "ease-out".parse().unwrap();
        assert_eq!(shapes[3].evaluate(0.5), css_value.evaluate(0.5));
        assert_eq!(shapes[4].evaluate(0.3), 0.25);
    }

    #[cfg(feature = "toml")]
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Holder {
        easing: EasingFunction,
    }

    #[cfg(feature = "toml")]
    #[test]
    fn toml_reads_css_text_and_writes_it_back() {
        for text in CSS_TEXTS {
            let doc = format!("easing = \"{text}\"\n");
            let holder: Holder = toml::from_str(&doc).unwrap();
            assert!(matches!(holder.easing, EasingFunction::Css(_)), "{text}");
            let written = toml::to_string(&holder).unwrap();
            assert_eq!(written, doc);
            let back: Holder = toml::from_str(&written).unwrap();
            assert_same_values(&holder.easing, &back.easing);
        }
    }

    #[cfg(feature = "toml")]
    #[test]
    fn toml_keeps_current_names_and_tables() {
        for name in NAMES {
            let doc = format!("easing = \"{name}\"\n");
            let holder: Holder = toml::from_str(&doc).unwrap();
            assert!(matches!(holder.easing, EasingFunction::Named(_)), "{name}");
            assert_eq!(toml::to_string(&holder).unwrap(), doc);
        }
        let holder = Holder {
            easing: EasingFunction::Parametric(ParametricEasing::CubicBezier {
                x0: 0.0,
                x1: 0.1,
                x2: 0.9,
                x3: 1.0,
            }),
        };
        let written = toml::to_string(&holder).unwrap();
        assert!(written.contains("type = \"cubic_bezier\""), "{written}");
        let back: Holder = toml::from_str(&written).unwrap();
        assert_eq!(back, holder);
    }

    #[cfg(feature = "toml")]
    #[test]
    fn toml_error_for_unreadable_text_names_the_position() {
        let err = toml::from_str::<Holder>("easing = \"steps(0)\"\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("invalid step count at byte"), "{err}");
    }

    #[test]
    fn json_error_inside_inline_transition_and_loop_offset_names_the_position() {
        use crate::storyboard::LoopOffset;
        use crate::transition::TransitionRef;
        let err = serde_json::from_str::<TransitionRef>(r#"{"to":1.0,"easing":"steps(0)"}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("invalid step count at byte"), "{err}");
        let err = serde_json::from_str::<LoopOffset>(r#"{"max":1.0,"easing":"steps(0)"}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("invalid step count at byte"), "{err}");
    }

    #[cfg(feature = "toml")]
    #[test]
    fn toml_error_inside_inline_transition_and_loop_offset_names_the_position() {
        #[derive(Debug, serde::Deserialize)]
        struct Entry {
            #[expect(dead_code, reason = "only the read error is checked")]
            transition: crate::transition::TransitionRef,
        }
        #[derive(Debug, serde::Deserialize)]
        struct Offset {
            #[expect(dead_code, reason = "only the read error is checked")]
            loop_offset: crate::storyboard::LoopOffset,
        }
        let err = toml::from_str::<Entry>("transition = { to = 1.0, easing = \"steps(0)\" }\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("invalid step count at byte"), "{err}");
        let err = toml::from_str::<Offset>("loop_offset = { max = 1.0, easing = \"steps(0)\" }\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("invalid step count at byte"), "{err}");
    }
}
