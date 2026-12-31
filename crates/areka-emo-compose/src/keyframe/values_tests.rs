use super::*;

use KeyframeTarget::*;

const ALL: [(&str, KeyframeTarget); 13] = [
    ("translate", Translate(Axes::Both)),
    ("translate-x", Translate(Axes::X)),
    ("translate-y", Translate(Axes::Y)),
    ("scaling", Scaling(Axes::Both)),
    ("scaling-x", Scaling(Axes::X)),
    ("scaling-y", Scaling(Axes::Y)),
    ("alpha", Alpha),
    ("rotate", Rotate),
    ("skew", Skew(Axes::Both)),
    ("skew-x", Skew(Axes::X)),
    ("skew-y", Skew(Axes::Y)),
    ("clipping", Clipping),
    ("image", Image),
];

fn px(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Px,
    }
}

fn em(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Em,
    }
}

fn share(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Ratio,
    }
}

#[track_caller]
fn reads(targets: &[KeyframeTarget], cases: &[(&str, KeyframeValue)]) {
    for target in targets {
        for (text, value) in cases {
            assert_eq!(
                read_value(target, text).as_ref(),
                Ok(value),
                "{target:?} {text:?}"
            );
        }
    }
}

#[track_caller]
fn rejects(targets: &[KeyframeTarget], cases: &[&str]) {
    for target in targets {
        for text in cases {
            assert_eq!(
                read_value(target, text),
                Err(Unreadable),
                "{target:?} {text:?}"
            );
        }
    }
}

#[test]
fn every_target_name_reads_in_any_case() {
    for (name, target) in ALL {
        let expected = Ok((target, false));
        assert_eq!(read_target(&[name]), expected, "{name}");
        assert_eq!(read_target(&[&name.to_uppercase()]), expected, "{name}");
    }
}

#[test]
fn a_field_after_the_target_is_reported_as_unused() {
    assert_eq!(read_target(&["alpha", "x"]), Ok((Alpha, true)));
    assert_eq!(read_target(&["alpha", ""]), Ok((Alpha, true)));
}

#[test]
fn not_yet_usable_targets_differ_from_unknown_ones() {
    for name in [
        "offset-distance",
        "offset-distance-rotate",
        "Offset-Distance",
    ] {
        assert_eq!(
            read_target(&[name]),
            Err(TargetFault::NotYetUsable),
            "{name}"
        );
    }
    for fields in [
        &[][..],
        &[""],
        &["opacity"],
        &["translate-z"],
        &["offset"],
        &["alpha "],
    ] {
        assert_eq!(read_target(fields), Err(TargetFault::Unknown), "{fields:?}");
    }
}

#[test]
fn default_reads_for_every_target_in_any_case() {
    let targets = ALL.map(|(_, target)| target);
    reads(
        &targets,
        &[
            ("default", KeyframeValue::Default),
            ("Default", KeyframeValue::Default),
            ("DEFAULT", KeyframeValue::Default),
        ],
    );
    rejects(&targets, &[""]);
}

#[test]
fn one_axis_translate_keeps_the_written_unit() {
    let targets = [Translate(Axes::X), Translate(Axes::Y)];
    reads(
        &targets,
        &[
            ("-10", KeyframeValue::Length(px(-10.0))),
            ("10.5px", KeyframeValue::Length(px(10.5))),
            ("10PX", KeyframeValue::Length(px(10.0))),
            ("2em", KeyframeValue::Length(em(2.0))),
            ("1e1em", KeyframeValue::Length(em(10.0))),
            ("33.3%", KeyframeValue::Length(share(0.333))),
            ("-150%", KeyframeValue::Length(share(-1.5))),
        ],
    );
    rejects(&targets, &["10 20", "10deg", "10 px", "10%%", "１０", "x"]);
}

#[test]
fn two_axis_translate_defaults_the_second_to_zero() {
    reads(
        &[Translate(Axes::Both)],
        &[
            ("10 -20", KeyframeValue::LengthPair([px(10.0), px(-20.0)])),
            (
                "50%  \t2em",
                KeyframeValue::LengthPair([share(0.5), em(2.0)]),
            ),
            ("10em", KeyframeValue::LengthPair([em(10.0), px(0.0)])),
        ],
    );
    rejects(
        &[Translate(Axes::Both)],
        &["1 2 3", "1 x", "x 1", "1\u{3000}2", "1 default"],
    );
}

#[test]
fn scaling_reads_ratios_and_repeats_the_first() {
    reads(
        &[Scaling(Axes::X), Scaling(Axes::Y)],
        &[
            ("0.5", KeyframeValue::Ratio(0.5)),
            ("50%", KeyframeValue::Ratio(0.5)),
            ("1.5", KeyframeValue::Ratio(1.5)),
            ("-100%", KeyframeValue::Ratio(-1.0)),
        ],
    );
    reads(
        &[Scaling(Axes::Both)],
        &[
            ("-1 120%", KeyframeValue::RatioPair([-1.0, 1.2])),
            ("150%", KeyframeValue::RatioPair([1.5, 1.5])),
        ],
    );
    rejects(&[Scaling(Axes::X), Scaling(Axes::Y)], &["1 2", "1px"]);
    rejects(&[Scaling(Axes::Both)], &["1 2 3", "1px", "1 1em"]);
}

#[test]
fn alpha_above_one_needs_a_percent_sign() {
    reads(
        &[Alpha],
        &[
            ("0.5", KeyframeValue::Ratio(0.5)),
            ("50%", KeyframeValue::Ratio(0.5)),
            ("1", KeyframeValue::Ratio(1.0)),
            ("150%", KeyframeValue::Ratio(1.5)),
            ("-10%", KeyframeValue::Ratio(-0.1)),
            ("-0.1", KeyframeValue::Ratio(-0.1)),
        ],
    );
    rejects(&[Alpha], &["1.5", "50", "15e-1", "1px", "0 1"]);
}

#[test]
fn angles_need_deg_except_for_zero() {
    let targets = [Rotate, Skew(Axes::X), Skew(Axes::Y)];
    reads(
        &targets,
        &[
            ("-10deg", KeyframeValue::Degrees(-10.0)),
            ("720.5DEG", KeyframeValue::Degrees(720.5)),
            ("0", KeyframeValue::Degrees(0.0)),
            ("0.0", KeyframeValue::Degrees(0.0)),
            ("0deg", KeyframeValue::Degrees(0.0)),
        ],
    );
    rejects(&targets, &["10", "1rad", "0px", "0%", "1deg 2deg"]);
}

#[test]
fn two_axis_skew_defaults_the_second_to_zero() {
    reads(
        &[Skew(Axes::Both)],
        &[
            ("10deg -5deg", KeyframeValue::DegreesPair([10.0, -5.0])),
            ("0 5deg", KeyframeValue::DegreesPair([0.0, 5.0])),
            ("10deg", KeyframeValue::DegreesPair([10.0, 0.0])),
        ],
    );
    rejects(&[Skew(Axes::Both)], &["10 5", "10deg 5", "1deg 2deg 3deg"]);
}

#[test]
fn clipping_takes_exactly_four_lengths_without_em() {
    reads(
        &[Clipping],
        &[(
            "0 10px 50% -1.5",
            KeyframeValue::Edges([px(0.0), px(10.0), share(0.5), px(-1.5)]),
        )],
    );
    rejects(&[Clipping], &["0", "0 0 0", "0 0 0 0 0", "0 0 0 1em"]);
}

#[test]
fn image_keeps_the_written_spelling() {
    let kept = |text: &str| KeyframeValue::Image(text.to_owned());
    for text in ["0200", "200", "Face\\A, b.PNG", "defaults"] {
        reads(&[Image], &[(text, kept(text))]);
    }
}

#[test]
fn length_takes_em_only_when_allowed() {
    assert_eq!(read_length("1.5em", true), Ok(em(1.5)));
    assert_eq!(read_length("1.5em", false), Err(Unreadable));
    for allowed in [true, false] {
        assert_eq!(read_length("32", allowed), Ok(px(32.0)));
        assert_eq!(read_length("32px", allowed), Ok(px(32.0)));
        assert_eq!(read_length("50%", allowed), Ok(share(0.5)));
        assert_eq!(read_length("1e400", allowed), Err(Unreadable));
    }
}
