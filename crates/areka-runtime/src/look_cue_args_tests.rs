// `\![set,scaling]`・`\![set,alpha]` の引数の読みの決定論テスト。

use dola::TimeSpan;

use super::LookValue::{Keep, Percent};
use super::*;

fn toks(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn scaling(items: &[&str]) -> ParsedLook<ScalingDirective> {
    parse_scaling_directive(1, &toks(items))
}

fn alpha(items: &[&str]) -> ParsedLook<AlphaDirective> {
    parse_alpha_directive(0, &toks(items))
}

#[test]
fn scaling_single_value_applies_to_both_axes() {
    let p = scaling(&["scaling", "150"]);
    assert_eq!(
        p.directive,
        ScalingDirective {
            scope: 1,
            x: Percent(150.0),
            y: Percent(150.0)
        }
    );
    assert!(p.notes.is_empty() && p.timing_notes.is_empty());
    assert_eq!(p.motion.duration, TimeSpan::ZERO);
}

#[test]
fn scaling_two_values_are_separate_and_time_is_third() {
    let p = scaling(&["scaling", "50", "200", "300"]);
    assert_eq!(
        (p.directive.x, p.directive.y),
        (Percent(50.0), Percent(200.0))
    );
    assert_eq!(p.motion.duration, TimeSpan::from_millis(300));
    assert!(p.notes.is_empty());
}

#[test]
fn scaling_accepts_decimal_and_negative() {
    let p = scaling(&["scaling", "-100", "33.5"]);
    assert_eq!(
        (p.directive.x, p.directive.y),
        (Percent(-100.0), Percent(33.5))
    );
    assert!(p.notes.is_empty());
}

#[test]
fn scaling_named_time_and_wait_do_not_shift_value_fields() {
    let p = scaling(&["scaling", "--time=500", "80", "--wait", "90"]);
    assert_eq!(
        (p.directive.x, p.directive.y),
        (Percent(80.0), Percent(90.0))
    );
    assert_eq!(p.motion.duration, TimeSpan::from_millis(500));
    assert!(p.notes.is_empty());
}

#[test]
fn scaling_unreadable_value_keeps_and_notes() {
    let p = scaling(&["scaling", "abc", "120"]);
    assert_eq!((p.directive.x, p.directive.y), (Keep, Percent(120.0)));
    assert_eq!(
        p.notes,
        vec![LookNote::UnparsableValue {
            field: "x",
            token: "abc".into()
        }]
    );
    let q = scaling(&["scaling", "100", "NaN"]);
    assert_eq!(q.directive.y, Keep);
    assert_eq!(q.notes.len(), 1);
}

#[test]
fn scaling_without_value_keeps_and_notes_missing() {
    let p = scaling(&["scaling"]);
    assert_eq!((p.directive.x, p.directive.y), (Keep, Keep));
    assert_eq!(p.notes, vec![LookNote::MissingValue]);
}

#[test]
fn unknown_key_and_option_are_noted() {
    let p = scaling(&["scaling", "100", "--foo=1", "--option=bar", "--option="]);
    assert_eq!(
        p.notes,
        vec![
            LookNote::UnknownKey { key: "foo".into() },
            LookNote::UnknownOption {
                value: "bar".into()
            }
        ]
    );
    assert_eq!(p.directive.x, Percent(100.0));
}

#[test]
fn ease_is_an_unknown_key() {
    let p = scaling(&["scaling", "150", "--ease=in"]);
    assert_eq!(p.notes, vec![LookNote::UnknownKey { key: "ease".into() }]);
    let p = alpha(&["alpha", "50", "--ease=in"]);
    assert_eq!(p.notes, vec![LookNote::UnknownKey { key: "ease".into() }]);
}

#[test]
fn alpha_in_range_and_time_is_second() {
    let p = alpha(&["alpha", "40.5", "250"]);
    assert_eq!(
        p.directive,
        AlphaDirective {
            scope: 0,
            value: Percent(40.5)
        }
    );
    assert_eq!(p.motion.duration, TimeSpan::from_millis(250));
    assert!(p.notes.is_empty());
}

#[test]
fn alpha_over_100_is_100_and_negative_is_keep_without_notes() {
    let over = alpha(&["alpha", "250"]);
    assert_eq!(over.directive.value, Percent(100.0));
    assert!(over.notes.is_empty());
    let neg = alpha(&["alpha", "-5"]);
    assert_eq!(neg.directive.value, Keep);
    assert!(neg.notes.is_empty());
}

#[test]
fn alpha_unreadable_and_missing_and_unknown() {
    let p = alpha(&["alpha", "x1", "--bar=2"]);
    assert_eq!(p.directive.value, Keep);
    assert_eq!(
        p.notes,
        vec![
            LookNote::UnknownKey { key: "bar".into() },
            LookNote::UnparsableValue {
                field: "alpha",
                token: "x1".into()
            }
        ]
    );
    assert_eq!(alpha(&["alpha"]).notes, vec![LookNote::MissingValue]);
}
