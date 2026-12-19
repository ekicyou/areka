//! animation の option の行の読みの檻。

use super::animation_options::{
    AnimationOptionFault, AnimationOptions, Exclusive, read_option_line,
};
use super::lexer::{Token, lex};
use super::model::SourceLine;

fn source(text: &str) -> SourceLine {
    SourceLine {
        heading: "surface0".to_string(),
        text: text.to_string(),
    }
}

fn read(text: &str) -> (AnimationOptions, Vec<AnimationOptionFault>) {
    let [Token::TopLevel(fields)] = &lex(text)[..] else {
        panic!("one line expected: {text}");
    };
    let line = read_option_line(fields, source(text));
    (line.options, line.faults)
}

fn exclusive(targets: Option<&[u32]>) -> Option<Exclusive> {
    Some(Exclusive {
        targets: targets.map(Box::from),
        line: source(""),
    })
}

fn options(exclusive: Option<Exclusive>, background: bool, shared_index: bool) -> AnimationOptions {
    AnimationOptions {
        exclusive,
        background,
        shared_index,
    }
}

fn unknown(word: &str) -> AnimationOptionFault {
    AnimationOptionFault::UnknownWord(word.into())
}

fn unreadable(element: &str) -> AnimationOptionFault {
    AnimationOptionFault::UnreadableTarget(element.into())
}

#[test]
fn each_word_alone() {
    assert_eq!(
        read("animation0.option,exclusive"),
        (options(exclusive(None), false, false), vec![])
    );
    assert_eq!(
        read("animation0.option,background"),
        (options(None, true, false), vec![])
    );
    assert_eq!(
        read("animation0.option,shared-index"),
        (options(None, false, true), vec![])
    );
}

#[test]
fn words_joined_by_plus_in_any_order() {
    let all = (options(exclusive(None), true, true), vec![]);
    assert_eq!(
        read("animation0.option,exclusive+background+shared-index"),
        all
    );
    assert_eq!(
        read("animation0.option,shared-index+background+exclusive"),
        all
    );
    assert_eq!(
        read("animation0.option,background+exclusive"),
        (options(exclusive(None), true, false), vec![])
    );
}

#[test]
fn repeated_word_counts_once() {
    assert_eq!(
        read("animation0.option,exclusive+exclusive"),
        (options(exclusive(None), false, false), vec![])
    );
    assert_eq!(
        read("animation0.option,background+shared-index+background"),
        (options(None, true, true), vec![])
    );
}

#[test]
fn list_in_parentheses() {
    assert_eq!(
        read("animation0.option,exclusive,(1,3,5)"),
        (options(exclusive(Some(&[1, 3, 5])), false, false), vec![])
    );
}

#[test]
fn list_in_brackets() {
    assert_eq!(
        read("animation0.option,exclusive,[1,3]"),
        (options(exclusive(Some(&[1, 3])), false, false), vec![])
    );
}

#[test]
fn list_split_by_dot() {
    assert_eq!(
        read("animation0.option,exclusive,1.3"),
        (options(exclusive(Some(&[1, 3])), false, false), vec![])
    );
}

#[test]
fn list_without_brackets() {
    assert_eq!(
        read("animation0.option,exclusive,30"),
        (options(exclusive(Some(&[30])), false, false), vec![])
    );
}

#[test]
fn list_belongs_to_exclusive_only() {
    assert_eq!(
        read("animation0.option,exclusive+background,(1,3)"),
        (options(exclusive(Some(&[1, 3])), true, false), vec![])
    );
}

#[test]
fn legacy_key_reads_the_same_value() {
    assert_eq!(
        read("0option,exclusive+background,(1,3)"),
        read("animation0.option,exclusive+background,(1,3)")
    );
}

#[test]
fn equality_ignores_the_source_line() {
    let a = Exclusive {
        targets: Some(Box::from(&[1u32, 3][..])),
        line: source("0option,exclusive,(1,3)"),
    };
    let b = Exclusive {
        targets: Some(Box::from(&[1u32, 3][..])),
        line: source("animation0.option,exclusive,(1,3)"),
    };
    assert_eq!(a, b);
    let c = Exclusive {
        targets: None,
        line: b.line.clone(),
    };
    assert_ne!(b, c);
}

#[test]
fn word_case_must_match() {
    assert_eq!(
        read("animation0.option,Exclusive"),
        (AnimationOptions::default(), vec![unknown("Exclusive")])
    );
}

#[test]
fn unknown_word_is_dropped_and_known_words_work() {
    assert_eq!(
        read("animation0.option,exclusiv"),
        (AnimationOptions::default(), vec![unknown("exclusiv")])
    );
    assert_eq!(
        read("animation0.option,exclusiv+background"),
        (options(None, true, false), vec![unknown("exclusiv")])
    );
}

#[test]
fn empty_word_field() {
    assert_eq!(
        read("animation0.option,"),
        (
            AnimationOptions::default(),
            vec![AnimationOptionFault::EmptyWord]
        )
    );
    assert_eq!(
        read("animation0.option"),
        (
            AnimationOptions::default(),
            vec![AnimationOptionFault::EmptyWord]
        )
    );
}

#[test]
fn empty_word_after_plus() {
    assert_eq!(
        read("animation0.option,exclusive+"),
        (
            options(exclusive(None), false, false),
            vec![AnimationOptionFault::EmptyWord]
        )
    );
}

#[test]
fn unclosed_list_drops_exclusive_only() {
    assert_eq!(
        read("animation0.option,exclusive+background,(1,3"),
        (
            options(None, true, false),
            vec![AnimationOptionFault::UnclosedList]
        )
    );
    assert_eq!(
        read("animation0.option,exclusive,[1"),
        (
            AnimationOptions::default(),
            vec![AnimationOptionFault::UnclosedList]
        )
    );
}

#[test]
fn empty_list_drops_exclusive() {
    assert_eq!(
        read("animation0.option,exclusive,()"),
        (
            AnimationOptions::default(),
            vec![AnimationOptionFault::EmptyList]
        )
    );
}

#[test]
fn unreadable_element_is_skipped() {
    assert_eq!(
        read("animation0.option,exclusive,(1,まばたき,3)"),
        (
            options(exclusive(Some(&[1, 3])), false, false),
            vec![unreadable("まばたき")]
        )
    );
}

#[test]
fn empty_element_inside_the_list_is_unreadable() {
    assert_eq!(
        read("animation0.option,exclusive,(1,,3)"),
        (
            options(exclusive(Some(&[1, 3])), false, false),
            vec![unreadable("")]
        )
    );
}

#[test]
fn trailing_separator_is_an_unreadable_element() {
    assert_eq!(
        read("animation0.option,exclusive,(1,3,)"),
        (
            options(exclusive(Some(&[1, 3])), false, false),
            vec![unreadable("")]
        )
    );
}

#[test]
fn blank_list_is_only_empty() {
    for line in [
        "animation0.option,exclusive,[]",
        "animation0.option,exclusive,( )",
    ] {
        assert_eq!(
            read(line),
            (
                AnimationOptions::default(),
                vec![AnimationOptionFault::EmptyList]
            ),
            "{line}"
        );
    }
}

#[test]
fn only_separators_are_unreadable_and_empty() {
    assert_eq!(
        read("animation0.option,exclusive,(,)"),
        (
            AnimationOptions::default(),
            vec![
                unreadable(""),
                unreadable(""),
                AnimationOptionFault::EmptyList
            ]
        )
    );
}

#[test]
fn no_readable_element_drops_exclusive() {
    assert_eq!(
        read("animation0.option,exclusive,(まばたき)"),
        (
            AnimationOptions::default(),
            vec![unreadable("まばたき"), AnimationOptionFault::EmptyList]
        )
    );
}

#[test]
fn list_without_exclusive() {
    assert_eq!(
        read("animation0.option,background,(1,3)"),
        (
            options(None, true, false),
            vec![AnimationOptionFault::ListWithoutExclusive]
        )
    );
}

#[test]
fn fields_after_the_list() {
    assert_eq!(
        read("animation0.option,exclusive,(1,3),5"),
        (
            options(exclusive(Some(&[1, 3])), false, false),
            vec![AnimationOptionFault::ExtraFields]
        )
    );
    assert_eq!(
        read("animation0.option,exclusive,1,3"),
        (
            options(exclusive(Some(&[1])), false, false),
            vec![AnimationOptionFault::ExtraFields]
        )
    );
}
