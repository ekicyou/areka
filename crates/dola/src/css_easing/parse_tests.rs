use super::super::{CssEasing, CssShape, LinearStop, StepPosition};
use super::{CssParseError, CssParseErrorKind};

fn shape(text: &str) -> CssShape {
    match text.parse::<CssEasing>() {
        Ok(easing) => easing.shape,
        Err(err) => panic!("{text:?} failed: {err}"),
    }
}

fn stops(text: &str) -> Vec<(f64, f64)> {
    match shape(text) {
        CssShape::LinearPoints(stops) => stops
            .iter()
            .map(|stop| (stop.output, stop.input_percent))
            .collect(),
        other => panic!("{text:?} gave {other:?}"),
    }
}

fn error(text: &str) -> CssParseError {
    match text.parse::<CssEasing>() {
        Ok(easing) => panic!("{text:?} parsed as {easing:?}"),
        Err(err) => err,
    }
}

#[test]
fn keywords_ignore_ascii_case_and_surrounding_whitespace() {
    assert_eq!(shape("linear"), CssShape::Linear);
    assert_eq!(shape(" \t\n\r\x0Cease \t\n\r\x0C"), CssShape::Ease);
    assert_eq!(shape("EASE-IN"), CssShape::EaseIn);
    assert_eq!(shape("Ease-Out"), CssShape::EaseOut);
    assert_eq!(shape("eAsE-iN-oUt"), CssShape::EaseInOut);
    assert_eq!(
        shape("STEP-START"),
        CssShape::Steps {
            count: 1,
            position: StepPosition::Start
        }
    );
    assert_eq!(
        shape("step-end"),
        CssShape::Steps {
            count: 1,
            position: StepPosition::End
        }
    );
}

#[test]
fn cubic_bezier_reads_number_forms_and_whitespace() {
    assert_eq!(
        shape("Cubic-Bezier( 0.25 ,0.1,\t0.25 ,\n1 )"),
        CssShape::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0
        }
    );
    assert_eq!(
        shape("cubic-bezier(+.5, -1E+2, 1e-1, 2.5e1)"),
        CssShape::CubicBezier {
            x1: 0.5,
            y1: -100.0,
            x2: 0.1,
            y2: 25.0
        }
    );
    assert_eq!(
        shape("cubic-bezier(0,-0,1,1)"),
        CssShape::CubicBezier {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0
        }
    );
}

#[test]
fn steps_reads_count_and_every_position_word() {
    let cases = [
        ("steps(4)", 4, StepPosition::End),
        ("steps( +3 )", 3, StepPosition::End),
        ("STEPS(4, JUMP-START)", 4, StepPosition::JumpStart),
        ("steps(4,jump-end)", 4, StepPosition::JumpEnd),
        ("steps(2 , jump-none )", 2, StepPosition::JumpNone),
        ("steps(4, Jump-Both)", 4, StepPosition::JumpBoth),
        ("steps(4, start)", 4, StepPosition::Start),
        ("steps(4, end)", 4, StepPosition::End),
        ("steps(4294967295)", u32::MAX, StepPosition::End),
    ];
    for (text, count, position) in cases {
        assert_eq!(shape(text), CssShape::Steps { count, position }, "{text}");
    }
}

#[test]
fn linear_points_take_zero_one_or_two_percentages_in_either_order() {
    assert_eq!(
        stops("linear(0, 0.25 75%, 1)"),
        [(0.0, 0.0), (0.25, 75.0), (1.0, 100.0)]
    );
    assert_eq!(stops("LINEAR( 0 20% , 1 80% )"), [(0.0, 20.0), (1.0, 80.0)]);
    assert_eq!(stops("linear(50% 0, 100% 1)"), [(0.0, 50.0), (1.0, 100.0)]);
    assert_eq!(
        stops("linear(0, 25% 0.5 75%, 1)"),
        [(0.0, 0.0), (0.5, 25.0), (0.5, 75.0), (1.0, 100.0)]
    );
    assert_eq!(
        stops("linear(0, 0.5 25% 75%, 1)"),
        [(0.0, 0.0), (0.5, 25.0), (0.5, 75.0), (1.0, 100.0)]
    );
}

#[test]
fn linear_points_fill_missing_inputs_evenly() {
    assert_eq!(
        stops("linear(0, 0.25, 1)"),
        [(0.0, 0.0), (0.25, 50.0), (1.0, 100.0)]
    );
    assert_eq!(
        stops("linear(0, 1, 2, 3 90%)"),
        [(0.0, 0.0), (1.0, 30.0), (2.0, 60.0), (3.0, 90.0)]
    );
    assert_eq!(
        stops("linear(0 -1e308%, 1, 2 1e308%)"),
        [(0.0, -1e308), (1.0, 0.0), (2.0, 1e308)]
    );
    for text in [
        "linear(0 -1.7e308%, 1, 1, 2 1.7e308%)",
        "linear(0 0.1%, 0, 0, 0, 1 0.10000000000000002%)",
        "linear(0 -0.10000000000000002%, 0, 0, 0, 1 -0.1%)",
        "linear(0 1.7976931348623157e308%, 0, 0, 0, 1 1.7976931348623157e308%)",
        "linear(0 -1.7976931348623157e308%, 0, 0, 0, 0, 0, 0, 1 1.7976931348623157e308%)",
    ] {
        let inputs: Vec<f64> = stops(text).into_iter().map(|(_, input)| input).collect();
        assert!(inputs.iter().all(|input| input.is_finite()), "{inputs:?}");
        assert!(
            inputs.windows(2).all(|pair| pair[0] <= pair[1]),
            "{inputs:?}"
        );
    }
}

#[test]
fn linear_points_raise_inputs_smaller_than_an_earlier_one() {
    assert_eq!(stops("linear(0 50%, 1 20%)"), [(0.0, 50.0), (1.0, 50.0)]);
    assert_eq!(stops("linear(0 150%, 1)"), [(0.0, 150.0), (1.0, 150.0)]);
    assert_eq!(
        stops("linear(0 -10%, 1 200%)"),
        [(0.0, -10.0), (1.0, 200.0)]
    );
}

#[test]
fn parsed_samples_match_the_constructed_shapes() {
    let constructed = |shape| CssEasing { shape };
    let cases = [
        (
            "ease",
            constructed(CssShape::CubicBezier {
                x1: 0.25,
                y1: 0.1,
                x2: 0.25,
                y2: 1.0,
            }),
        ),
        (
            "steps(4, end)",
            constructed(CssShape::Steps {
                count: 4,
                position: StepPosition::End,
            }),
        ),
        (
            "linear(0, 0.25 75%, 1)",
            constructed(CssShape::LinearPoints(vec![
                LinearStop {
                    output: 0.0,
                    input_percent: 0.0,
                },
                LinearStop {
                    output: 0.25,
                    input_percent: 75.0,
                },
                LinearStop {
                    output: 1.0,
                    input_percent: 100.0,
                },
            ])),
        ),
    ];
    for (text, expected) in cases {
        let parsed: CssEasing = text.parse().unwrap();
        for progress in [0.0, 0.1, 0.3, 0.375, 0.5, 0.875, 1.0] {
            assert_eq!(
                parsed.evaluate(progress),
                expected.evaluate(progress),
                "{text} at {progress}"
            );
        }
    }

    let eval = |text: &str, progress| text.parse::<CssEasing>().unwrap().evaluate(progress);
    assert!((eval("ease", 0.5) - 0.802403).abs() < 1e-6);
    assert_eq!(eval("steps(4, end)", 0.3), 0.25);
    assert_eq!(eval("steps(4, start)", 0.3), 0.5);
    assert_eq!(eval("linear(0, 0.25 75%, 1)", 0.375), 0.125);
    assert!((eval("linear(0 20%, 1 80%)", 0.1) + 1.0 / 6.0).abs() < 1e-12);
    assert!(eval("cubic-bezier(0.34,1.56,0.64,1)", 0.5) > 1.0);
}

#[test]
fn every_error_kind_reports_its_byte_position() {
    use CssParseErrorKind::*;
    let cases = [
        ("", Empty, 0),
        (" \t ", Empty, 3),
        ("easeOutBack", UnknownName, 0),
        ("cubic_out", UnknownName, 0),
        ("  bounce", UnknownName, 2),
        ("ｅａｓｅ", UnknownName, 0),
        ("\u{1}ease", UnknownName, 0),
        ("foo(1)", UnknownName, 0),
        ("cubic-bezier (0, 0, 1, 1)", UnknownName, 0),
        ("steps(2, middle)", UnknownName, 9),
        ("steps(2, 3)", UnknownName, 9),
        ("cubic-bezier(0, 0, 1, 1", UnclosedParenthesis, 23),
        ("linear(0, 1", UnclosedParenthesis, 11),
        ("steps(2", UnclosedParenthesis, 7),
        ("steps(", UnclosedParenthesis, 6),
        ("cubic-bezier(0, 0, 1)", MissingArgument, 20),
        ("cubic-bezier(0, , 1, 1)", MissingArgument, 16),
        ("steps()", MissingArgument, 6),
        ("steps(2, )", MissingArgument, 9),
        ("linear(0, 10%)", MissingArgument, 10),
        ("cubic-bezier(0, 0, 1, 1, 0)", ExtraArgument, 23),
        ("steps(2, end, 1)", ExtraArgument, 12),
        ("cubic-bezier(0 0 1 1)", ExpectedComma, 15),
        ("linear(0 1)", ExpectedComma, 9),
        ("linear(0 1% 2% 3%)", ExpectedComma, 15),
        ("steps(2 end)", ExpectedComma, 8),
        ("ease x", TrailingCharacters, 5),
        ("cubic-bezier(0,0,1,1) x", TrailingCharacters, 22),
        ("linear (0, 1)", TrailingCharacters, 7),
        ("easeＡ", TrailingCharacters, 4),
        ("cubic-bezier(a, 0, 1, 1)", InvalidNumber, 13),
        ("cubic-bezier(1., 0, 1, 1)", InvalidNumber, 13),
        ("cubic-bezier(0.5px, 0, 1, 1)", InvalidNumber, 13),
        ("cubic-bezier(10%, 0, 1, 1)", InvalidNumber, 13),
        ("cubic-bezier(\u{3000}0, 0, 1, 1)", InvalidNumber, 13),
        ("linear(0, 1x)", InvalidNumber, 10),
        ("cubic-bezier(0, 1e999, 1, 1)", NotFinite, 16),
        ("linear(0 -1e999%, 1)", NotFinite, 9),
        ("cubic-bezier(1.5, 0, 1, 1)", BezierXOutOfRange, 13),
        ("cubic-bezier(0, 0, -0.1, 1)", BezierXOutOfRange, 19),
        ("steps(0)", InvalidStepCount, 6),
        ("steps(-1)", InvalidStepCount, 6),
        ("steps(1, jump-none)", InvalidStepCount, 6),
        ("steps(2.0)", InvalidStepCount, 6),
        ("steps(1e2)", InvalidStepCount, 6),
        ("steps(4294967296)", InvalidStepCount, 6),
        ("linear()", TooFewStops, 7),
        ("linear( )", TooFewStops, 8),
        ("linear(0.5)", TooFewStops, 10),
        ("linear(0.5 10% 20%)", TooFewStops, 18),
    ];
    for (text, kind, position) in cases {
        assert_eq!(error(text), CssParseError { position, kind }, "{text:?}");
    }
}

#[test]
fn error_message_names_the_reason_and_position() {
    assert_eq!(error("ease x").to_string(), "trailing characters at byte 5");
}

#[test]
fn hostile_inputs_return_without_panicking() {
    let valid = [
        "cubic-bezier(0.25, 0.1, 0.25, 1)",
        "steps(4, jump-none)",
        "linear(0, 0.5 25% 75%, 1)",
        "ease-in-out",
    ];
    for text in valid {
        for end in 0..text.len() {
            let _ = text[..end].parse::<CssEasing>();
        }
    }
    for text in [
        "\0",
        "\u{7f}",
        "ease\u{0}",
        "linear(\u{3000})",
        "steps(\u{1F600})",
        "cubic-bezier(0,0,1,1)\u{FEFF}",
    ] {
        assert!(text.parse::<CssEasing>().is_err(), "{text:?}");
    }
    assert!("(".repeat(100_000).parse::<CssEasing>().is_err());
    assert!(
        format!("linear({}", "0, ".repeat(100_000))
            .parse::<CssEasing>()
            .is_err()
    );
}

#[test]
fn linear_takes_a_hundred_thousand_points() {
    let points: Vec<String> = (0..100_000).map(|i| i.to_string()).collect();
    let easing: CssEasing = format!("linear({})", points.join(", ")).parse().unwrap();
    match &easing.shape {
        CssShape::LinearPoints(stops) => assert_eq!(stops.len(), 100_000),
        other => panic!("{other:?}"),
    }
    assert_eq!(easing.evaluate(1.0), 99_999.0);
}
