use super::*;

use std::num::NonZeroU32;

use areka_parsers::shell::parse_all;

use KeyframeFault as F;

use crate::keyframe::Axes;

pub(super) const HEAD: &str = "keyframe.k";

pub(super) fn read(rows: &[&str]) -> (BraceBody, Vec<(String, F)>) {
    let text = format!("{HEAD}\n{{\n{}\n}}\n", rows.join("\n"));
    let braces = parse_all(&text).keyframes.braces;
    let [brace] = &braces[..] else {
        panic!("ブレスが 1 つでない: {braces:?}");
    };
    let (body, faults) = read_brace(Some(SetId(2)), "k".into(), brace);
    let faults = faults
        .into_iter()
        .map(|(row, fault)| (row.text.to_string(), fault))
        .collect();
    (body, faults)
}

pub(super) fn motion(rows: &[&str]) -> (KeyframeDef, Vec<(String, F)>) {
    match read(rows) {
        (BraceBody::Motion(def), faults) => (def, faults),
        other => panic!("{rows:?}: {other:?}"),
    }
}

pub(super) fn on(row: &str, fault: F) -> (String, F) {
    (row.to_string(), fault)
}

pub(super) fn unreadable(row: &str, fallback: &'static str) -> (String, F) {
    let fallback = Some(fallback);
    on(row, F::UnreadableLine { fallback })
}

fn span(secs: f64) -> TimeSpan {
    TimeSpan::try_from_secs_f64(secs).unwrap()
}

#[test]
fn unwritten_lines_use_their_defaults() {
    let (def, faults) = motion(&["target,alpha", "time,1", "frame,0%,0"]);
    assert_eq!(
        def,
        KeyframeDef {
            shell: Some(SetId(2)),
            name: "k".into(),
            target: KeyframeTarget::Alpha,
            composition: Composition::Add,
            time: span(0.001),
            rate: TimeScale::ONE,
            delay: TimeDelta::ZERO,
            iteration_count: IterationCount::Finite(NonZeroU32::MIN),
            iteration_delay: IterationDelay::None,
            fill_mode: FillMode::None,
            shared: false,
            points: def.points.clone(),
        }
    );
    assert_eq!(faults, []);
}

#[test]
fn row_order_and_letter_case_do_not_change_the_definition() {
    let rows = [
        "frame,0%,0",
        "Target , Translate-Y",
        "COMPOSITION,Replace",
        "time, 600ms",
        "rate,50%",
        "delay,-0.2s",
        "iteration-count,3",
        "iteration-delay,2-6s",
        "fill-mode,both",
        "easing,cubic-bezier(0.1, 0.2, 0.3, 0.4)",
        "frame,100%,-10",
    ];
    let (def, faults) = motion(&rows);
    assert_eq!(faults, []);
    assert_eq!(
        def,
        KeyframeDef {
            shell: Some(SetId(2)),
            name: "k".into(),
            target: KeyframeTarget::Translate(Axes::Y),
            composition: Composition::Replace,
            time: span(0.6),
            rate: TimeScale::new(0.5).unwrap(),
            delay: TimeDelta::try_from_secs_f64(-0.2).unwrap(),
            iteration_count: IterationCount::Finite(NonZeroU32::new(3).unwrap()),
            iteration_delay: IterationDelay::Range {
                min: span(2.0),
                max: span(6.0),
            },
            fill_mode: FillMode::Both,
            shared: false,
            points: def.points.clone(),
        }
    );
    for shift in 1..rows.len() {
        let mut turned = rows;
        turned.rotate_left(shift);
        assert_eq!(motion(&turned), (def.clone(), vec![]), "{turned:?}");
        turned.reverse();
        assert_eq!(motion(&turned), (def.clone(), vec![]), "{turned:?}");
    }
}

#[test]
fn missing_time_is_recorded_on_the_heading() {
    let (def, faults) = motion(&["target,alpha", "frame,0%,0"]);
    assert_eq!(def.time, TimeSpan::ZERO);
    assert_eq!(faults, [on(HEAD, F::TimeMissing)]);
}

#[test]
fn unreadable_line_falls_back_to_its_default() {
    let base = ["target,alpha", "time,1s", "frame,0%,0"];
    let (expected, _) = motion(&base);
    for (row, fallback) in [
        ("composition,multiply", "add"),
        ("composition", "add"),
        ("rate,0", "100%"),
        ("rate,-50%,1", "100%"),
        ("delay,abc", "0"),
        ("iteration-count,0", "1"),
        ("iteration-count,1.5", "1"),
        ("iteration-delay,-1s", "0"),
        ("iteration-delay,6-2s", "0"),
        ("fill-mode,", "none"),
        ("easing,cubic-bezier(1", "ease"),
        ("easing,ease,ease", "ease"),
    ] {
        let mut rows = base.to_vec();
        rows.push(row);
        assert_eq!(
            motion(&rows),
            (expected.clone(), vec![unreadable(row, fallback)]),
            "{row}"
        );
    }
    for row in ["time,-1s", "time"] {
        let (def, faults) = motion(&["target,alpha", row, "frame,0%,0"]);
        assert_eq!(def.time, TimeSpan::ZERO);
        assert_eq!(faults, [unreadable(row, "0")]);
    }
}

#[test]
fn unknown_lines_are_recorded_and_ignored() {
    let base = ["target,alpha", "time,1s", "frame,0%,0"];
    let (expected, _) = motion(&base);
    for (row, fault) in [
        ("tiem,600ms", F::UnknownLine),
        ("0,5", F::UnknownLine),
        ("offset-path,ray(45deg)", F::UnknownLine),
        (",5", F::UnknownLine),
        ("50%,-10", F::PointWithoutHead),
        ("150% ,1", F::PointWithoutHead),
    ] {
        let rows = [base[0], row, base[1], row, base[2]];
        assert_eq!(
            motion(&rows),
            (
                expected.clone(),
                vec![on(row, fault.clone()), on(row, fault)]
            ),
            "{row}"
        );
    }
}

#[test]
fn replacing_targets_ignore_a_written_composition() {
    for (target, point) in [
        ("target,image", "frame,0%,a.png"),
        ("target,clipping", "frame,0%,0 0 0 0"),
    ] {
        let faults_of = |rows: &[&str]| {
            let (def, faults) = motion(&[&[target, "time,1s", point], rows].concat());
            assert_eq!(def.composition, Composition::Replace, "{target} {rows:?}");
            faults
        };
        assert_eq!(faults_of(&[]), []);
        assert_eq!(faults_of(&["composition,replace"]), []);
        for row in ["composition,Add", "composition,add,1"] {
            assert_eq!(faults_of(&[row]), [on(row, F::CompositionUnused)]);
        }
        assert_eq!(
            faults_of(&["composition,multiply"]),
            [unreadable("composition,multiply", "replace")]
        );
    }
}

#[test]
fn only_image_ignores_the_easing_line() {
    for row in ["easing,linear", "easing,nonsense"] {
        let (_, faults) = motion(&["target,image", "time,1s", "frame,0%,a.png", row]);
        assert_eq!(faults, [on(row, F::EasingUnused)]);
    }
    let (_, faults) = motion(&[
        "target,clipping",
        "time,1s",
        "frame,0%,0 0 0 0",
        "easing,linear",
    ]);
    assert_eq!(faults, []);
}

#[test]
fn composite_keeps_names_in_written_order_per_line() {
    let (body, faults) = read(&["keyframe, hop1 ,HOP1", "KeyFrame,pop,hop1"]);
    let BraceBody::Composite(lines) = body else {
        panic!("{body:?}");
    };
    let lines: Vec<(&str, Vec<&str>)> = lines
        .iter()
        .map(|(row, names)| (&*row.text, names.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(
        lines,
        [
            ("keyframe, hop1 ,HOP1", vec!["hop1", "HOP1"]),
            ("KeyFrame,pop,hop1", vec!["pop", "hop1"]),
        ]
    );
    assert_eq!(faults, []);
}

#[test]
fn composite_records_every_other_line_once() {
    let others = [
        "time,1s",
        "time,2s",
        "tiem,1s",
        "50%,1",
        "frame,0%,0",
        "target,nonsense",
        "offset-path,ray(45deg)",
    ];
    let mut rows = others.to_vec();
    rows.insert(3, "keyframe,hop1");
    let (body, faults) = read(&rows);
    assert!(matches!(body, BraceBody::Composite(lines) if lines.len() == 1));
    assert_eq!(faults, others.map(|row| on(row, F::LineInComposite)));
}

#[test]
fn composite_drops_empty_names_with_one_record_per_line() {
    for (row, expected) in [
        ("keyframe,hop1,,hop2,", vec!["hop1", "hop2"]),
        ("keyframe", vec![]),
        ("keyframe,", vec![]),
    ] {
        let (body, faults) = read(&[row]);
        assert!(
            matches!(&body, BraceBody::Composite(lines) if lines[0].1 == expected),
            "{body:?}"
        );
        assert_eq!(faults, [on(row, F::EmptyNameField)]);
    }
}

fn easing(text: &str) -> Option<CssEasing> {
    Some(text.parse().unwrap())
}

fn point(offset: f64, value: KeyframeValue, easing: Option<CssEasing>) -> KeyframePoint {
    KeyframePoint {
        offset,
        value,
        easing,
    }
}

/// `rows` を足した `alpha` の定義の点と記録。
fn alpha_points(rows: &[&str]) -> (Vec<KeyframePoint>, Vec<(String, F)>) {
    let (def, faults) = motion(&[&["target,alpha", "time,1s"], rows].concat());
    (def.points, faults)
}

#[test]
fn points_before_the_target_are_read_and_sorted_by_time() {
    let (def, faults) = motion(&[
        "frame,100%,3",
        "Frame , 12.5% , 1 -20% , ease-in",
        "frame,0%,-50%",
        "target,scaling",
        "time,1s",
    ]);
    assert_eq!(
        def.points,
        [
            point(0.0, KeyframeValue::RatioPair([-0.5, -0.5]), easing("ease")),
            point(
                0.125,
                KeyframeValue::RatioPair([1.0, -0.2]),
                easing("ease-in")
            ),
            point(1.0, KeyframeValue::RatioPair([3.0, 3.0]), None),
        ]
    );
    assert_eq!(faults, []);
}

#[test]
fn unreadable_points_are_recorded_and_the_rest_is_used() {
    let base = ["frame,0%,0", "frame,100%,1"];
    let (expected, _) = alpha_points(&base);
    for row in [
        "frame",
        "frame,",
        "frame,50%",
        "frame,50%,",
        "frame,50,0.5",
        "frame,0.5,0.5",
        "frame,0,0.5",
        "frame,50px,0.5",
        "frame,abc,0.5",
        "frame,-0.1%,0.5",
        "frame,100.1%,0.5",
        "frame,50%,1.5",
        "frame,50%,1px",
        "frame,50%,0.5 0.5",
        "frame,50%,1.5,nonsense",
    ] {
        assert_eq!(
            alpha_points(&[base[0], row, base[1]]),
            (expected.clone(), vec![on(row, F::PointUnreadable)]),
            "{row}"
        );
    }
}

#[test]
fn last_of_the_points_at_one_time_wins() {
    let (points, faults) = alpha_points(&[
        "frame,50%,0.1,nonsense",
        "frame,100%,1",
        "frame,50.0%,0.2",
        "frame,-0%,0.3",
        "frame,5e1%,0.4,linear",
        "frame,0%,0",
        "frame,50%,2",
    ]);
    assert_eq!(
        points,
        [
            point(0.0, KeyframeValue::Ratio(0.0), easing("ease")),
            point(0.5, KeyframeValue::Ratio(0.4), easing("linear")),
            point(1.0, KeyframeValue::Ratio(1.0), None),
        ]
    );
    let repeated = |row| on(row, F::PointRepeated);
    assert_eq!(
        faults,
        [
            on("frame,50%,2", F::PointUnreadable),
            repeated("frame,-0%,0.3"),
            repeated("frame,50%,0.1,nonsense"),
            repeated("frame,50.0%,0.2"),
        ]
    );
}

#[test]
fn negative_zero_time_becomes_zero() {
    let (points, faults) = alpha_points(&["frame,-0%,0"]);
    assert!(points[0].offset.is_sign_positive());
    assert_eq!(points.len(), 2);
    assert_eq!(faults, []);
}

#[test]
fn missing_ends_are_filled_with_the_default_value() {
    use KeyframeValue::{Default, Ratio};
    for (row, expected) in [
        (
            "frame,50%,1,ease-in",
            vec![
                point(0.0, Default, easing("linear")),
                point(0.5, Ratio(1.0), easing("ease-in")),
                point(1.0, Default, None),
            ],
        ),
        (
            "frame,0%,1",
            vec![
                point(0.0, Ratio(1.0), easing("linear")),
                point(1.0, Default, None),
            ],
        ),
        (
            "frame,100%,DEFAULT",
            vec![
                point(0.0, Default, easing("linear")),
                point(1.0, Default, None),
            ],
        ),
    ] {
        assert_eq!(
            alpha_points(&["easing,linear", row]),
            (expected, vec![]),
            "{row}"
        );
    }
}

#[test]
fn segment_easing_is_the_point_then_the_line_then_ease() {
    let easings = |rows: &[&str]| {
        let (points, faults) = alpha_points(rows);
        let easings: Vec<_> = points.into_iter().map(|point| point.easing).collect();
        (easings, faults)
    };
    let points = ["frame,0%,0,ease-in", "frame,50%,1", "frame,100%,0"];
    let expected = |second| vec![easing("ease-in"), easing(second), None];
    assert_eq!(easings(&points), (expected("ease"), vec![]));
    for (row, second, faults) in [
        ("easing,ease-out", "ease-out", vec![]),
        (
            "easing,nonsense",
            "ease",
            vec![unreadable("easing,nonsense", "ease")],
        ),
    ] {
        let rows = [&points[..], &[row]].concat();
        assert_eq!(easings(&rows), (expected(second), faults), "{row}");
    }
    for row in ["frame,0%,0,nonsense", "frame,0%,0,", "frame,0%,0,ease,ease"] {
        assert_eq!(
            easings(&["easing,linear", row]),
            (
                vec![easing("ease"), None],
                vec![on(row, F::PointEasingUnreadable)]
            ),
            "{row}"
        );
    }
}

#[test]
fn every_css_easing_is_read_whole_from_points_and_the_easing_line() {
    for text in [
        "linear",
        "ease",
        "ease-in",
        "ease-out",
        "ease-in-out",
        "step-start",
        "step-end",
        "cubic-bezier(0.1, 0.2, 0.3, 0.4)",
        "steps(4, jump-none)",
        "linear(0, 0.25 75%, 1)",
    ] {
        let on_point = format!("frame,0%,0,{text}");
        let on_line = format!("easing,{text}");
        for rows in [&[&*on_point][..], &[&*on_line, "frame,0%,0"]] {
            let (points, faults) = alpha_points(rows);
            assert_eq!(points[0].easing, easing(text), "{rows:?}");
            assert_eq!(faults, [], "{rows:?}");
        }
    }
}

#[test]
fn easing_of_the_last_point_is_dropped_without_a_record() {
    for row in ["frame,100%,1,ease-in", "frame,100%,1,nonsense"] {
        let (points, faults) = alpha_points(&["frame,0%,0", row]);
        assert_eq!(points[1], point(1.0, KeyframeValue::Ratio(1.0), None));
        assert_eq!(faults, [], "{row}");
    }
}

#[test]
fn image_points_keep_the_rest_of_the_line_as_written() {
    let image = |text: &str| KeyframeValue::Image(text.into());
    let (def, faults) = motion(&[
        "target,image",
        "time,1s",
        "frame,0%, a, b.png",
        "frame,25%,0200",
        "frame,50%,",
        "frame,75%,A.png,ease-in",
        "frame,100%,default",
    ]);
    assert_eq!(
        def.points,
        [
            point(0.0, image("a, b.png"), None),
            point(0.25, image("0200"), None),
            point(0.75, image("A.png,ease-in"), None),
            point(1.0, KeyframeValue::Default, None),
        ]
    );
    assert_eq!(faults, [on("frame,50%,", F::PointUnreadable)]);
}

#[test]
fn only_infinite_definitions_are_shared() {
    for (count, option, shared, fault) in [
        ("infinite", "option,shared", true, None),
        ("Infinite", "Option, SHARED", true, None),
        ("infinite", "option,shared,1", true, Some(F::ExtraFields)),
        ("3", "option,shared", false, Some(F::SharedNotInfinite)),
        ("3", "option,shared,1", false, Some(F::SharedNotInfinite)),
        (
            "infinite",
            "option,share",
            false,
            Some(F::UnreadableLine { fallback: None }),
        ),
        (
            "3",
            "option",
            false,
            Some(F::UnreadableLine { fallback: None }),
        ),
    ] {
        let count = format!("iteration-count,{count}");
        let base = ["target,alpha", "time,1s", &count, "frame,0%,0"];
        let (mut expected, _) = motion(&base);
        assert!(!expected.shared);
        expected.shared = shared;
        let faults = fault.map(|fault| on(option, fault)).into_iter().collect();
        let rows = [&[option], &base[..]].concat();
        assert_eq!(motion(&rows), (expected, faults), "{count} {option}");
    }
}
