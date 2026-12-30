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
