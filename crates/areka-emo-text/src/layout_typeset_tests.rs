//! 計画に従って行を分ける配置（`WrapPlan::Typeset`）の檻。空白とぶら下げの無い台詞だけを扱う。
//!
//! 共通の前提: `FixedMetrics`・大きさ 10（全角の送り幅 10・半角 5）。幅は全角を 1 と数える。

use super::test_support::{IMAGE, cursor_px, inline_positions, model_full, newline};
use super::{FixedMetrics, GlyphMetrics, LayoutEngine, PositionedLine, WrapPlan};
use crate::kinsoku::{CharTraits, may_break, traits_of};
use crate::region::TextRegion;
use crate::state::TextItem;
use crate::typeset_plan::{TypesetRule, typeset_plan};
use crate::wrap::{HangingPunctuation, LineBreakRule, Typesetting, WrapMode};
use crate::writing::WritingMode;

const MODES: [WritingMode; 3] = [
    WritingMode::HorizontalTb,
    WritingMode::VerticalRl,
    WritingMode::VerticalLr,
];

const CHAR: WrapMode = WrapMode::CharByChar;
const PHRASE: WrapMode = WrapMode::BudouxWordWrap;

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
fn region(mode: WritingMode, soft: i32, hard: i32) -> TextRegion {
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
fn talk(s: &str) -> Vec<TextItem> {
    s.chars()
        .map(|c| match c {
            '\n' => newline(),
            c => TextItem::glyph(&c.to_string()),
        })
        .collect()
}

fn layout(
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

fn texts(lines: &[PositionedLine]) -> Vec<String> {
    lines
        .iter()
        .map(|l| l.glyphs.iter().map(|g| &*g.text).collect())
        .collect()
}

/// 幅 `width`（全角の字数）で並べた行が、3 つの書字方向で `expected` になることを確かめる。
/// 基準と絶対上限のどちらが近い方でも同じになることと、見える数で前の字が動かないことも見る。
fn assert_lines(s: &str, width: f32, rule: TypesetRule, expected: &[&str]) {
    let items = talk(s);
    let count = s.chars().filter(|&c| c != '\n').count();
    let limit = (width * 10.0) as i32;
    for mode in MODES {
        for (soft, hard) in [(limit, 200), (200, limit)] {
            let region = region(mode, soft, hard);
            let at = |visible| layout(&items, visible, &region, mode, 10.0, rule);
            let whole = at(count);
            assert_eq!(
                texts(&whole),
                expected,
                "{s:?} 幅 {width} {mode:?} {rule:?}"
            );
            let places = |lines: &[PositionedLine]| -> Vec<(usize, f32)> {
                lines
                    .iter()
                    .enumerate()
                    .flat_map(|(n, l)| inline_positions(l).into_iter().map(move |p| (n, p)))
                    .collect()
            };
            let all = places(&whole);
            for visible in 0..count {
                assert_eq!(
                    places(&at(visible)),
                    all[..visible],
                    "{s:?} 見える数 {visible}"
                );
            }
        }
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
fn go_back_to_the_last_break(
    run: &str,
    limit: f32,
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
    // 1 行に入らない英数字の並びの手前では分けない。
    let is_long_run = |at: usize| {
        let end = (at + 1..=glyphs.len()).find(|&e| is_break(e)).unwrap();
        far_end(at, end) > limit && traits[at..end].iter().any(|t| t.in_run())
    };
    let mut lines = Vec::new();
    let mut from = 0;
    let mut at = 0;
    while at < glyphs.len() {
        if at > from && far_end(from, at + 1) > limit {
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
            let places = (from..to).map(|k| far_end(from, k)).collect();
            (glyphs[from..to].concat(), places)
        })
        .collect()
}

#[test]
fn random_talks_match_going_back_to_the_last_break() {
    const RULES: [LineBreakRule; 4] = [
        LineBreakRule::Anywhere,
        LineBreakRule::Loose,
        LineBreakRule::Normal,
        LineBreakRule::Strict,
    ];
    let alphabet: Vec<char> =
        "あい漢字コーッ々・「（」）、。！？‥…—〜￥￡％１Ａabc0123.,:/-%$¥’\"'()!\n"
            .chars()
            .collect();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut wrapped = 0;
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
        let (soft, hard) = [(limit, 200), (200, limit), (limit, limit)][rng.below(3)];
        let items = talk(&s);
        let actual: Vec<_> = layout(
            &items,
            len,
            &region(mode, soft, hard),
            mode,
            font,
            rule(CHAR, line_break),
        )
        .iter()
        .map(|l| {
            let text: String = l.glyphs.iter().map(|g| &*g.text).collect();
            (text, inline_positions(l))
        })
        .collect();
        let expected: Vec<_> = s
            .split('\n')
            .flat_map(|run| go_back_to_the_last_break(run, limit as f32, font, line_break))
            .collect();
        assert_eq!(
            actual, expected,
            "{s:?} {mode:?} {line_break:?} 大きさ {font} 基準 {soft} 上限 {hard}"
        );
        wrapped += usize::from(expected.len() > s.split('\n').count());
    }
    assert!(wrapped > 5_000, "折り返した台詞が少ない: {wrapped}");
}
