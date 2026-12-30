use super::*;

use areka_parsers::shell::parse_all;
use dola::TimeSpan;

use KeyframeFault as F;

use crate::keyframe::{Axes, KeyframePoint, KeyframeTarget, KeyframeValue, Length, LengthUnit};

const SHELL: SetId = SetId(3);

fn braces(text: &str) -> Vec<KeyframeBrace> {
    parse_all(text).keyframes.braces
}

/// 見出しの順に、書いた行を中身にしたブレスを並べる。
fn text(written: &[(&str, &str)]) -> String {
    written
        .iter()
        .map(|(heading, rows)| format!("{heading}\n{{\n{rows}\n}}\n"))
        .collect()
}

/// 記録は (行の番号, 種類) にする。
fn read(text: &str) -> (KeyframeTable, Vec<(usize, F)>) {
    let (table, issues) = KeyframeTable::read(SHELL, &braces(text));
    let issues = issues
        .into_iter()
        .map(|issue| {
            assert_eq!((issue.shell, issue.surfaces), (SHELL, None));
            (issue.row.line, issue.fault)
        })
        .collect();
    (table, issues)
}

fn motion<'a>(table: &'a KeyframeTable, name: &str) -> &'a KeyframeDef {
    match table.get(name) {
        Some(KeyframeEntry {
            body: KeyframeBody::Motion(def),
            ..
        }) => def,
        other => panic!("{name}: {other:?}"),
    }
}

fn points(def: &KeyframeDef) -> Vec<(f64, KeyframeValue)> {
    let pair = |point: &KeyframePoint| (point.offset, point.value.clone());
    def.points.iter().map(pair).collect()
}

fn names(table: &KeyframeTable) -> Vec<&str> {
    table.iter().map(|(name, _)| name).collect()
}

const FADE: &str = "target,alpha\ntime,1s\nframe,0%,0";
const TURN: &str = "target,rotate\ntime,2s\nframe,0%,0deg";

#[test]
fn unusable_headings_are_recorded_once_and_define_nothing() {
    for (heading, fault) in [
        ("keyframe.", F::EmptyName),
        ("keyframe.a,b", F::NameHasComma),
        ("keyframe.[a,b]", F::NameHasComma),
        ("keyframe.,a", F::NameHasComma),
        ("keyframe.--a", F::NameStartsWithDashes),
        ("Keyframe.a", F::HeadingNotLowercase),
        ("KEYFRAME.", F::HeadingNotLowercase),
        ("keyframE.a,b", F::HeadingNotLowercase),
        ("keyframe", F::HeadingWithoutName),
        ("Keyframe", F::HeadingWithoutName),
        ("keyframe,a", F::HeadingWithoutName),
        ("Keyframe , a.b", F::HeadingWithoutName),
    ] {
        let (table, issues) = read(&text(&[(heading, "nonsense")]));
        assert_eq!(issues, [(1, fault)], "{heading}");
        assert_eq!(table, KeyframeTable::default(), "{heading}");
    }
}

#[test]
fn names_keep_dots_and_dashes_inside_and_non_ascii_letters() {
    for name in ["a.b", "-a", "a--b", "押す.cursor", "keyframe.a", "A"] {
        let (table, issues) = read(&text(&[(&format!("keyframe.{name}"), FADE)]));
        assert_eq!(issues, [], "{name}");
        let def = motion(&table, name);
        assert_eq!((&*def.name, def.shell), (name, Some(SHELL)));
    }
}

#[test]
fn names_differing_only_in_case_are_different_definitions() {
    let (table, issues) = read(&text(&[("keyframe.a", FADE), ("keyframe.A", TURN)]));
    assert_eq!(issues, []);
    assert_eq!(names(&table), ["A", "a", "hop", "swing"]);
    assert_eq!(motion(&table, "a").target, KeyframeTarget::Alpha);
    assert_eq!(motion(&table, "A").target, KeyframeTarget::Rotate);

    let (table, _) = read(&text(&[("keyframe.Hop", FADE)]));
    assert_eq!(table.get("hop"), KeyframeTable::default().get("hop"));
}

#[test]
fn the_last_brace_of_a_name_wins_and_earlier_ones_are_not_read() {
    let written = text(&[
        ("keyframe.a", "target,alpha\nnonsense"),
        ("keyframe.b", TURN),
        ("keyframe.a", "nonsense"),
        ("keyframe.a", FADE),
    ]);
    let (table, issues) = read(&written);
    assert_eq!(issues, [(1, F::Replaced), (12, F::Replaced)]);
    assert_eq!(
        motion(&table, "a"),
        motion(&read(&text(&[("keyframe.a", FADE)])).0, "a")
    );
}

#[test]
fn an_unusable_last_brace_does_not_fall_back_to_an_earlier_one() {
    let (table, issues) = read(&text(&[("keyframe.a", FADE), ("keyframe.a", "time,1s")]));
    let reason = UnusableReason::NoTarget;
    assert_eq!(issues, [(1, F::Replaced), (7, F::Unusable(reason))]);
    assert_eq!(
        table.get("a"),
        Some(&KeyframeEntry {
            origin: KeyframeOrigin::Shell,
            body: KeyframeBody::Unusable(reason),
        })
    );
}

#[test]
fn an_unusable_heading_does_not_replace_a_definition() {
    let (table, issues) = read(&text(&[("keyframe.a", FADE), ("Keyframe.a", TURN)]));
    assert_eq!(issues, [(7, F::HeadingNotLowercase)]);
    assert_eq!(motion(&table, "a").target, KeyframeTarget::Alpha);
}

#[test]
fn braces_of_several_texts_are_read_in_the_given_order() {
    let mut all = braces(&text(&[("keyframe.a", FADE)]));
    all.extend(braces(&text(&[("keyframe.a", TURN), ("keyframe.b", FADE)])));
    let (table, issues) = KeyframeTable::read(SHELL, &all);
    let [issue] = &issues[..] else {
        panic!("{issues:?}");
    };
    assert_eq!((&issue.row, &issue.fault), (&all[0].head, &F::Replaced));
    assert_eq!(motion(&table, "a").target, KeyframeTarget::Rotate);
    assert_eq!(motion(&table, "b").target, KeyframeTarget::Alpha);
}

#[test]
fn builtin_definitions_are_there_without_records() {
    let (table, issues) = KeyframeTable::read(SHELL, &[]);
    assert_eq!(issues, []);
    assert_eq!(table, KeyframeTable::default());
    assert_eq!(names(&table), ["hop", "swing"]);
    assert_eq!(table.get("nothing"), None);
    for name in ["hop", "swing"] {
        assert_eq!(table.get(name).unwrap().origin, KeyframeOrigin::Builtin);
        let def = motion(&table, name);
        assert_eq!((&*def.name, def.shell), (name, None));
        assert_eq!(def.time, TimeSpan::try_from_secs_f64(0.3).unwrap());
    }

    let hop = motion(&table, "hop");
    assert_eq!(hop.target, KeyframeTarget::Translate(Axes::Y));
    let em = |value| {
        let unit = LengthUnit::Em;
        KeyframeValue::Length(Length { value, unit })
    };
    let px = |value| {
        let unit = LengthUnit::Px;
        KeyframeValue::Length(Length { value, unit })
    };
    assert_eq!(
        points(hop),
        [(0.0, px(0.0)), (0.5, em(-0.3)), (1.0, px(0.0))]
    );
    let swing = motion(&table, "swing");
    assert_eq!(swing.target, KeyframeTarget::Rotate);
    let degrees = [
        (0.0, 0.0),
        (0.125, 13.0),
        (0.375, -9.0),
        (0.625, 6.0),
        (0.875, -2.0),
        (1.0, 0.0),
    ]
    .map(|(offset, value)| (offset, KeyframeValue::Degrees(value)));
    assert_eq!(points(swing), degrees);
}

#[test]
fn the_same_text_in_a_shell_gives_the_same_values_as_the_builtins() {
    let (table, issues) = read(BUILTIN_TEXT);
    assert_eq!(issues, []);
    assert_eq!(names(&table), ["hop", "swing"]);
    for name in ["hop", "swing"] {
        assert_eq!(table.get(name).unwrap().origin, KeyframeOrigin::Shell);
        let written = motion(&table, name);
        assert_eq!(written.shell, Some(SHELL));
        let builtin = KeyframeTable::default();
        let builtin = KeyframeDef {
            shell: Some(SHELL),
            ..motion(&builtin, name).clone()
        };
        assert_eq!(*written, builtin);
    }
}

#[test]
fn a_shell_replaces_only_the_builtin_it_names() {
    let (table, issues) = read(&text(&[("keyframe.hop", FADE)]));
    assert_eq!(issues, []);
    assert_eq!(table.get("hop").unwrap().origin, KeyframeOrigin::Shell);
    assert_eq!(motion(&table, "hop").target, KeyframeTarget::Alpha);
    assert_eq!(table.get("swing"), KeyframeTable::default().get("swing"));
}

#[test]
fn an_unusable_shell_definition_replaces_the_builtin() {
    let (table, issues) = read(&text(&[("keyframe.swing", "target,rotate\ntime,1s")]));
    let reason = UnusableReason::NoPoints;
    assert_eq!(issues, [(1, F::Unusable(reason))]);
    assert_eq!(
        table.get("swing"),
        Some(&KeyframeEntry {
            origin: KeyframeOrigin::Shell,
            body: KeyframeBody::Unusable(reason),
        })
    );
}
