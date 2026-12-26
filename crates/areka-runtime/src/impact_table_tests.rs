//! 段の表の行の数・重なり・引き方のテスト。

use super::*;
use areka_parsers::sakura::parse_noted;

/// 台本の先頭の命令の段。
fn first_impact(script: &str) -> Option<Impact> {
    impact_of(&parse_noted(script)[0])
}

/// 2 つの行の両方に当たる綴りが在るか。
fn overlaps(a: TagForm, b: TagForm) -> bool {
    let (
        TagForm::Command {
            name: name_a,
            first: first_a,
            second: second_a,
        },
        TagForm::Command {
            name: name_b,
            first: first_b,
            second: second_b,
        },
    ) = (a, b)
    else {
        return a == b;
    };
    let firsts = match (first_a, first_b) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    };
    let seconds = match (second_a, second_b) {
        (Second::Any, _) | (_, Second::Any) => true,
        (Second::Is(word), Second::Written) | (Second::Written, Second::Is(word)) => {
            !word.is_empty()
        }
        (Second::Is(word), Second::Omitted) | (Second::Omitted, Second::Is(word)) => {
            word.is_empty()
        }
        (a, b) => a == b,
    };
    name_a == name_b && firsts && seconds
}

#[test]
fn each_tier_has_the_expected_number_of_rows() {
    let count = |impact| IMPACT_ROWS.iter().filter(|r| r.impact == impact).count();
    assert_eq!(
        (
            count(Impact::High),
            count(Impact::Medium),
            count(Impact::Low)
        ),
        (41, 16, 201)
    );
}

#[test]
fn no_two_rows_match_the_same_spelling() {
    let mut pairs = Vec::new();
    for (i, a) in IMPACT_ROWS.iter().enumerate() {
        for b in &IMPACT_ROWS[i + 1..] {
            if overlaps(a.form, b.form) {
                pairs.push((a.form, b.form));
            }
        }
    }
    assert!(pairs.is_empty(), "同じ綴りに 2 行が当たる: {pairs:?}");
}

#[test]
fn the_overlap_check_sees_wider_and_repeated_rows() {
    let nar = |second| bang_second("execute", "createnar", second);
    assert!(overlaps(tag("j"), tag("j")));
    assert!(overlaps(bang("open"), bang_arg("open", "file")));
    assert!(overlaps(nar(Second::Any), nar(Second::Omitted)));
    assert!(overlaps(nar(Second::Is("a")), nar(Second::Written)));
    assert!(!overlaps(nar(Second::Written), nar(Second::Omitted)));
    assert!(!overlaps(nar(Second::Is("a")), nar(Second::Is("b"))));
    assert!(!overlaps(tag("*"), bang("*")));
}

#[test]
fn a_carrier_name_with_a_backslash_uses_the_tag_row() {
    assert_eq!(impact_of_command("\\j", &["http://a/"]), Some(Impact::High));
    assert_eq!(impact_of_command("\\v", &[]), Some(Impact::Low));
    assert_eq!(impact_of_command("j", &["http://a/"]), None);
}

#[test]
fn spellings_outside_the_table_have_no_tier() {
    for script in [
        r"\![nosuch]",
        r"\![open]",
        r"\y",
        r"\![Open,file]",
        r"\![open,File]",
        r"\![reload,nosuch]",
        r"\![execute,dropdefault]",
        r"\![execute,dropdefault,nosuch]",
        r"\![open,file",
        r"\![areka.prop.set,a,b]",
        r"\![\j,http://a/]",
    ] {
        assert_eq!(first_impact(script), None, "{script}");
    }
}

#[test]
fn the_second_argument_splits_the_tier() {
    for (script, impact) in [
        (r"\![execute,createnar]", Impact::Medium),
        (r"\![execute,createnar,]", Impact::Medium),
        (r"\![execute,createnar,C:\a.nar]", Impact::High),
        (r"\![execute,createupdatedata]", Impact::Medium),
        (r"\![execute,createupdatedata,C:\a]", Impact::High),
        (r"\![execute,dropdefault,url,http://a/]", Impact::Medium),
        (r"\![execute,dropdefault,file,a.png]", Impact::Low),
    ] {
        assert_eq!(first_impact(script), Some(impact), "{script}");
    }
}

#[test]
fn tags_read_in_different_ways_reach_their_rows() {
    for (script, impact) in [
        (r"\j[http://a/]", Impact::High),
        (r"\6", Impact::High),
        (r"\m[umsg,1,2]", Impact::High),
        (r"\![open,file,a.txt]", Impact::High),
        (r"\![update]", Impact::Medium),
        (r"\i[1]", Impact::Low),
        (r"\+", Impact::Low),
        (r"%*", Impact::Low),
        (r"%username", Impact::Low),
        (r"\_u[0]", Impact::Low),
        ("こんにちは", Impact::Low),
    ] {
        assert_eq!(first_impact(script), Some(impact), "{script}");
    }
}

#[test]
fn tiers_are_ordered_and_named() {
    assert!(Impact::Low < Impact::Medium && Impact::Medium < Impact::High);
    assert_eq!(
        [Impact::Low, Impact::Medium, Impact::High].map(Impact::as_str),
        ["low", "medium", "high"]
    );
}
