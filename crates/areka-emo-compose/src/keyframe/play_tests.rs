use super::*;

use std::num::NonZeroU32;

use KeyframeFault::{ExtraFields, OptionUnreadable, RepeatedOption};

use crate::keyframe::LengthUnit;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn read(words: &[(&str, &[&str])]) -> (PlayOptions, Vec<KeyframeFault>) {
    let words: Vec<OptionWord> = words
        .iter()
        .map(|(name, values)| OptionWord {
            name: name.to_string(),
            values: strings(values),
        })
        .collect();
    read_play_options(&words)
}

fn span(secs: f64) -> TimeSpan {
    TimeSpan::try_from_secs_f64(secs).unwrap()
}

#[test]
fn reads_all_six_options_and_ignores_other_names() {
    let (options, faults) = read(&[
        ("--Time", &["400ms"]),
        ("--rate", &["50%"]),
        ("--delay", &["-0.2s"]),
        ("--name", &["腕"]),
        ("--iteration-count", &["3"]),
        ("--iteration-delay", &["2-6s"]),
        ("--FILL-MODE", &["Both"]),
        ("--easing", &["linear"]),
        ("--easing", &["ease"]),
    ]);
    assert_eq!(
        options,
        PlayOptions {
            time: Some(span(0.4)),
            rate: TimeScale::new(0.5),
            delay: Some(TimeDelta::try_from_secs_f64(-0.2).unwrap()),
            iteration_count: Some(IterationCount::Finite(NonZeroU32::new(3).unwrap())),
            iteration_delay: Some(IterationDelay::Range {
                min: span(2.0),
                max: span(6.0),
            }),
            fill_mode: Some(FillMode::Both),
        }
    );
    assert_eq!(faults, []);
}

#[test]
fn written_defaults_differ_from_unwritten_options() {
    assert_eq!(read(&[]), (PlayOptions::default(), vec![]));
    let (options, faults) = read(&[
        ("--iteration-delay", &["0"]),
        ("--delay", &["0"]),
        ("--fill-mode", &["none"]),
    ]);
    assert_eq!(
        options,
        PlayOptions {
            delay: Some(TimeDelta::try_from_secs_f64(0.0).unwrap()),
            iteration_delay: Some(IterationDelay::None),
            fill_mode: Some(FillMode::None),
            ..Default::default()
        }
    );
    assert_eq!(faults, []);
}

#[test]
fn unreadable_option_is_dropped_alone() {
    for (name, value) in [
        ("--time", "-1s"),
        ("--rate", "0"),
        ("--delay", "abc"),
        ("--iteration-count", "0"),
        ("--iteration-delay", "2s-6"),
        ("--fill-mode", "later"),
    ] {
        for values in [&[value][..], &[], &[""], &[value, "1"]] {
            let other = if name == "--time" {
                "--delay"
            } else {
                "--time"
            };
            let (options, faults) = read(&[(name, values), (other, &["1s"])]);
            let (expected, _) = read(&[(other, &["1s"])]);
            assert_ne!(expected, PlayOptions::default());
            assert_eq!(options, expected, "{name} {values:?}");
            assert_eq!(
                faults,
                [OptionUnreadable(vec![name.into()])],
                "{name} {values:?}"
            );
        }
    }
}

#[test]
fn last_of_repeated_options_wins() {
    let (options, faults) = read(&[
        ("--time", &["abc"]),
        ("--TIME", &["1s", "2s"]),
        ("--delay", &["1s"]),
        ("--time", &["3s"]),
    ]);
    assert_eq!(options.time, Some(span(3.0)));
    assert_eq!(
        options.delay,
        Some(TimeDelta::try_from_secs_f64(1.0).unwrap())
    );
    assert_eq!(
        faults,
        [RepeatedOption(vec!["--time".into(), "--TIME".into()])]
    );
}

#[test]
fn unreadable_last_option_leaves_it_unwritten() {
    let (options, faults) = read(&[("--time", &["1s"]), ("--time", &["abc"])]);
    assert_eq!(options, PlayOptions::default());
    assert_eq!(
        faults,
        [
            RepeatedOption(vec!["--time".into()]),
            OptionUnreadable(vec!["--time".into()])
        ]
    );
}

#[test]
fn extra_values_are_ignored_with_one_fault() {
    let (options, faults) = read(&[("--time", &["1s", "2s", "3s"])]);
    assert_eq!(options.time, Some(span(1.0)));
    assert_eq!(faults, [ExtraFields]);
}

#[test]
fn transform_origin_reads_two_lengths() {
    let length = |value, unit| Length { value, unit };
    for (values, expected) in [
        (
            &["32", "-14px"][..],
            [length(32.0, LengthUnit::Px), length(-14.0, LengthUnit::Px)],
        ),
        (
            &["50%", "100%"],
            [
                length(0.5, LengthUnit::Ratio),
                length(1.0, LengthUnit::Ratio),
            ],
        ),
        (
            &["1", "2", "abc"],
            [length(1.0, LengthUnit::Px), length(2.0, LengthUnit::Px)],
        ),
    ] {
        assert_eq!(
            read_transform_origin(&strings(values)),
            Ok(expected),
            "{values:?}"
        );
    }
}

#[test]
fn transform_origin_rejects_missing_or_unreadable_values() {
    for values in [
        &[][..],
        &["50%"],
        &["50% 100%"],
        &["1", ""],
        &["1em", "2"],
        &["1", "2em"],
        &["default", "default"],
    ] {
        assert_eq!(
            read_transform_origin(&strings(values)),
            Err(Unreadable),
            "{values:?}"
        );
    }
}
