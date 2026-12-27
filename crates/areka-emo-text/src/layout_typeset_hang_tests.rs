//! 行末の句読点のぶら下げ（`WrapPlan::Typeset`）の檻。禁則・空白・文節との組み合わせを扱う。
//!
//! 共通の前提は `layout_typeset_tests.rs` と同じ（全角の送り幅 10・半角 5。幅は全角を 1 と数える）。

use super::test_support::{cursor_px, inline_positions};
use super::typeset_tests::{
    CHAR, MARKS, MODES, PHRASE, assert_lines_at, compare_random_talks, compare_with_plain_plans,
    layout, region, talk, texts,
};
use crate::look::StyleId;
use crate::state::TextItem;
use crate::typeset_plan::TypesetRule;
use crate::wrap::LineBreakRule::{Anywhere, Loose, Normal, Strict};
use crate::wrap::{HangingPunctuation, LineBreakRule, Typesetting, WrapMode};
use crate::writing::WritingMode;

fn hang(wrap: WrapMode, line_break: LineBreakRule) -> TypesetRule {
    TypesetRule {
        wrap,
        typesetting: Typesetting {
            line_break,
            hanging: HangingPunctuation::AllowEnd,
        },
    }
}

/// `(台詞, 折り返し基準, 絶対上限, 禁則, 行)` の列を確かめる。
type Case<'a> = (&'a str, f32, f32, LineBreakRule, &'a [&'a str]);

fn assert_cases(wrap: WrapMode, cases: &[Case]) {
    for &(s, soft, hard, line_break, expected) in cases {
        assert_lines_at(s, (soft, hard), hang(wrap, line_break), expected);
    }
}

#[test]
fn a_mark_hangs_only_up_to_the_hard_limit() {
    assert_cases(
        CHAR,
        &[
            ("あい。うえ", 2.0, 3.0, Normal, &["あい。", "うえ"]),
            ("あい。うえ", 2.0, 2.5, Normal, &["あ", "い。", "うえ"]),
            ("あい。うえ", 2.0, 3.0, Anywhere, &["あい。", "うえ"]),
            ("あい。うえ", 2.0, 2.5, Anywhere, &["あい", "。う", "え"]),
            ("あい,うえ", 2.0, 2.5, Normal, &["あい,", "うえ"]),
            // 基準の内側の句読点は普通に置き、次の字も同じ行に続く。
            ("あ。いう", 3.0, 4.0, Normal, &["あ。い", "う"]),
            ("あい。う", 3.0, 4.0, Normal, &["あい。", "う"]),
        ],
    );
}

#[test]
fn a_mark_followed_by_a_glyph_it_cannot_leave_does_not_hang() {
    assert_cases(
        CHAR,
        &[
            (
                "あい。」うえ",
                2.0,
                3.0,
                Normal,
                &["あ", "い。", "」う", "え"],
            ),
            (
                "あい。」うえ",
                2.0,
                3.0,
                Anywhere,
                &["あい。", "」う", "え"],
            ),
            ("ああい。」う", 3.0, 4.0, Normal, &["ああ", "い。」", "う"]),
        ],
    );
}

#[test]
fn spaces_after_a_hung_mark_are_not_shown() {
    assert_cases(
        CHAR,
        &[
            ("あい。 うえ", 2.0, 3.0, Normal, &["あい。", "うえ"]),
            ("あい。  うえ", 2.0, 4.0, Normal, &["あい。", "うえ"]),
            ("あい。 うえ", 2.0, 3.0, Anywhere, &["あい。", " う", "え"]),
        ],
    );
}

#[test]
fn only_one_mark_hangs_per_line() {
    assert_cases(
        CHAR,
        &[
            (
                "あい。。うえ",
                2.0,
                3.0,
                Anywhere,
                &["あい。", "。う", "え"],
            ),
            (
                "あい。。うえ",
                2.0,
                5.0,
                Anywhere,
                &["あい。", "。う", "え"],
            ),
            ("あい。。うえ", 2.0, 5.0, Normal, &["あ", "い。。", "うえ"]),
        ],
    );
}

#[test]
fn a_unit_that_fits_a_line_by_hanging_moves_whole() {
    assert_cases(
        CHAR,
        &[
            ("あ0123,い", 2.0, 2.5, Normal, &["あ", "0123,", "い"]),
            ("あ0123,い", 2.0, 2.0, Normal, &["あ01", "23,", "い"]),
        ],
    );
}

#[test]
fn the_last_mark_of_a_split_unit_hangs() {
    for wrap in [CHAR, PHRASE] {
        assert_cases(
            wrap,
            &[
                (
                    "あ。。。。。。い",
                    3.0,
                    4.0,
                    Normal,
                    &["あ。。", "。。。。", "い"],
                ),
                (
                    "あ。。。。。。い",
                    3.0,
                    3.5,
                    Normal,
                    &["あ。。", "。。。", "。い"],
                ),
                (
                    "0123456789,い",
                    2.5,
                    3.0,
                    Normal,
                    &["01234", "56789,", "い"],
                ),
                // 行頭の 1 字だけで基準を超えた行には、さらにぶら下げない。
                ("あ。", 0.5, 3.0, Normal, &["あ", "。"]),
            ],
        );
    }
}

#[test]
fn the_last_mark_of_a_phrase_hangs() {
    let s = "今日はいい天気です。明日も";
    let two = "今日はいい天気です。。明日も";
    assert_cases(
        PHRASE,
        &[
            (s, 9.0, 10.0, Normal, &["今日はいい天気です。", "明日も"]),
            (s, 9.0, 9.5, Normal, &["今日はいい", "天気です。明日も"]),
            (s, 9.0, 10.0, Anywhere, &["今日はいい天気です。", "明日も"]),
            (
                two,
                9.0,
                11.0,
                Normal,
                &["今日はいい", "天気です。。明日も"],
            ),
            (
                s,
                4.0,
                5.0,
                Normal,
                &["今日は", "いい", "天気です。", "明日も"],
            ),
        ],
    );
}

#[test]
fn nothing_hangs_when_the_wrap_basis_is_not_inside_the_hard_limit() {
    for wrap in [CHAR, PHRASE] {
        assert_cases(
            wrap,
            &[
                ("あい。うえ", 2.0, 2.0, Normal, &["あ", "い。", "うえ"]),
                ("あい。うえ", 3.0, 2.0, Normal, &["あ", "い。", "うえ"]),
                ("あい。うえ", 20.0, 2.0, Normal, &["あ", "い。", "うえ"]),
            ],
        );
    }
}

#[test]
fn every_listed_mark_hangs_and_other_glyphs_do_not() {
    assert_eq!(MARKS.chars().count(), 13);
    let first_line = |c: char, line_break| {
        let items = talk(&format!("あい{c}うえ"));
        MODES.map(|mode| {
            let lines = layout(
                &items,
                5,
                &region(mode, 20, 30),
                mode,
                10.0,
                hang(CHAR, line_break),
            );
            texts(&lines).swap_remove(0)
        })
    };
    for line_break in [Anywhere, Loose, Normal, Strict] {
        for c in MARKS.chars() {
            let expected = format!("あい{c}");
            assert!(
                first_line(c, line_break).iter().all(|l| *l == expected),
                "{c:?} {line_break:?}"
            );
        }
        for c in "」）？！‥ー・：︐ぁう".chars() {
            assert!(
                first_line(c, line_break).iter().all(|l| !l.contains(c)),
                "{c:?} {line_break:?}"
            );
        }
    }
}

#[test]
fn a_mark_hangs_on_a_line_that_starts_at_a_cursor_move() {
    for mode in MODES {
        let to = match mode {
            WritingMode::HorizontalTb => cursor_px(20.0, 50.0),
            WritingMode::VerticalRl | WritingMode::VerticalLr => cursor_px(50.0, 20.0),
        };
        for wrap in [CHAR, PHRASE] {
            let items = [talk("あ"), vec![to.clone()], talk("い。う")].concat();
            let lines = layout(
                &items,
                4,
                &region(mode, 30, 40),
                mode,
                10.0,
                hang(wrap, Normal),
            );
            assert_eq!(texts(&lines), ["あ", "い。", "う"], "{mode:?} {wrap:?}");
            assert_eq!(inline_positions(&lines[1]), [20.0, 30.0], "{mode:?}");
        }
    }
}

#[test]
fn a_unit_cut_at_a_seam_is_measured_with_its_unshown_marks() {
    let seam = |rest: &str| TextItem::Seam {
        tail: rest
            .chars()
            .map(|c| (c.to_string().into(), StyleId::DEFAULT))
            .collect(),
    };
    for mode in MODES {
        for (rest, hard, expected) in [
            ("。", 30, ["あい", "う"]),
            ("。", 25, ["あ", "いう"]),
            ("。。", 50, ["あ", "いう"]),
        ] {
            let items = [talk("あい"), vec![seam(rest)], talk("う")].concat();
            let lines = layout(
                &items,
                3,
                &region(mode, 20, hard),
                mode,
                10.0,
                hang(CHAR, Normal),
            );
            assert_eq!(texts(&lines), expected, "{rest} 上限 {hard} {mode:?}");
        }
    }
}

#[test]
fn random_talks_match_going_back_to_the_last_break_with_hanging() {
    let hung = compare_random_talks(
        HangingPunctuation::AllowEnd,
        &[
            |limit| (limit, limit + 5),
            |limit| (limit, limit + 10),
            |limit| (limit, 200),
            |limit| (200, limit),
        ],
    );
    assert!(hung > 500, "ぶら下げで行が変わった台詞が少ない: {hung}");
}

#[test]
fn anywhere_matches_the_plain_plans_when_no_mark_can_hang() {
    compare_with_plain_plans(
        HangingPunctuation::AllowEnd,
        &[
            |limit| (limit, limit),
            |limit| (200, limit),
            // 半角の句読点の送り幅 5 に足りない。
            |limit| (limit, limit + 4),
        ],
    );
}
