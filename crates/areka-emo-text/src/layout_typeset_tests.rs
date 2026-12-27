//! 計画に従って行を分ける配置（`WrapPlan::Typeset`）の檻。ぶら下げの無い台詞だけを扱う
//! （ぶら下げは `layout_typeset_hang_tests.rs`。並べて比べる道具は共に使う）。
//!
//! 共通の前提: `FixedMetrics`・大きさ 10（全角の送り幅 10・半角 5）。幅は全角を 1 と数える。

use super::test_support::{IMAGE, cursor_px, inline_positions, model_full, newline};
use super::{FixedMetrics, GlyphMetrics, LayoutEngine, PositionedLine, WrapPlan};
use crate::kinsoku::{CharTraits, may_break, traits_of};
use crate::look::{GlyphStyles, StyleId, StyleTable, TextLook};
use crate::region::TextRegion;
use crate::segment::segment_plan;
use crate::state::TextItem;
use crate::typeset_plan::{TypesetRule, typeset_plan};
use crate::wrap::{HangingPunctuation, LineBreakRule, Typesetting, WrapMode};
use crate::writing::WritingMode;

pub(super) const MODES: [WritingMode; 3] = [
    WritingMode::HorizontalTb,
    WritingMode::VerticalRl,
    WritingMode::VerticalLr,
];

pub(super) const CHAR: WrapMode = WrapMode::CharByChar;
pub(super) const PHRASE: WrapMode = WrapMode::BudouxWordWrap;

/// ぶら下げの対象の句読点の全部。
pub(super) const MARKS: &str = "、。，．,.､｡\u{60C}\u{6D4}\u{FE50}\u{FE51}\u{FE52}";

fn rule(wrap: WrapMode, line_break: LineBreakRule) -> TypesetRule {
    TypesetRule {
        wrap,
        typesetting: Typesetting {
            line_break,
            hanging: HangingPunctuation::None,
        },
    }
}

/// 行内の開始 0・折り返し基準 `soft`・絶対上限 `hard` の領域。
pub(super) fn region(mode: WritingMode, soft: i32, hard: i32) -> TextRegion {
    let origin = (Some(0), Some(0));
    let model = match mode {
        WritingMode::HorizontalTb => model_full(
            origin,
            (Some(soft), None),
            (Some(0), Some(200), Some(0), Some(hard)),
        ),
        WritingMode::VerticalRl | WritingMode::VerticalLr => model_full(
            origin,
            (None, Some(soft)),
            (Some(0), Some(hard), Some(0), Some(300)),
        ),
    };
    let region = TextRegion::resolve(&model, IMAGE, mode);
    assert_eq!(
        (region.wrap_threshold(), region.inline_limit()),
        (soft as f32, hard as f32),
        "{mode:?}"
    );
    region
}

/// 1 字ずつの字の列（`\n` は改行）。
pub(super) fn talk(s: &str) -> Vec<TextItem> {
    s.chars()
        .map(|c| match c {
            '\n' => newline(),
            c => TextItem::glyph(&c.to_string()),
        })
        .collect()
}

pub(super) fn layout(
    items: &[TextItem],
    visible: usize,
    region: &TextRegion,
    mode: WritingMode,
    font: f32,
    rule: TypesetRule,
) -> Vec<PositionedLine> {
    LayoutEngine::layout(
        items,
        visible,
        region,
        mode,
        font,
        &FixedMetrics,
        WrapPlan::Typeset(&typeset_plan(items, rule)),
    )
}

pub(super) fn texts(lines: &[PositionedLine]) -> Vec<String> {
    lines
        .iter()
        .map(|l| l.glyphs.iter().map(|g| &*g.text).collect())
        .collect()
}

/// 幅 `width`（全角の字数）で並べた行が、3 つの書字方向で `expected` になることを確かめる。
/// 基準と絶対上限のどちらが近い方でも同じになることも見る。
fn assert_lines(s: &str, width: f32, rule: TypesetRule, expected: &[&str]) {
    for bounds in [(width, 20.0), (20.0, width)] {
        assert_lines_at(s, bounds, rule, expected);
    }
}

/// 折り返し基準と絶対上限（全角の字数）を `bounds` で渡す形。見える数で前の字が動かないことと、
/// 行頭のほかの字が絶対上限を超えないことも見る。
pub(super) fn assert_lines_at(s: &str, bounds: (f32, f32), rule: TypesetRule, expected: &[&str]) {
    let items = talk(s);
    let count = s.chars().filter(|&c| c != '\n').count();
    let (soft, hard) = ((bounds.0 * 10.0) as i32, (bounds.1 * 10.0) as i32);
    for mode in MODES {
        let region = region(mode, soft, hard);
        let at = |visible| layout(&items, visible, &region, mode, 10.0, rule);
        let whole = at(count);
        assert_eq!(
            texts(&whole),
            expected,
            "{s:?} 幅 {bounds:?} {mode:?} {rule:?}"
        );
        assert_within(&whole, hard, s);
        let places = |lines: &[PositionedLine]| -> Vec<(usize, String, f32)> {
            lines
                .iter()
                .enumerate()
                .flat_map(|(n, l)| l.glyphs.iter().map(move |g| (n, g)))
                .map(|(n, g)| (n, g.text.to_string(), g.inline_pos))
                .collect()
        };
        let all = places(&whole);
        assert_eq!(all.len(), count, "{s:?} 表示しない空白も 1 字と数える");
        for visible in 0..count {
            assert_eq!(
                places(&at(visible)),
                all[..visible],
                "{s:?} 見える数 {visible}"
            );
        }
    }
}

/// 表示する字の遠端が、行頭の字を除いて絶対上限を超えないことを確かめる。
fn assert_within(lines: &[PositionedLine], hard: i32, s: &str) {
    let after_head = lines.iter().flat_map(|l| l.glyphs.iter().skip(1));
    for g in after_head.filter(|g| !g.text.is_empty()) {
        let end = g.inline_pos + g.advance;
        assert!(end <= hard as f32, "{s:?} 絶対上限 {hard} を超えた: {end}");
    }
}

#[test]
fn lines_split_at_the_last_break() {
    use LineBreakRule::{Anywhere, Normal};
    let boot = "イイジャン！‥‥ええと、";
    let cases: &[(&str, f32, WrapMode, LineBreakRule, &[&str])] = &[
        (boot, 9.0, PHRASE, Normal, &["イイジャン！‥‥", "ええと、"]),
        (boot, 9.0, CHAR, Normal, &["イイジャン！‥‥え", "えと、"]),
        (boot, 9.0, PHRASE, Anywhere, &["イイジャン！", "‥‥ええと、"]),
        (boot, 9.0, CHAR, Anywhere, &["イイジャン！‥‥え", "えと、"]),
        (
            "それはコーヒーだよ",
            5.0,
            CHAR,
            Normal,
            &["それはコー", "ヒーだよ"],
        ),
        (
            "彼は「コーヒー」と言う",
            3.0,
            CHAR,
            Normal,
            &["彼は", "「コー", "ヒー」", "と言う"],
        ),
    ];
    for &(s, width, wrap, line_break, expected) in cases {
        assert_lines(s, width, rule(wrap, line_break), expected);
    }
}

#[test]
fn a_unit_longer_than_a_line_is_split_glyph_by_glyph() {
    let price = "価格は0123456789円";
    let normal = LineBreakRule::Normal;
    assert_lines(price, 8.0, rule(CHAR, normal), &["価格は0123456789", "円"]);
    // 文節「0123456789円」は行頭からなら入る。
    assert_lines(
        price,
        8.0,
        rule(PHRASE, normal),
        &["価格は", "0123456789円"],
    );
    for wrap in [CHAR, PHRASE] {
        let normal = rule(wrap, LineBreakRule::Normal);
        // 英数字の並びは今の位置から、ほかの長い単位は行頭から折る。
        assert_lines(
            "価格は0123456789円",
            4.0,
            normal,
            &["価格は01", "23456789", "円"],
        );
        assert_lines("0123456789」", 4.0, normal, &["01234567", "89」"]);
        assert_lines(
            "あ。。。。。。い",
            3.0,
            normal,
            &["あ。。", "。。。", "。い"],
        );
        assert_lines(
            "いあ。。。。。。い",
            3.0,
            normal,
            &["い", "あ。。", "。。。", "。い"],
        );
    }
}

#[test]
fn a_unit_of_exactly_the_line_width_stays_whole() {
    for wrap in [CHAR, PHRASE] {
        let normal = rule(wrap, LineBreakRule::Normal);
        assert_lines("あい。", 3.0, normal, &["あい。"]);
        assert_lines("あabcdef", 3.0, normal, &["あ", "abcdef"]);
        assert_lines("いあ。。", 3.0, normal, &["い", "あ。。"]);
    }
}

#[test]
fn an_explicit_break_does_not_pull_glyphs_across() {
    for wrap in [CHAR, PHRASE] {
        for line_break in [LineBreakRule::Normal, LineBreakRule::Strict] {
            let rule = rule(wrap, line_break);
            assert_lines("あい\n。う", 3.0, rule, &["あい", "。う"]);
            assert_lines("あ「\nい", 3.0, rule, &["あ「", "い"]);
            assert_lines("あいう\n。", 3.0, rule, &["あいう", "。"]);
        }
    }
}

#[test]
fn a_glyph_after_a_cursor_move_is_placed_where_it_was_sent() {
    for mode in MODES {
        let to = match mode {
            WritingMode::HorizontalTb => cursor_px(20.0, 50.0),
            WritingMode::VerticalRl | WritingMode::VerticalLr => cursor_px(50.0, 20.0),
        };
        for wrap in [CHAR, PHRASE] {
            // 「あ。。」は行頭からなら入るが、行が空なので送らず、その位置から折る。
            for (after, expected, second) in [
                ("。う", vec!["あい", "。", "う"], vec![20.0]),
                ("あ。。", vec!["あい", "あ", "。。"], vec![20.0]),
            ] {
                let items = [talk("あい"), vec![to.clone()], talk(after)].concat();
                let lines = layout(
                    &items,
                    2 + after.chars().count(),
                    &region(mode, 30, 200),
                    mode,
                    10.0,
                    rule(wrap, LineBreakRule::Normal),
                );
                assert_eq!(texts(&lines), expected, "{mode:?} {wrap:?}");
                assert_eq!(inline_positions(&lines[1]), second, "{mode:?} {wrap:?}");
            }
        }
    }
}

#[test]
fn a_space_that_does_not_fit_is_not_shown() {
    use LineBreakRule::Normal;
    let known = "今日は well-known な「本」です。";
    let cases: &[(&str, f32, WrapMode, &[&str])] = &[
        (
            known,
            8.0,
            PHRASE,
            &["今日は ", "well-known な", "「本」です。"],
        ),
        (
            known,
            6.0,
            PHRASE,
            &["今日は well-", "known な", "「本」です。"],
        ),
        (
            "The quick brown fox jumps",
            5.5,
            CHAR,
            &["The quick ", "brown fox ", "jumps"],
        ),
        ("ああ 」い", 2.5, CHAR, &["あ", "あ 」", "い"]),
        ("ああ 」い", 2.0, CHAR, &["あ", "あ ", "」い"]),
        ("ああ い", 2.0, CHAR, &["ああ", "い"]),
        ("ああ   い", 2.5, CHAR, &["ああ ", "い"]),
        ("ああ  ", 2.0, CHAR, &["ああ"]),
        ("ああ  \nい", 2.0, CHAR, &["ああ", "い"]),
    ];
    for &(s, width, wrap, expected) in cases {
        assert_lines(s, width, rule(wrap, Normal), expected);
    }
}

#[test]
fn spaces_at_the_head_of_a_talk_or_an_explicit_line_are_shown_while_they_fit() {
    for wrap in [CHAR, PHRASE] {
        let normal = rule(wrap, LineBreakRule::Normal);
        assert_lines("  あい", 3.0, normal, &["  あい"]);
        assert_lines("     あ", 2.0, normal, &["    ", "あ"]);
        assert_lines("あ\n  い", 2.0, normal, &["あ", "  い"]);
        assert_lines("ああ \n い", 2.0, normal, &["ああ", " い"]);
        assert_lines(" 0123456789", 5.0, normal, &[" ", "0123456789"]);
        assert_lines(" 0123456789", 4.0, normal, &[" 0123456", "789"]);
    }
    let phrase = rule(PHRASE, LineBreakRule::Normal);
    assert_lines(" そうだね。", 5.0, phrase, &[" ", "そうだね。"]);
}

#[test]
fn spaces_after_a_cursor_move_are_shown_while_they_fit() {
    for mode in MODES {
        let to = match mode {
            WritingMode::HorizontalTb => cursor_px(20.0, 50.0),
            WritingMode::VerticalRl | WritingMode::VerticalLr => cursor_px(50.0, 20.0),
        };
        for wrap in [CHAR, PHRASE] {
            for (after, expected, places) in [
                (" い", ["ああ ", " ", "い"], vec![20.0]),
                ("   い", ["ああ ", "  ", "い"], vec![20.0, 25.0, 30.0]),
            ] {
                let items = [talk("ああ "), vec![to.clone()], talk(after)].concat();
                let lines = layout(
                    &items,
                    3 + after.chars().count(),
                    &region(mode, 30, 200),
                    mode,
                    10.0,
                    rule(wrap, LineBreakRule::Normal),
                );
                assert_eq!(texts(&lines), expected, "{mode:?} {wrap:?}");
                assert_eq!(inline_positions(&lines[1]), places, "{mode:?} {wrap:?}");
            }
        }
    }
}

#[test]
fn full_width_spaces_are_always_shown() {
    for wrap in [CHAR, PHRASE] {
        let normal = rule(wrap, LineBreakRule::Normal);
        assert_lines("ああ　い", 2.0, normal, &["ああ", "　い"]);
        assert_lines("ああ 　い", 2.0, normal, &["ああ", "　い"]);
    }
}

#[test]
fn the_glyph_after_an_unshown_space_starts_the_next_line_even_if_it_fits() {
    let default = TextLook::ukadoc_default();
    let mut table = StyleTable::default();
    let mut sized = |height| {
        let look = TextLook {
            height,
            ..TextLook::ukadoc_default()
        };
        table.intern(&look, &default)
    };
    let (big, small) = (sized(40.0), sized(2.0));
    let short = [StyleId::DEFAULT, big, small];
    let two_spaces = [StyleId::DEFAULT, big, small, small];
    let mut long_run = [StyleId::DEFAULT; 8];
    long_run[1] = big;
    let seam = || TextItem::Seam { tail: [].into() };
    for mode in MODES {
        for (items, ids, expected) in [
            (talk("あ い"), &short[..], &["あ", "い"][..]),
            (
                [talk("あ "), vec![seam()], talk("い")].concat(),
                &short,
                &["あ", "い"],
            ),
            (talk("あ  い"), &two_spaces, &["あ", "い"]),
            (talk("あ abcdef"), &long_run, &["あ", "abcde", "f"]),
        ] {
            let plan = typeset_plan(&items, rule(CHAR, LineBreakRule::Normal));
            let lines = LayoutEngine::layout_inner(
                &items,
                ids.len(),
                &region(mode, 25, 200),
                mode,
                10.0,
                &FixedMetrics,
                WrapPlan::Typeset(&plan),
                None,
                Some(GlyphStyles {
                    table: &table,
                    ids,
                    default: &default,
                }),
            );
            assert_eq!(texts(&lines), expected, "{mode:?}");
            let space = &lines[0].glyphs[1];
            assert_eq!(
                (&*space.text, space.inline_pos, space.advance, space.style),
                ("", 10.0, 0.0, big),
                "{mode:?}"
            );
            let r = &lines[0].rect;
            assert_eq!(
                (r.right - r.left, r.bottom - r.top),
                (10.0, 10.0),
                "表示しない空白は行の長さにも丈にも数えない: {mode:?}"
            );
        }
    }
}

/// 決まった種の乱数（xorshift64）。
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// 素朴な計算: 1 字ずつ足し、超えたら行の中の最も後ろの切れ目まで戻って分ける（行ごとの字の位置）。
/// 半角の空白は行を分けず、超えた分を空文字の字として行末に残す。`hard` を渡すと、切れ目の手前の
/// 句読点 1 字だけは `hard` まで許す。
fn go_back_to_the_last_break(
    run: &str,
    limit: f32,
    hard: Option<f32>,
    font: f32,
    line_break: LineBreakRule,
) -> Vec<(String, Vec<f32>)> {
    let glyphs: Vec<String> = run.chars().map(String::from).collect();
    let traits: Vec<CharTraits> = glyphs.iter().map(|g| traits_of(g)).collect();
    let is_break = |at: usize| {
        at == glyphs.len()
            || line_break == LineBreakRule::Anywhere
            || may_break(&traits, at, line_break)
    };
    let far_end = |from: usize, to: usize| {
        glyphs[from..to]
            .iter()
            .fold(0.0, |pos, g| pos + FixedMetrics.advance(g, font))
    };
    let drops = |at: usize| line_break != LineBreakRule::Anywhere && glyphs[at] == " ";
    let overflows = |from: usize, at: usize| {
        let hangs = |hard: f32| {
            let next = (at + 1..glyphs.len()).find(|&k| !drops(k));
            MARKS.contains(&glyphs[at])
                && next.is_none_or(is_break)
                && far_end(from, at) <= limit
                && far_end(from, at + 1) <= hard
        };
        far_end(from, at + 1) > limit && !hard.is_some_and(hangs)
    };
    // 1 行に入らない英数字の並びの手前では分けない。
    let is_long_run = |at: usize| {
        let next = (at + 1..=glyphs.len()).find(|&e| is_break(e)).unwrap();
        let end = (at + 1..=next).rfind(|&e| !drops(e - 1)).unwrap_or(at);
        end > at && overflows(at, end - 1) && traits[at..end].iter().any(|t| t.in_run())
    };
    let mut lines = Vec::new();
    let mut from = 0;
    let mut at = 0;
    while at < glyphs.len() {
        if at > from && !drops(at) && overflows(from, at) {
            let split = (from + 1..=at)
                .rev()
                .find(|&k| is_break(k))
                .filter(|&k| !is_long_run(k))
                .unwrap_or(at);
            lines.push((from, split));
            from = split;
            at = split;
        }
        at += 1;
    }
    if from < glyphs.len() {
        lines.push((from, glyphs.len()));
    }
    lines
        .into_iter()
        .map(|(from, to)| {
            let hidden = |k: usize| k > from && drops(k) && far_end(from, k + 1) > limit;
            let shown = (from..to).find(|&k| hidden(k)).unwrap_or(to);
            let places = (from..to).map(|k| far_end(from, k.min(shown))).collect();
            (glyphs[from..shown].concat(), places)
        })
        .collect()
}

/// 折り返し基準と絶対上限を、行の幅から決める形。
type Bounds = fn(i32) -> (i32, i32);

/// 乱数の台詞を素朴な計算と比べ、ぶら下げで行が変わった台詞の数を返す。
pub(super) fn compare_random_talks(hanging: HangingPunctuation, bounds: &[Bounds]) -> usize {
    const RULES: [LineBreakRule; 4] = [
        LineBreakRule::Anywhere,
        LineBreakRule::Loose,
        LineBreakRule::Normal,
        LineBreakRule::Strict,
    ];
    let alphabet: Vec<char> =
        "あい漢字コーッ々・「（」）、。！？‥…—〜￥￡％１Ａabc0123.,:/-%$¥’\"'()!  　\n"
            .chars()
            .collect();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut wrapped = 0;
    let mut hung = 0;
    for _ in 0..20_000 {
        let len = 1 + rng.below(20);
        let s: String = (0..len)
            .map(|_| alphabet[rng.below(alphabet.len())])
            .collect();
        let mode = MODES[rng.below(MODES.len())];
        let line_break = RULES[rng.below(RULES.len())];
        // 大きさ 0.1 では、10 字の足し算が丸めで 1 をわずかに超える。
        let (font, limit) = match rng.below(2) {
            0 => (10.0, 5 + 5 * rng.below(16) as i32),
            _ => (0.1, 1),
        };
        let (soft, hard) = bounds[rng.below(bounds.len())](limit);
        let items = talk(&s);
        let lines = layout(
            &items,
            len,
            &region(mode, soft, hard),
            mode,
            font,
            TypesetRule {
                wrap: CHAR,
                typesetting: Typesetting {
                    line_break,
                    hanging,
                },
            },
        );
        assert_within(&lines, hard, &s);
        let actual: Vec<_> = texts(&lines)
            .into_iter()
            .zip(lines.iter().map(inline_positions))
            .collect();
        let naive = |hard: Option<f32>| -> Vec<_> {
            s.split('\n')
                .flat_map(|run| {
                    go_back_to_the_last_break(run, limit as f32, hard, font, line_break)
                })
                .collect()
        };
        let expected = naive((hanging == HangingPunctuation::AllowEnd).then_some(hard as f32));
        assert_eq!(
            actual, expected,
            "{s:?} {mode:?} {line_break:?} 大きさ {font} 基準 {soft} 上限 {hard}"
        );
        wrapped += usize::from(expected.len() > s.split('\n').count());
        hung += usize::from(expected != naive(None));
    }
    assert!(wrapped > 5_000, "折り返した台詞が少ない: {wrapped}");
    hung
}

#[test]
fn random_talks_match_going_back_to_the_last_break() {
    let hung = compare_random_talks(HangingPunctuation::None, &PLAIN_BOUNDS);
    assert_eq!(hung, 0);
}

const PLAIN_BOUNDS: [Bounds; 3] = [
    |limit| (limit, 200),
    |limit| (200, limit),
    |limit| (limit, limit),
];

#[test]
fn anywhere_matches_the_plain_plans_with_spaces() {
    compare_with_plain_plans(HangingPunctuation::None, &PLAIN_BOUNDS);
}

/// `anywhere` の配置が、1 字ずつの折り返しと文節の折り返しに一致することを乱数の台詞で確かめる。
pub(super) fn compare_with_plain_plans(hanging: HangingPunctuation, bounds: &[Bounds]) {
    let alphabet: Vec<char> = "あい今日は天気です、。 　ab1  \n".chars().collect();
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    for _ in 0..1_000 {
        let len = 1 + rng.below(20);
        let s: String = (0..len)
            .map(|_| alphabet[rng.below(alphabet.len())])
            .collect();
        let items = talk(&s);
        let limit = 10 + 5 * rng.below(12) as i32;
        let (soft, hard) = bounds[rng.below(bounds.len())](limit);
        let segments = segment_plan(&items);
        for mode in MODES {
            let region = region(mode, soft, hard);
            for (wrap, plain) in [
                (CHAR, WrapPlan::CharByChar),
                (PHRASE, WrapPlan::Segmented(&segments)),
            ] {
                assert_eq!(
                    layout(
                        &items,
                        len,
                        &region,
                        mode,
                        10.0,
                        TypesetRule {
                            wrap,
                            typesetting: Typesetting {
                                line_break: LineBreakRule::Anywhere,
                                hanging,
                            },
                        }
                    ),
                    LayoutEngine::layout(&items, len, &region, mode, 10.0, &FixedMetrics, plain),
                    "{s:?} {mode:?} {wrap:?} 基準 {soft} 上限 {hard}"
                );
            }
        }
    }
}
