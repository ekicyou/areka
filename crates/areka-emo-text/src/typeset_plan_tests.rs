use super::*;
use crate::look::StyleId;
use crate::state::test_support::{font, text};
use crate::state::{CursorCoord, TextLayerState};

fn glyphs(s: &str) -> Vec<TextItem> {
    areka_sakura::cluster::clusters(s)
        .map(TextItem::glyph)
        .collect()
}

fn newline() -> TextItem {
    TextItem::LineBreak { ratio: 1.0 }
}

fn cursor() -> TextItem {
    TextItem::CursorMove {
        x: CursorCoord::Omitted,
        y: CursorCoord::Omitted,
    }
}

/// 切った字の残り `rest` を持つつなぎ目。装飾の番号は字ごとに変える。
fn seam(rest: &str) -> TextItem {
    TextItem::Seam {
        tail: areka_sakura::cluster::clusters(rest)
            .zip(0..)
            .map(|(c, id)| (c.into(), StyleId(id)))
            .collect(),
    }
}

fn joined(parts: &[&[TextItem]]) -> Vec<TextItem> {
    parts.concat()
}

fn plan_of(
    items: &[TextItem],
    line_break: LineBreakRule,
    hanging: HangingPunctuation,
) -> TypesetPlan {
    typeset_plan(
        items,
        TypesetRule {
            wrap: WrapMode::CharByChar,
            typesetting: Typesetting {
                line_break,
                hanging,
            },
        },
    )
}

/// `normal`・ぶら下げありの計画。
fn normal(items: &[TextItem]) -> TypesetPlan {
    plan_of(items, LineBreakRule::Normal, HangingPunctuation::AllowEnd)
}

fn unit(start: usize, body: usize) -> Unit {
    Unit {
        start,
        body,
        hang: false,
        run: false,
    }
}

fn hung(start: usize, body: usize) -> Unit {
    Unit {
        hang: true,
        ..unit(start, body)
    }
}

fn run(start: usize, body: usize) -> Unit {
    Unit {
        run: true,
        ..unit(start, body)
    }
}

fn hanging_serials(plan: &TypesetPlan, len: usize) -> Vec<usize> {
    (0..len).filter(|&n| plan.may_hang(n)).collect()
}

#[test]
fn units_split_at_breaks_and_leave_out_trailing_spaces() {
    let plan = normal(&glyphs("今日は  well-known な"));
    assert_eq!(
        plan.units,
        [
            unit(0, 1),
            unit(1, 1),
            unit(2, 1),
            run(5, 5),
            run(10, 5),
            unit(16, 1)
        ]
    );
    assert!(plan.drop_spaces);
}

#[test]
fn letters_stuck_to_a_closing_bracket_make_one_run() {
    assert_eq!(normal(&glyphs("あ0123」い")).units[1], run(1, 5));
}

#[test]
fn the_strength_of_the_rule_changes_the_units() {
    let items = glyphs("コー〜");
    let units = |rule| plan_of(&items, rule, HangingPunctuation::None).units;
    assert_eq!(
        units(LineBreakRule::Loose),
        [unit(0, 1), unit(1, 1), unit(2, 1)]
    );
    assert_eq!(units(LineBreakRule::Normal), [unit(0, 2), unit(2, 1)]);
    assert_eq!(units(LineBreakRule::Strict), [unit(0, 3)]);
}

#[test]
fn spaces_without_a_glyph_before_them_make_an_empty_unit() {
    for head in [None, Some(newline()), Some(cursor()), Some(seam(""))] {
        let items = joined(&[head.as_slice(), &glyphs("  あ")]);
        assert_eq!(normal(&items).units, [unit(0, 0), unit(2, 1)], "{head:?}");
    }
    assert_eq!(normal(&glyphs(" ")).units, [unit(0, 0)]);
}

#[test]
fn an_ideographic_space_is_an_ordinary_glyph() {
    assert_eq!(
        normal(&glyphs("あ\u{3000}")).units,
        [unit(0, 1), unit(1, 1)]
    );
}

#[test]
fn only_a_mark_at_the_end_of_a_unit_may_hang() {
    let plan = normal(&glyphs("あい。うえ、 お"));
    assert_eq!(
        plan.units,
        [unit(0, 1), hung(1, 2), unit(3, 1), hung(4, 2), unit(7, 1)]
    );
    assert_eq!(hanging_serials(&plan, 9), [2, 5]);

    assert_eq!(normal(&glyphs("い。」う")).units, [unit(0, 3), unit(3, 1)]);
    assert_eq!(normal(&glyphs("い。。")).units, [hung(0, 3)]);
    let off = plan_of(
        &glyphs("い。"),
        LineBreakRule::Normal,
        HangingPunctuation::None,
    );
    assert_eq!(off.units, [unit(0, 2)]);
}

#[test]
fn line_breaks_cursors_and_seams_always_separate_units() {
    for between in [newline(), cursor(), seam("")] {
        let at = |a: &str, b: &str| {
            normal(&joined(&[
                &glyphs(a),
                std::slice::from_ref(&between),
                &glyphs(b),
            ]))
            .units
        };
        assert_eq!(at("あ", "。い"), [unit(0, 1), hung(1, 1), unit(2, 1)]);
        assert_eq!(at("「", "あ"), [unit(0, 1), unit(1, 1)]);
        assert_eq!(at("12", "34"), [run(0, 2), run(2, 2)]);
    }
}

#[test]
fn glyphs_cut_at_a_seam_decide_whether_the_unit_may_hang() {
    for (rest, last) in [
        ("", unit(1, 1)),
        ("。", hung(1, 2)),
        ("。だよ", hung(1, 2)),
        ("。 だ", hung(1, 2)),
        ("。」", unit(1, 3)),
        ("だ。", unit(1, 1)),
    ] {
        let plan = normal(&joined(&[&glyphs("あい"), &[seam(rest)], &glyphs("えお")]));
        assert_eq!(
            plan.units,
            [unit(0, 1), last, unit(2, 1), unit(3, 1)],
            "{rest}"
        );
        assert_eq!(hanging_serials(&plan, 5), [0; 0], "{rest}");
    }
}

#[test]
fn a_mark_shown_before_the_seam_keeps_its_answer() {
    let hanging = |rest| {
        let items = joined(&[&glyphs("あ。"), &[seam(rest)], &glyphs("。え")]);
        hanging_serials(&normal(&items), 4)
    };
    assert_eq!(hanging("い"), [1, 2]);
    assert_eq!(hanging("」"), [2]);
}

/// どこで切っても、残った字で始まる単位は切る前と同じ。通し番号は後ろの字へ続く。
#[test]
fn cutting_a_talk_does_not_change_the_units_that_remain() {
    let sentence = "彼は well-known な「本」。」と、12,345円… ‥‥（笑） 「 あ 」don’t";
    let clusters: Vec<&str> = areka_sakura::cluster::clusters(sentence).collect();
    for rule in [
        LineBreakRule::Anywhere,
        LineBreakRule::Loose,
        LineBreakRule::Normal,
        LineBreakRule::Strict,
    ] {
        let whole = plan_of(&glyphs(sentence), rule, HangingPunctuation::AllowEnd).units;
        for cut in 1..=clusters.len() {
            let items = joined(&[
                &glyphs(&clusters[..cut].concat()),
                &[seam(&clusters[cut..].concat())],
                &glyphs("え"),
                &[seam("。だ")],
                &glyphs("お"),
            ]);
            let mut expected: Vec<Unit> = whole.iter().copied().filter(|u| u.start < cut).collect();
            expected.push(match rule {
                LineBreakRule::Anywhere => unit(cut, 1),
                _ => hung(cut, 2),
            });
            expected.push(unit(cut + 1, 1));
            let got = plan_of(&items, rule, HangingPunctuation::AllowEnd).units;
            assert_eq!(got, expected, "{rule:?} {cut}");
        }
    }
}

#[test]
fn anywhere_breaks_between_all_glyphs_and_keeps_spaces() {
    let plan = plan_of(
        &glyphs("あ。」 1"),
        LineBreakRule::Anywhere,
        HangingPunctuation::AllowEnd,
    );
    assert_eq!(
        plan.units,
        [unit(0, 1), hung(1, 1), unit(2, 1), unit(3, 1), run(4, 1)]
    );
    assert_eq!(hanging_serials(&plan, 5), [1]);
    assert!(!plan.drop_spaces);
}

#[test]
fn a_change_of_decoration_does_not_change_the_units() {
    let items_of = |decorated: bool| {
        let mut state = TextLayerState::default();
        for piece in ["「", "1", "2", "あ", "。"] {
            if decorated {
                let bold = if piece == "1" || piece == "あ" {
                    "1"
                } else {
                    "0"
                };
                state.apply_cue(&font("0", &["bold", bold]));
            }
            state.apply_cue(&text("0", piece));
        }
        let actor = state.actor_state(&"0".into()).expect("字がある");
        (actor.items().to_vec(), actor.glyph_styles().to_vec())
    };
    let (plain, _) = items_of(false);
    let (decorated, styles) = items_of(true);
    assert_ne!(styles[1], styles[2], "対照: 字の間で装飾が変わる");
    assert_eq!(normal(&decorated), normal(&plain));
    assert_eq!(normal(&decorated).units, [run(0, 3), hung(3, 2)]);
}

#[test]
fn units_are_found_only_by_their_first_glyph() {
    let plan = normal(&glyphs("あ12い"));
    let found: Vec<Option<Unit>> = (0..5).map(|n| plan.unit_at(n)).collect();
    assert_eq!(
        found,
        [
            Some(unit(0, 1)),
            Some(run(1, 2)),
            None,
            Some(unit(3, 1)),
            None
        ]
    );
    assert_eq!(plan.phrase_at(0), None);
}

#[test]
fn no_glyphs_make_no_units() {
    for items in [vec![], vec![newline(), cursor(), newline()]] {
        assert_eq!(normal(&items).units, []);
    }
}
