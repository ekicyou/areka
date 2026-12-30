use super::*;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{AnimationKeyframeRow, AnimationRowKind, KeyframeBlock, parse_all};
use dola::TimeDelta;
use dola::runtime::{FillMode, IterationDelay};

use KeyframeFault as F;

const DEFS: &str = "\
keyframe.A
{
target,alpha
time,1s
frame,0%,0
}
keyframe.B
{
target,rotate
time,1s
frame,0%,0deg
}
keyframe.S
{
target,translate-y
time,1s
iteration-count,infinite
option,shared
frame,50%,3
}
keyframe.pair
{
keyframe,A,B
}
keyframe.mix
{
keyframe,A,S
}
keyframe.bad
{
time,1s
}
";

/// `DEFS` に `defs` を足した表で、`expanded` の続きから `rows` を順に読む。
fn read_with(
    defs: &str,
    mut expanded: ExpandedNames,
    rows: &str,
    words_of: impl Fn(&KeyframeBlock) -> Vec<Vec<OptionWord>>,
    takes_name: bool,
) -> (Vec<(ReadRow, Vec<F>)>, ExpandedNames) {
    let text = parse_all(&format!("{DEFS}{defs}surface0\n{{\n{rows}\n}}\n")).keyframes;
    let (table, _) = KeyframeTable::read(SetId(0), &text.braces);
    let read = words_of(&text.surfaces[&0])
        .iter()
        .map(|words| read_row(words, takes_name, &table, &mut expanded))
        .collect();
    (read, expanded)
}

/// element の行を、座標より後ろの綴りから作って順に読む。
fn elements_from(
    defs: &str,
    expanded: ExpandedNames,
    options: &[&str],
) -> (Vec<(ReadRow, Vec<F>)>, ExpandedNames) {
    let rows: Vec<_> = options
        .iter()
        .map(|options| format!("element0,overlay,a.png,0,0,{options}"))
        .collect();
    let words = |block: &KeyframeBlock| block.elements.iter().map(|e| e.words.clone()).collect();
    read_with(defs, expanded, &rows.join("\n"), words, true)
}

/// 上限まで残り `left` のところから読む。返す数は最後の残り。
fn elements(left: usize, options: &[&str]) -> (Vec<(ReadRow, Vec<F>)>, usize) {
    let start = ExpandedNames {
        accepted: MAX_EXPANDED_NAMES - left,
        refused: 0,
    };
    let (read, end) = elements_from("", start, options);
    (read, MAX_EXPANDED_NAMES - end.accepted)
}

fn element(options: &str) -> (ReadRow, Vec<F>) {
    elements(MAX_EXPANDED_NAMES, &[options]).0.remove(0)
}

fn own(row: &str) -> (ReadRow, Vec<F>) {
    let words = |block: &KeyframeBlock| block.own.iter().map(|(words, _)| words.clone()).collect();
    read_with("", ExpandedNames::default(), row, words, false)
        .0
        .remove(0)
}

fn animation(row: &str) -> (ReadRow, Vec<F>) {
    let words = |block: &KeyframeBlock| {
        let words = |row: &AnimationKeyframeRow| match &row.kind {
            AnimationRowKind::Keyframe(words) => words.clone(),
            other => panic!("{other:?}"),
        };
        block.animations.iter().map(words).collect()
    };
    read_with("", ExpandedNames::default(), row, words, false)
        .0
        .remove(0)
}

fn names(row: &ReadRow) -> Vec<&str> {
    row.applied.iter().map(|a| &*a.def().name).collect()
}

fn delays(row: &ReadRow) -> Vec<Option<TimeDelta>> {
    row.applied.iter().map(|a| a.options().delay).collect()
}

fn delay(secs: f64) -> Option<TimeDelta> {
    Some(TimeDelta::try_from_secs_f64(secs).unwrap())
}

fn s(name: &str) -> String {
    name.to_string()
}

fn list(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| s(name)).collect()
}

#[test]
fn name_groups_and_origin_are_read_from_an_element_row() {
    let (row, faults) =
        element("--Name , 腕 ,--KEYFRAME, B , A,--Delay,200ms,--transform-origin,50%,10px");
    assert_eq!(faults, []);
    assert_eq!(row.name.as_deref(), Some("腕"));
    assert_eq!(names(&row), ["B", "A"]);
    assert_eq!(delays(&row), [delay(0.2); 2]);
    assert_eq!(
        row.transform_origin,
        read_transform_origin(&list(&["50%", "10px"])).ok()
    );
}

#[test]
fn unwritten_parts_stay_unwritten() {
    let (row, faults) = element("--keyframe,A");
    assert_eq!((row.name, row.transform_origin), (None, None));
    assert_eq!(row.applied[0].options(), &PlayOptions::default());
    assert_eq!(faults, []);

    let (row, faults) = element("--name,腕");
    assert_eq!((row.name.as_deref(), names(&row).len()), (Some("腕"), 0));
    assert_eq!(faults, []);

    let (row, faults) = element("--transform-origin,1,2");
    assert!(row.transform_origin.is_some() && row.applied.is_empty());
    assert_eq!(faults, []);
}

#[test]
fn options_reach_every_name_of_their_own_group_only() {
    let (row, faults) = element(
        "--keyframe,A,--transform-origin,0,0,--fill-mode,both,--keyframe,pair,--delay,200ms,--keyframe,B",
    );
    assert_eq!(faults, []);
    assert_eq!(names(&row), ["A", "A", "B", "B"]);
    assert_eq!(delays(&row), [None, delay(0.2), delay(0.2), None]);
    let fills: Vec<_> = row.applied.iter().map(|a| a.options().fill_mode).collect();
    assert_eq!(fills, [Some(FillMode::Both), None, None, None]);
}

#[test]
fn a_nameless_group_takes_its_options_with_it() {
    for (options, expected) in [
        (
            "--keyframe,A,--keyframe,--delay,200ms",
            vec![F::NamelessKeyframe],
        ),
        (
            "--keyframe,A,--keyframe,,--delay,x,--delay,200ms,1",
            vec![F::EmptyNameField, F::NamelessKeyframe],
        ),
        (
            "--keyframe,--time,1s,--keyframe,A,--keyframe",
            vec![F::NamelessKeyframe],
        ),
    ] {
        let (row, faults) = element(options);
        assert_eq!(names(&row), ["A"], "{options}");
        assert_eq!(row.applied[0].options(), &PlayOptions::default());
        assert_eq!(faults, expected, "{options}");
    }
}

#[test]
fn empty_name_fields_are_dropped_and_recorded_once() {
    let (row, faults) = element("--keyframe,,A,,--keyframe,B,");
    assert_eq!(names(&row), ["A", "B"]);
    assert_eq!(faults, [F::EmptyNameField]);
}

#[test]
fn play_options_before_the_first_group_are_dropped() {
    let (row, faults) = element("--Delay,1s,--time,x,--keyframe,A");
    assert_eq!(names(&row), ["A"]);
    assert_eq!(row.applied[0].options(), &PlayOptions::default());
    let before = |name| F::OptionBeforeKeyframe(s(name));
    assert_eq!(faults, [before("--Delay"), before("--time")]);

    let (_, faults) = element("--name,腕,--delay,1s");
    assert_eq!(faults, [before("--delay")]);
}

#[test]
fn the_motion_itself_cannot_be_overridden() {
    let (row, faults) =
        element("--keyframe,A,--easing,linear,--Composition,add,--option,shared,--target,x");
    assert_eq!(names(&row), ["A"]);
    let fixed = |name| F::OptionNotOverridable(s(name));
    assert_eq!(
        faults,
        [
            fixed("--easing"),
            fixed("--Composition"),
            fixed("--option"),
            fixed("--target")
        ]
    );
}

#[test]
fn unreadable_options_are_dropped_and_the_names_still_apply() {
    let (row, faults) = element("--keyframe,A,--time,x,--delay,1s,--transform-origin,10");
    assert_eq!((names(&row), delays(&row)), (vec!["A"], vec![delay(1.0)]));
    assert_eq!(row.applied[0].options().time, None);
    assert_eq!(row.transform_origin, None);
    let unreadable = |name| F::OptionUnreadable(s(name));
    assert_eq!(
        faults,
        [unreadable("--transform-origin"), unreadable("--time")]
    );
}

#[test]
fn the_last_of_repeated_options_wins() {
    let (row, faults) = element(
        "--name,前,--transform-origin,1,1,--keyframe,A,--delay,1s,--delay,2s,--NAME,後,--transform-origin,2,3",
    );
    assert_eq!(row.name.as_deref(), Some("後"));
    assert_eq!(
        row.transform_origin,
        read_transform_origin(&list(&["2", "3"])).ok()
    );
    assert_eq!(delays(&row), [delay(2.0)]);
    let repeated = |name| F::RepeatedOption(s(name));
    assert_eq!(
        faults,
        [
            repeated("--name"),
            repeated("--transform-origin"),
            repeated("--delay")
        ]
    );

    let (row, faults) =
        element("--name,前,--name,--transform-origin,1,1,--transform-origin,1,--keyframe,A");
    assert_eq!((row.name, row.transform_origin), (None, None));
    assert_eq!(
        faults,
        [
            repeated("--name"),
            F::EmptyElementName,
            repeated("--transform-origin"),
            F::OptionUnreadable(s("--transform-origin"))
        ]
    );
}

#[test]
fn the_same_option_in_two_groups_is_not_a_repeat() {
    let (row, faults) = element("--keyframe,A,--delay,1s,--keyframe,B,--delay,0");
    assert_eq!(delays(&row), [delay(1.0), delay(0.0)]);
    assert_eq!(faults, []);
}

#[test]
fn extra_fields_of_one_row_are_one_record() {
    let (row, faults) = element(
        "--name,腕,x,--transform-origin,1,2,3,--keyframe,A,--delay,1s,2s,--time,1s,2s,--keyframe,B,--iteration-delay,0,1",
    );
    assert_eq!(row.name.as_deref(), Some("腕"));
    assert!(row.transform_origin.is_some());
    assert_eq!(delays(&row), [delay(1.0), None]);
    assert_eq!(
        row.applied[1].options().iteration_delay,
        Some(IterationDelay::None)
    );
    assert_eq!(faults, [F::ExtraFields]);
    for one in [
        "--name,腕,x",
        "--transform-origin,1,2,3",
        "--keyframe,A,--rate,1,2",
    ] {
        assert_eq!(element(one).1, [F::ExtraFields], "{one}");
    }
}

#[test]
fn empty_and_reserved_names_only_lose_the_name() {
    for (name, fault) in [
        ("--name", F::EmptyElementName),
        ("--name,", F::EmptyElementName),
        ("--name,balloon", F::ReservedName),
    ] {
        let (row, faults) = element(&format!("--keyframe,A,{name},--transform-origin,1,2"));
        assert_eq!((row.name.as_deref(), names(&row)), (None, vec!["A"]));
        assert!(row.transform_origin.is_some());
        assert_eq!(faults, [fault], "{name}");
    }
    let (row, faults) = element("--name,Balloon");
    assert_eq!(row.name.as_deref(), Some("Balloon"));
    assert_eq!(faults, []);
}

#[test]
fn missing_unusable_and_repeated_names_are_one_record_per_kind() {
    let (row, faults) = element("--keyframe,無,A,bad,pair,無,--keyframe,他,bad,hop");
    assert_eq!(names(&row), ["A", "B", "hop"]);
    assert_eq!(
        faults,
        [
            F::MissingName(list(&["無", "他"])),
            F::UnusableName(list(&["bad"])),
            F::AppliedTwice(list(&["A"])),
        ]
    );
}

#[test]
fn shared_definitions_drop_the_options_but_keep_the_origin() {
    let (row, faults) =
        element("--keyframe,mix,--delay,1s,--keyframe,S,--time,1s,--transform-origin,1,2");
    assert_eq!(names(&row), ["A", "S", "S"]);
    assert_eq!(delays(&row), [delay(1.0), None, None]);
    assert_eq!(row.applied[2].options(), &PlayOptions::default());
    assert!(row.applied[1].def().shared && row.transform_origin.is_some());
    assert_eq!(faults, [F::SharedPlayOptions(list(&["S"]))]);

    assert_eq!(element("--keyframe,S,--keyframe,A,--delay,1s").1, []);
    assert_eq!(
        element("--keyframe,S,--delay,x").1,
        [F::OptionUnreadable(s("--delay"))]
    );
}

#[test]
fn surface_and_animation_rows_read_the_same_groups_but_take_no_name() {
    let rest = ",A,--delay,1s,--keyframe,B,--transform-origin,1,2,--name,腕,--clipping,0,0,1,1,--easing,ease";
    let expected = element("--keyframe,A,--delay,1s,--keyframe,B,--transform-origin,1,2").0;
    for (row, faults) in [
        own(&format!("keyframe{rest}")),
        animation(&format!("animation10.keyframe{rest}")),
    ] {
        assert_eq!(row, expected);
        assert_eq!(
            faults,
            [
                F::UnknownOption(s("--name")),
                F::UnknownOption(s("--clipping")),
                F::OptionNotOverridable(s("--easing")),
            ]
        );
    }
    assert_eq!(
        own("keyframe"),
        (ReadRow::default(), vec![F::NamelessKeyframe])
    );
}

#[test]
fn a_row_that_uses_up_the_limit_exactly_is_applied() {
    let (read, left) = elements(4, &["--keyframe,pair,--keyframe,A", "--keyframe,A"]);
    assert_eq!(names(&read[0].0), ["A", "B", "A"]);
    assert_eq!(read[0].1, []);
    assert_eq!(read[1], (ReadRow::default(), vec![F::TooManyApplied]));
    assert_eq!(left, 0);
}

#[test]
fn a_row_over_the_limit_loses_its_references_and_later_small_rows_still_apply() {
    let (read, left) = elements(
        3,
        &[
            "--name,腕,--transform-origin,1,2,--keyframe,無,S,--delay,1s,--keyframe,A,A",
            "--keyframe,pair",
            "--name,足",
        ],
    );
    let (over, faults) = &read[0];
    assert_eq!(over.name.as_deref(), Some("腕"));
    assert!(over.transform_origin.is_some() && over.applied.is_empty());
    assert_eq!(*faults, [F::TooManyApplied]);
    assert_eq!((names(&read[1].0), &read[1].1), (vec!["A", "B"], &vec![]));
    assert_eq!(
        (read[2].0.name.as_deref(), &read[2].1),
        (Some("足"), &vec![])
    );
    assert_eq!(left, 0);
}

#[test]
fn the_limit_counts_every_name_it_looks_at() {
    let (read, left) = elements(10, &["--keyframe,無,bad,A,pair"]);
    assert_eq!(names(&read[0].0), ["A", "B"]);
    assert_eq!(left, 10 - 6);
}

#[test]
fn an_over_limit_row_keeps_the_records_that_do_not_depend_on_its_definitions() {
    let (read, _) = elements(
        2,
        &["--keyframe,,無,S,--delay,x,--time,1s,--keyframe,A,--rate,1,2,--easing,ease,--keyframe"],
    );
    let (row, faults) = &read[0];
    assert_eq!(*row, ReadRow::default());
    assert_eq!(
        *faults,
        [
            F::OptionNotOverridable(s("--easing")),
            F::OptionUnreadable(s("--delay")),
            F::EmptyNameField,
            F::NamelessKeyframe,
            F::ExtraFields,
            F::TooManyApplied,
        ]
    );
}

#[test]
fn refused_rows_stop_opening_composites_once_their_own_total_is_spent() {
    const WIDE: usize = 200_000;
    let inner = ",hop".repeat(WIDE);
    let defs =
        format!("keyframe.a\n{{\nkeyframe{inner}\n}}\nkeyframe.b\n{{\nkeyframe{inner}\n}}\n");
    let mut rows = vec!["--name,腕,--transform-origin,1,2,--keyframe,a,b"; 20];
    rows.extend([
        "--name,腕,--transform-origin,1,2,--keyframe,pair",
        "--keyframe,A,--keyframe,B,無",
    ]);
    let (read, end) = elements_from(&defs, ExpandedNames::default(), &rows);
    for (row, faults) in &read[..21] {
        assert_eq!(*faults, [F::TooManyApplied]);
        assert_eq!(row.name.as_deref(), Some("腕"));
        assert!(row.transform_origin.is_some() && row.applied.is_empty());
    }
    assert_eq!(names(&read[21].0), ["A", "B"]);
    assert_eq!(read[21].1, [F::MissingName(list(&["無"]))]);
    let refused = 2 * (2 + WIDE);
    assert!(refused <= MAX_EXPANDED_NAMES + 2 + WIDE);
    let accepted = 3;
    assert_eq!(end, ExpandedNames { accepted, refused });
}

#[test]
fn groups_resolved_before_the_refusal_count_as_looked_at() {
    let start = ExpandedNames {
        accepted: MAX_EXPANDED_NAMES - 6,
        refused: MAX_EXPANDED_NAMES - 10,
    };
    let row = "--keyframe,pair,--keyframe,mix,A";
    let (read, end) = elements_from("", start, &[row, row, row, "--keyframe,A"]);
    for (row, faults) in &read[..3] {
        assert_eq!(
            (names(row).len(), &faults[..]),
            (0, &[F::TooManyApplied][..])
        );
    }
    assert_eq!(names(&read[3].0), ["A"]);
    assert_eq!(end.accepted, start.accepted + 1);
    assert_eq!(end.refused, start.refused + 2 * 5);
}

#[test]
fn naming_an_oversized_composite_costs_almost_nothing() {
    let inner = ",hop".repeat(MAX_EXPANDED_NAMES);
    let defs = format!("keyframe.big\n{{\nkeyframe{inner}\n}}\n");
    let mut rows = vec!["--keyframe,big"; 100];
    rows.push("--keyframe,pair");
    let (read, end) = elements_from(&defs, ExpandedNames::default(), &rows);
    assert!(read[..100].iter().all(|(_, f)| *f == [F::TooManyApplied]));
    assert_eq!(names(&read[100].0), ["A", "B"]);
    assert_eq!((end.accepted, end.refused), (3, 100));
}

#[test]
fn a_long_name_reached_through_a_composite_is_not_copied_into_every_record() {
    const ROWS: usize = 200;
    let long = "長".repeat(10_000);
    let defs = format!(
        "keyframe.{long}\n{{\ntarget,alpha\ntime,1s\niteration-count,infinite\noption,shared\nframe,0%,0\n}}\n\
         keyframe.twice\n{{\nkeyframe,{long},{long}\n}}\n"
    );
    let rows = vec!["--keyframe,twice,--delay,1s,--keyframe,twice,--delay,1s"; ROWS];
    let (read, _) = elements_from(&defs, ExpandedNames::default(), &rows);
    let cut = format!("{}…", "長".repeat(64));
    for (row, faults) in &read {
        assert_eq!(names(row), [&*long; 2]);
        assert_eq!(
            *faults,
            [
                F::AppliedTwice(vec![cut.clone()]),
                F::SharedPlayOptions(vec![cut.clone()])
            ]
        );
    }
}

#[test]
fn long_names_with_the_same_head_stay_separate_in_a_record() {
    let head = "x".repeat(64);
    let cut = format!("{head}…");
    let (row, faults) = element(&format!("--keyframe,{head},{head}1,A,{head}2,{head}1"));
    assert_eq!(names(&row), ["A"]);
    assert_eq!(faults, [F::MissingName(vec![head, cut.clone(), cut])]);
}
