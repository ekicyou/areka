//! interval の `hover` の語の読みの檻。

use crate::shell::{
    CollisionName, CombinationFault, HoverInterval, Interval, RefusedCombination, parse,
};

fn read(rest: &str) -> Interval {
    let shell = parse(&format!("surface0\n{{\nanimation0.interval,{rest}\n}}\n"));
    shell.surfaces[0].animations[0].interval.clone()
}

fn hover(name: &str, once: bool) -> Interval {
    Interval::Hover(Box::new(HoverInterval {
        region: CollisionName::new(name.to_string()),
        once,
    }))
}

fn refused(spelling: &str, fault: CombinationFault) -> Interval {
    Interval::RefusedCombination(Box::new(RefusedCombination {
        spelling: spelling.to_string(),
        fault,
    }))
}

#[test]
fn hover_reads_loop_and_once_forms_keeping_the_name_as_written() {
    for (spelling, expected) in [
        ("hover,閉じる", hover("閉じる", false)),
        ("hover,Head", hover("Head", false)),
        ("hover+runonce,頭", hover("頭", true)),
        ("runonce+hover,頭", hover("頭", true)),
    ] {
        assert_eq!(read(spelling), expected, "{spelling}");
    }
}

#[test]
fn hover_without_one_name_is_refused_with_its_reason() {
    use CombinationFault::*;
    for (spelling, fault) in [
        ("hover", HoverWithoutName),
        ("hover,", HoverWithoutName),
        ("hover+runonce", HoverWithoutName),
        ("hover,頭,胸", HoverExtraField),
        ("runonce+hover,頭,胸", HoverExtraField),
        ("bind+hover,閉じる", HoverWithOther),
        ("hover+always,頭", HoverWithOther),
        ("hover+random,5", HoverWithOther),
    ] {
        assert_eq!(read(spelling), refused(spelling, fault), "{spelling}");
    }
}

#[test]
fn earlier_faults_still_win_over_hover_faults() {
    assert_eq!(
        read("hover+hover,頭"),
        refused("hover+hover,頭", CombinationFault::DuplicateWord)
    );
    assert_eq!(
        read("hover+never,頭"),
        refused("hover+never,頭", CombinationFault::UnknownWord)
    );
}

#[test]
fn capitalised_hover_stays_an_unknown_word() {
    assert_eq!(read("Hover,頭"), Interval::Other("Hover".into()));
}

#[test]
fn hover_is_none_of_the_kinds() {
    for spelling in ["hover,頭", "hover+runonce,頭"] {
        let interval = read(spelling);
        assert!(interval.hover().is_some(), "{spelling}");
        assert_eq!(
            (
                interval.needs_bind(),
                interval.is_always(),
                interval.is_bind_lottery()
            ),
            (false, false, false),
            "{spelling}"
        );
    }
    assert!(read("bind").hover().is_none());
}

#[test]
fn every_place_reads_hover_the_same() {
    for spelling in [
        "hover,閉じる",
        "runonce+hover,頭",
        "hover,頭,胸",
        "bind+hover,閉じる",
    ] {
        let expected = read(spelling);
        let append = parse(&format!(
            "surface.append0\n{{\nanimation0.interval,{spelling}\n}}\n"
        ));
        assert_eq!(
            append.appends[0].animations[0].interval, expected,
            "append: {spelling}"
        );
        let legacy = parse(&format!("surface0\n{{\n0interval,{spelling}\n}}\n"));
        assert_eq!(
            legacy.surfaces[0].animations[0].interval, expected,
            "legacy: {spelling}"
        );
    }
}
