use super::*;

use std::collections::BTreeMap;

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
    let before = |names: &[&str]| F::OptionBeforeKeyframe(list(names));
    assert_eq!(faults, [before(&["--Delay", "--time"])]);

    let (_, faults) = element("--name,腕,--delay,1s");
    assert_eq!(faults, [before(&["--delay"])]);
}

#[test]
fn the_motion_itself_cannot_be_overridden() {
    let (row, faults) =
        element("--keyframe,A,--easing,linear,--Composition,add,--option,shared,--target,x");
    assert_eq!(names(&row), ["A"]);
    let fixed = |names: &[&str]| F::OptionNotOverridable(list(names));
    assert_eq!(
        faults,
        [fixed(&[
            "--easing",
            "--Composition",
            "--option",
            "--target"
        ])]
    );
}

#[test]
fn unreadable_options_are_dropped_and_the_names_still_apply() {
    let (row, faults) = element("--keyframe,A,--time,x,--delay,1s,--transform-origin,10");
    assert_eq!((names(&row), delays(&row)), (vec!["A"], vec![delay(1.0)]));
    assert_eq!(row.applied[0].options().time, None);
    assert_eq!(row.transform_origin, None);
    let unreadable = |names: &[&str]| F::OptionUnreadable(list(names));
    assert_eq!(faults, [unreadable(&["--transform-origin", "--time"])]);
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
    let repeated = |names: &[&str]| F::RepeatedOption(list(names));
    assert_eq!(
        faults,
        [repeated(&["--name", "--transform-origin", "--delay"])]
    );

    let (row, faults) =
        element("--name,前,--name,--transform-origin,1,1,--transform-origin,1,--keyframe,A");
    assert_eq!((row.name, row.transform_origin), (None, None));
    assert_eq!(
        faults,
        [
            repeated(&["--name", "--transform-origin"]),
            F::EmptyElementName,
            F::OptionUnreadable(list(&["--transform-origin"]))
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
        [F::OptionUnreadable(list(&["--delay"]))]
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
                F::UnknownOption(list(&["--name", "--clipping"])),
                F::OptionNotOverridable(list(&["--easing"])),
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
            F::OptionNotOverridable(list(&["--easing"])),
            F::OptionUnreadable(list(&["--delay"])),
            F::EmptyNameField,
            F::NamelessKeyframe,
            F::ExtraFields,
            F::TooManyApplied,
        ]
    );
}

#[test]
fn refused_rows_stop_opening_composites_once_their_own_total_is_spent() {
    const WIDE: usize = MAX_EXPANDED_NAMES / 4 * 3;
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

/// `DEFS` の後ろに `text` を足したシェルを読む。
fn reading(text: &str) -> KeyframeReading {
    let text = parse_all(&format!("{DEFS}{text}"));
    let own = KeyframeSource {
        text: &text.keyframes,
        shell: &text.shell,
    };
    KeyframeReading::new(&[own], CopiedBraces::default())
}

/// `surface0` のブレス 1 つに `rows` を書いて読む。
fn brace(rows: &str) -> KeyframeReading {
    reading(&format!("surface0\n{{\n{rows}\n}}\n"))
}

/// 記録の行の原文と種類。`DEFS` の `bad` の記録は除く。
fn issues(reading: &KeyframeReading) -> Vec<(&str, F)> {
    let issues = reading.issues.iter();
    issues
        .filter(|issue| &*issue.row.heading != "keyframe.bad")
        .inspect(|issue| assert_eq!((issue.shell, issue.surfaces), (SetId(0), None)))
        .map(|issue| (&*issue.row.text, issue.fault.clone()))
        .collect()
}

fn only_block(blocks: &BTreeMap<CopiedFrom, ReadBlock>) -> &ReadBlock {
    assert_eq!(blocks.len(), 1);
    &blocks[&CopiedFrom {
        shell: SetId(0),
        at: 0,
    }]
}

fn target_names(target: &TargetKeyframes) -> Vec<&str> {
    target.applied.iter().map(|a| &*a.def().name).collect()
}

fn first_length(target: &TargetKeyframes) -> Option<f64> {
    target.transform_origin.map(|[x, _]| x.value)
}

const PATTERN: &str = "animation10.interval,never\nanimation10.pattern0,overlay,1,0,0,0\n";

#[test]
fn the_definitions_can_be_looked_up_before_the_surfaces_are_built() {
    let reading = reading("keyframe.C\n{\nkeyframe,A,無\n}\n");
    let [table] = reading.tables() else {
        panic!("{}", reading.tables().len());
    };
    assert!(["A", "pair", "C", "hop"].map(|name| table.get(name).is_some()) == [true; 4]);
    assert_eq!(
        issues(&reading),
        [("keyframe,A,無", F::MissingName(list(&["無"])))]
    );
    assert!(reading.surfaces.is_empty() && reading.appends.is_empty());
}

#[test]
fn element_rows_keep_their_position_name_and_merged_target() {
    let last = "element1,overlay,c.png,0,0,--name,腕,--transform-origin,1,2,--keyframe,A,--delay,1s,--keyframe,B,A,--delay,2s";
    let reading = brace(&format!("element1,overlay,a.png,0,0\n{last}"));
    let [element] = &only_block(&reading.surfaces).elements[..] else {
        panic!("{reading:?}");
    };
    assert_eq!((element.number, element.nth), (1, 1));
    assert_eq!(element.name.as_deref(), Some("腕"));
    assert_eq!(&*element.row.text, last);
    assert_eq!(target_names(&element.target), ["B", "A"]);
    assert_eq!(element.target.applied[1].options().delay, delay(2.0));
    assert_eq!(first_length(&element.target), Some(1.0));
    assert_eq!(issues(&reading), [(last, F::AppliedTwice(list(&["A"])))]);
}

#[test]
fn an_element_row_that_cannot_be_drawn_is_skipped_without_a_record() {
    let reading = brace(
        "element0,blend-add-glow,a.png,0,0,--name,腕,--keyframe,無,--delay,x\n\
         element0,overlay,a.png,0,0,--name,足",
    );
    let elements = &only_block(&reading.surfaces).elements;
    let found: Vec<_> = elements
        .iter()
        .map(|e| (e.nth, e.name.as_deref()))
        .collect();
    assert_eq!(found, [(1, Some("足"))]);
    assert_eq!(issues(&reading), []);
}

#[test]
fn balloon_and_miscased_rows_are_one_record_each_and_never_applied() {
    let balloon = "element3,balloon,0,0,0,--name,腕,--keyframe,無,--transform-origin,x";
    let rows = format!(
        "{PATTERN}{balloon}\nKeyframe,A,無\nanimation10.Name,帽子\nanimation10.Keyframe,A,無"
    );
    let reading = brace(&rows);
    assert_eq!(
        issues(&reading),
        [
            (balloon, F::OnBalloon),
            ("Keyframe,A,無", F::RowNotLowercase),
            ("animation10.Keyframe,A,無", F::RowNotLowercase),
        ]
    );
    let blocks = reading.surfaces.values();
    for block in blocks {
        assert!(block.elements.is_empty() && block.own.is_empty() && block.animations.is_empty());
    }
}

#[test]
fn a_row_leaves_one_record_per_kind_however_many_options_are_wrong() {
    let wrong = |at: usize| {
        format!(",--x{at},1,--Easing,ease,--delay,x,--delay,y,--time,1s,--time,z,--keyframe,A,,A")
    };
    let row = "keyframe,A".to_string() + &(0..2_000).map(wrong).collect::<String>();
    let reading = brace(&row);
    let unknown: Vec<_> = (0..2_000).map(|at| format!("--x{at}")).collect();
    let faults: Vec<_> = issues(&reading).into_iter().map(|(_, one)| one).collect();
    assert_eq!(
        faults,
        [
            F::UnknownOption(unknown),
            F::OptionNotOverridable(list(&["--Easing"])),
            F::RepeatedOption(list(&["--delay", "--time"])),
            F::OptionUnreadable(list(&["--delay", "--time"])),
            F::EmptyNameField,
            F::AppliedTwice(list(&["A"])),
        ]
    );
    let messages = reading.issues.iter();
    let written: usize = messages
        .map(|one| one.message_in("surfaces.txt", |id| id.to_string()).len())
        .sum();
    assert!(written < 8 * row.len(), "{written}");
}

#[test]
fn an_option_in_the_coordinate_fields_is_one_record_and_the_rest_of_the_row_is_used() {
    let rows = [
        "element0,overlay,a.png,--keyframe,A",
        "element1,overlay,a.png,10,--NAME,腕",
        "element2,overlay,a.png,--name,腕,--keyframe,A",
        "element3,balloon,箱,--transform-origin,1,2",
    ];
    let undrawn = "element4,blend-add-glow,a.png,--keyframe,A";
    let reading = brace(&format!("{}\n{undrawn}", rows.join("\n")));
    let mut expected = rows.map(|row| (row, F::OptionInCoordinates));
    expected[3].1 = F::OnBalloon;
    assert_eq!(issues(&reading), expected);
    let elements = only_block(&reading.surfaces).elements.iter();
    let used = elements.filter(|one| !one.target.applied.is_empty());
    let used: Vec<_> = used.map(|one| (one.number, one.name.clone())).collect();
    assert_eq!(used, [(2, None)]);
}

#[test]
fn an_animation_without_a_pattern_in_its_brace_takes_no_name_and_no_reference() {
    let reading = reading(&format!(
        "surface0\n{{\n{PATTERN}animation20.interval,never\nanimation20.name,帽子\nanimation20.keyframe,無\nanimation10.keyframe,A\n}}\n\
         surface.append0\n{{\nanimation10.name,帽子\nanimation10.keyframe,A,--delay,x\nanimation10.keyframe,B\n}}\n"
    ));
    let animations = &only_block(&reading.surfaces).animations;
    assert_eq!(animations.keys().copied().collect::<Vec<_>>(), [10]);
    assert_eq!(target_names(&animations[&10].target), ["A"]);
    assert!(only_block(&reading.appends).animations.is_empty());
    assert_eq!(
        issues(&reading),
        [
            ("animation20.keyframe,無", F::NoPattern),
            ("animation10.keyframe,A,--delay,x", F::NoPattern),
            ("animation10.keyframe,B", F::NoPattern),
        ]
    );
}

#[test]
fn an_animation_in_the_old_format_is_applied_too() {
    let reading = brace("0interval,sometimes\n0pattern0,1,5,overlay,0,0\nanimation0.keyframe,A");
    assert_eq!(issues(&reading), []);
    let animations = &only_block(&reading.surfaces).animations;
    assert_eq!(target_names(&animations[&0].target), ["A"]);
}

#[test]
fn the_last_name_that_is_not_empty_names_the_animation() {
    let rows = "animation10.name,前\nanimation10.name,後,余り\nanimation10.name,\nanimation10.name";
    for rows in [format!("{PATTERN}{rows}"), format!("{rows}\n{PATTERN}")] {
        let reading = brace(&rows);
        assert_eq!(issues(&reading), []);
        let animation = &only_block(&reading.surfaces).animations[&10];
        let (name, row) = animation.name.as_ref().unwrap();
        assert_eq!((&**name, &*row.text), ("後", "animation10.name,後,余り"));
        assert_eq!(*animation.target, TargetKeyframes::default());
    }
}

#[test]
fn rows_of_one_animation_join_in_order_and_the_later_one_wins() {
    let first = "animation10.keyframe,A,B,hop,--delay,1s,--transform-origin,1,1";
    let second = "animation10.keyframe,B,--delay,2s,--transform-origin,2,2";
    let third = "animation10.keyframe,A,swing";
    let other =
        "animation11.pattern0,overlay,1,0,0,0\nanimation11.keyframe,A,--transform-origin,9,9";
    let reading = brace(&format!("{PATTERN}{first}\n{other}\n{second}\n{third}"));
    let animations = &only_block(&reading.surfaces).animations;
    let target = &animations[&10].target;
    assert_eq!(target_names(target), ["hop", "B", "A", "swing"]);
    let delays: Vec<_> = target.applied.iter().map(|a| a.options().delay).collect();
    assert_eq!(delays, [delay(1.0), delay(2.0), None, None]);
    assert_eq!(first_length(target), Some(2.0));
    assert_eq!(target_names(&animations[&11].target), ["A"]);
    assert_eq!(
        issues(&reading),
        [
            (first, F::AppliedTwice(list(&["A", "B"]))),
            (first, F::OriginOverridden),
        ]
    );
}

#[test]
fn repeats_inside_a_row_and_between_rows_are_one_record_on_the_losing_row() {
    for (first, second, twice) in [
        (
            "animation10.keyframe,A,pair,hop,--keyframe,hop,A",
            "animation10.keyframe,B",
            &["A", "B", "hop"][..],
        ),
        (
            "animation10.keyframe,A,A,hop",
            "animation10.keyframe,hop",
            &["A", "hop"],
        ),
    ] {
        let reading = brace(&format!("{PATTERN}{first}\n{second}"));
        assert_eq!(issues(&reading), [(first, F::AppliedTwice(list(twice)))]);
    }
}

#[test]
fn combined_names_are_compared_before_they_are_cut() {
    let head = "x".repeat(64);
    let cut = format!("{head}…");
    let def = |tail| format!("keyframe.{head}{tail}\n{{\ntarget,alpha\ntime,1s\nframe,0%,0\n}}\n");
    let row = format!("animation10.keyframe,{head}1,{head}1,--keyframe,{head}1,{head}2");
    let reading = reading(&format!(
        "{}{}surface0\n{{\n{PATTERN}{row}\nanimation10.keyframe,{head}2\n}}\n",
        def("1"),
        def("2")
    ));
    assert_eq!(
        issues(&reading),
        [(&*row, F::AppliedTwice(vec![cut.clone(), cut]))]
    );
}

#[test]
fn surface_rows_stay_unmerged_but_record_repeats_inside_the_row() {
    let first = "keyframe,A,--keyframe,A,--delay,1s,--transform-origin,1,1";
    let second = "keyframe,A,--transform-origin,2,2";
    let reading = reading(&format!("surface.append0\n{{\n{first}\n{second}\n}}\n"));
    let own = &only_block(&reading.appends).own;
    let rows: Vec<_> = own.iter().map(|(row, _)| &*row.text).collect();
    assert_eq!(rows, [first, second]);
    assert!(own.iter().all(|(_, read)| read.transform_origin.is_some()));
    assert_eq!(names(&own[1].1), ["A"]);
    assert_eq!(issues(&reading), [(first, F::AppliedTwice(list(&["A"])))]);
}

#[test]
fn every_brace_and_every_kind_of_row_shares_the_limit() {
    let wide = ",hop".repeat(MAX_EXPANDED_NAMES - 5);
    let reading = reading(&format!(
        "keyframe.wide\n{{\nkeyframe{wide}\n}}\n\
         surface0\n{{\n{PATTERN}element0,overlay,a.png,0,0,--keyframe,wide\nkeyframe,A\nanimation10.keyframe,A\n}}\n\
         surface.append0\n{{\nkeyframe,pair\nkeyframe,A\nkeyframe,A\n}}\n"
    ));
    assert_eq!(
        issues(&reading),
        [
            (
                "element0,overlay,a.png,0,0,--keyframe,wide",
                F::AppliedTwice(list(&["hop"]))
            ),
            ("keyframe,pair", F::TooManyApplied)
        ]
    );
    let used = ExpandedNames {
        accepted: MAX_EXPANDED_NAMES,
        refused: 1,
    };
    assert_eq!(reading.expanded, used);
}

#[test]
fn the_limit_is_spent_on_surfaces_then_appends_and_by_kind_inside_a_brace() {
    let half = ",hop".repeat(MAX_EXPANDED_NAMES / 2);
    let element = "element0,overlay,a.png,0,0,--keyframe,half";
    let in_order = [
        ("surface5", element),
        ("surface5", "keyframe,half"),
        ("surface5", "animation10.keyframe,half"),
        ("surface1", element),
        ("surface.append9", element),
    ];
    for start in 0..in_order.len() {
        let mut text = format!("keyframe.half\n{{\nkeyframe{half}\n}}\n");
        for heading in ["surface.append9", "surface5", "surface1"] {
            text += &format!("{heading}\n{{\n{PATTERN}");
            for (_, row) in in_order[start..].iter().rev().filter(|r| r.0 == heading) {
                text += &format!("{row}\n");
            }
            text += "}\n";
        }
        let reading = reading(&text);
        let refused = |issue: &&KeyframeIssue| issue.fault == F::TooManyApplied;
        assert_eq!(
            reading.issues.iter().filter(refused).count(),
            in_order.len() - start - 1
        );
        let mut used = reading.issues.iter();
        let used = used.find(|issue| matches!(issue.fault, F::AppliedTwice(_)));
        let row = &used.unwrap().row;
        assert_eq!((&*row.heading, &*row.text), in_order[start]);
    }
}
