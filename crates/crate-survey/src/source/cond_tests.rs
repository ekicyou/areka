use super::Truth::{self, False, True, Unknown};
use super::eval;
use crate::source::lex::lex;

fn value(predicate: &str) -> Truth {
    eval(&lex(predicate).unwrap())
}

#[track_caller]
fn assert_values(expected: Truth, predicates: &[&str]) {
    for predicate in predicates {
        assert_eq!(value(predicate), expected, "{predicate}");
    }
}

#[test]
fn conditions_that_need_test_are_false() {
    assert_values(
        False,
        &[
            "test",
            "all(test, windows)",
            r#"all(test, not(feature = "test-support"))"#,
        ],
    );
}

#[test]
fn test_or_the_test_support_feature_is_false() {
    assert_values(
        False,
        &[
            r#"feature = "test-support""#,
            r#"any(test, feature = "test-support")"#,
        ],
    );
}

#[test]
fn negated_test_conditions_are_true() {
    assert_values(True, &["not(test)", r#"not(feature = "test-support")"#]);
}

#[test]
fn conditions_that_production_may_meet_are_unknown() {
    assert_values(
        Unknown,
        &["windows", "any(doc, test)", "any(test, windows)"],
    );
}

#[test]
fn other_names_and_values_are_unknown() {
    assert_values(
        Unknown,
        &[
            r#"feature = "other""#,
            r#"target_os = "test-support""#,
            r#"test = "x""#,
            r#"target(os = "windows")"#,
            "not(windows)",
        ],
    );
}

#[test]
fn nested_not_flips_each_time() {
    assert_values(False, &["not(not(test))"]);
    assert_values(True, &["not(not(not(test)))"]);
    assert_values(Unknown, &["not(not(windows))"]);
    assert_values(True, &["not(all(test, windows))", "not(any(test, test))"]);
    assert_values(False, &["not(any(windows, not(test)))"]);
    assert_values(Unknown, &["not(any(test, windows))"]);
}

#[test]
fn all_and_any_follow_three_valued_logic() {
    assert_values(
        True,
        &["all(not(test), not(test))", "any(windows, not(test))"],
    );
    assert_values(Unknown, &["all(windows, not(test))"]);
    assert_values(False, &["all(windows, any(test, all(unix, test)))"]);
}

#[test]
fn trailing_commas_are_ignored() {
    assert_values(False, &["test,", "all(test, windows,)", "any(test,)"]);
    assert_values(True, &["not(test,)"]);
}

#[test]
fn a_predicate_inside_a_larger_file_is_evaluated_by_itself() {
    let tokens = lex("fn before() {}\n#[cfg(all(not(test), any(test, windows)))]").unwrap();
    let cfg = tokens.iter().position(|t| t.text == "cfg").unwrap();
    let close = tokens[cfg + 1].mate as usize;
    assert_eq!(eval(&tokens[cfg + 2..close]), Unknown);
}
