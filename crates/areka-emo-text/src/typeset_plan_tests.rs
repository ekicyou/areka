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

/// 文節で折り返す計画（ぶら下げあり）。
fn phrased(items: &[TextItem], line_break: LineBreakRule) -> TypesetPlan {
    typeset_plan(
        items,
        TypesetRule {
            wrap: WrapMode::BudouxWordWrap,
            typesetting: Typesetting {
                line_break,
                hanging: HangingPunctuation::AllowEnd,
            },
        },
    )
}

/// 台詞の、`starts` の字の手前（先頭を除く）へ `|` を入れる。
fn marked(text: &str, starts: impl Iterator<Item = usize>) -> String {
    let starts: Vec<usize> = starts.collect();
    let mut out = String::new();
    for (n, cluster) in areka_sakura::cluster::clusters(text).enumerate() {
        if n > 0 && starts.contains(&n) {
            out.push('|');
        }
        out.push_str(cluster);
    }
    out
}

/// BudouX の元の境と、移した後の文節の境。
fn before_and_after(text: &str, rule: LineBreakRule) -> (String, String) {
    let items = glyphs(text);
    let raw = crate::segment::segment_plan(&items);
    let plan = phrased(&items, rule);
    (
        marked(text, raw.segments().iter().map(|s| s.start)),
        marked(text, plan.phrases.iter().map(|p| p.start)),
    )
}

fn assert_moved(rule: LineBreakRule, before: &str, after: &str) {
    let text = before.replace('|', "");
    assert_eq!(
        before_and_after(&text, rule),
        (before.to_owned(), after.to_owned()),
        "{rule:?}"
    );
}

#[test]
fn phrase_boundaries_move_to_the_nearest_break() {
    for (before, after) in [
        ("イイジャン！|‥‥ええと、", "イイジャン！‥‥|ええと、"),
        (
            "今日は| well-known な|「本」です。",
            "今日は |well-known な|「本」です。",
        ),
        ("「|「え？」」と、|（笑）", "「「え？」」と、|（笑）"),
        ("5‰と|10％と|℃", "5‰と|10％と℃"),
        ("人々が|ヽ(´ー｀)ノと", "人々がヽ|(´ー｀)ノと"),
        ("今日は|‥‥|「", "今日は‥‥|「"),
        ("人々が|￥|「", "人々が|￥「"),
        // 向きは、間の空白を飛ばして前の始め括弧で決まる。
        ("今日は|「  |今日は|いい", "今日は|「  今日は|いい"),
        // 前の境は後ろへ、後ろの境は手前へ移り、前後が入れ替わる。
        ("今日は|\"（|「今日は", "今日|は\"（「今|日は"),
    ] {
        assert_moved(LineBreakRule::Normal, before, after);
    }
    // `loose` は通貨の後ろで分けてよいので、すでに切れ目にある境は動かない。
    assert_moved(LineBreakRule::Loose, "人々が|￥|「", "人々が|￥|「");
}

#[test]
fn phrases_are_measured_like_units() {
    let phrases = |text| phrased(&glyphs(text), LineBreakRule::Normal).phrases;
    assert_eq!(
        phrases("今日は well-known な「本」です。"),
        [unit(0, 3), run(4, 12), hung(16, 6)]
    );
    assert_eq!(phrases("イイジャン！‥‥ええと、"), [unit(0, 8), hung(8, 4)]);
}

#[test]
fn a_pair_of_leaders_never_holds_a_phrase_boundary() {
    let text = "イイジャン！‥‥ええと、";
    assert_moved(
        LineBreakRule::Loose,
        "イイジャン！|‥‥ええと、",
        "イイジャン！‥‥|ええと、",
    );
    let plan = phrased(&glyphs(text), LineBreakRule::Loose);
    assert!(plan.unit_at(7).is_some(), "単位は `‥` の間で分けてよい");
    assert_eq!(plan.phrase_at(7), None);
}

#[test]
fn spaces_at_the_head_stay_out_of_the_phrases() {
    let text = "  そうだね。";
    let of = |items: &[TextItem]| phrased(items, LineBreakRule::Normal).phrases;
    assert_eq!(of(&glyphs(text)), [hung(2, 5)]);
    let items = joined(&[&glyphs("あ"), &[seam("")], &glyphs(text), &[newline()]]);
    assert_eq!(of(&items), [unit(0, 1), hung(3, 5)]);
    for items in [
        glyphs("  "),
        joined(&[&glyphs("  "), &[seam(" あ")]]),
        joined(&[&glyphs("  "), &[newline()]]),
    ] {
        assert_eq!(of(&items), []);
    }
    // 頭の空白は、改行しない空白の手前でも分ける。
    for glue in ["\u{A0}", "\u{2060}"] {
        let plan = phrased(&glyphs(&format!("  {glue}あ")), LineBreakRule::Normal);
        assert_eq!(plan.phrases, [unit(2, 2)], "{glue:?}");
        assert_eq!(plan.units, [unit(0, 0), unit(2, 2)], "{glue:?}");
        // ひと続きの途中の空白は、前の字と改行しない空白につながったままである。
        let inside = normal(&glyphs(&format!("い  {glue}あ")));
        assert_eq!(inside.units, [unit(0, 5)], "{glue:?}");
    }
}

#[test]
fn a_boundary_that_moves_into_the_cut_glyphs_leaves_one_phrase() {
    let items = joined(&[
        &glyphs("イイジャン！"),
        &[seam("‥‥ええと、")],
        &glyphs("え"),
    ]);
    assert_eq!(
        phrased(&items, LineBreakRule::Normal).phrases,
        [unit(0, 8), unit(6, 1)]
    );
}

const PIECES: [&str; 15] = [
    "今日は",
    "ヽ(´ー｀)ノ",
    "「",
    "（笑）",
    "」と、",
    " ",
    "‥‥",
    "イイジャン！",
    "well-known",
    "10％と",
    "￥",
    "\"",
    "℃",
    "\u{A0}",
    "https://ex.com/",
];

const RULES: [LineBreakRule; 4] = [
    LineBreakRule::Anywhere,
    LineBreakRule::Loose,
    LineBreakRule::Normal,
    LineBreakRule::Strict,
];

#[test]
fn every_phrase_boundary_is_also_a_unit_boundary() {
    for a in PIECES {
        for b in PIECES {
            for c in PIECES {
                let text = [a, b, c].concat();
                let items = glyphs(&text);
                for rule in RULES {
                    let plan = phrased(&items, rule);
                    let at = format!("{text:?} {rule:?} {plan:?}");
                    assert!(
                        plan.phrases.iter().all(|p| plan.unit_at(p.start).is_some()),
                        "{at}"
                    );
                    assert!(plan.phrases.is_sorted_by(|p, q| p.start < q.start), "{at}");
                    assert!(plan.phrases.iter().all(|p| p.body > 0), "{at}");
                    let blank = text.chars().all(|c| c == ' ');
                    assert_eq!(plan.phrases.is_empty(), blank && plan.drop_spaces, "{at}");
                }
            }
        }
    }
}

#[test]
fn anywhere_keeps_the_phrases_of_the_plain_segmentation() {
    for a in PIECES {
        for b in PIECES {
            let items = joined(&[
                &glyphs(a),
                &glyphs(b),
                &[newline()],
                &glyphs(b),
                &[seam(a)],
                &glyphs(a),
                &[cursor()],
                &glyphs(b),
            ]);
            let phrases: Vec<(usize, usize)> = phrased(&items, LineBreakRule::Anywhere)
                .phrases
                .iter()
                .map(|p| (p.start, p.body))
                .collect();
            let plain: Vec<(usize, usize)> = crate::segment::segment_plan(&items)
                .segments()
                .iter()
                .map(|s| (s.start, s.len))
                .collect();
            assert_eq!(phrases, plain, "{a:?} {b:?}");
        }
    }
}

/// どこで切っても、残った字で始まる文節は切る前と同じ。
#[test]
fn cutting_a_talk_does_not_change_the_phrases_that_remain() {
    let sentence = " 今日は well-known な「本」です。イイジャン！‥‥ええと、「「え？」」と、（笑）人々がヽ(´ー｀)ノと";
    let clusters: Vec<&str> = areka_sakura::cluster::clusters(sentence).collect();
    for rule in RULES {
        let whole = phrased(&glyphs(sentence), rule).phrases;
        for cut in 1..=clusters.len() {
            let items = joined(&[
                &glyphs(&clusters[..cut].concat()),
                &[seam(&clusters[cut..].concat())],
            ]);
            let expected: Vec<Unit> = whole.iter().copied().filter(|p| p.start < cut).collect();
            assert_eq!(phrased(&items, rule).phrases, expected, "{rule:?} {cut}");
        }
    }
}
