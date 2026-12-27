use super::{is_hanging_mark, may_break, traits_of};
use crate::wrap::LineBreakRule;

const RULES: [LineBreakRule; 3] = [
    LineBreakRule::Loose,
    LineBreakRule::Normal,
    LineBreakRule::Strict,
];

const NEVER: [bool; 3] = [false, false, false];
const ALWAYS: [bool; 3] = [true, true, true];
const LOOSE_ONLY: [bool; 3] = [true, false, false];
const UNLESS_STRICT: [bool; 3] = [true, true, false];

const CLOSE: &str = "\
    \u{0029}\u{005D}\u{007D}\u{00BB}\u{2019}\u{201D}\u{232A}\u{2986}\u{3009}\u{300B}\u{300D}\u{300F}\
    \u{3011}\u{3015}\u{3017}\u{3019}\u{301B}\u{301E}\u{301F}\u{FF09}\u{FF3D}\u{FF5D}\u{FF60}\u{FF63}\
    \u{FE11}\u{FE12}\u{FE18}\u{FE36}\u{FE38}\u{FE3A}\u{FE3C}\u{FE3E}\u{FE40}\u{FE42}\u{FE44}\u{FE48}\
    \u{FE5A}\u{FE5C}\u{FE5E}";
const STOP: &str = "\
    \u{002C}\u{002E}\u{3001}\u{3002}\u{FF0C}\u{FF0E}\u{FF61}\u{FF64}\
    \u{060C}\u{06D4}\u{FE50}\u{FE51}\u{FE52}\u{FE10}";
const HALF_PUNCT: &str = "\u{0021}\u{002F}\u{003A}\u{003B}\u{003F}\u{FE13}\u{FE14}";
const OPEN: &str = "\
    \u{0028}\u{005B}\u{007B}\u{00AB}\u{2018}\u{201C}\u{2329}\u{2985}\u{3008}\u{300A}\u{300C}\u{300E}\
    \u{3010}\u{3014}\u{3016}\u{3018}\u{301A}\u{301D}\u{FF08}\u{FF3B}\u{FF5B}\u{FF5F}\u{FF62}\
    \u{FE17}\u{FE35}\u{FE37}\u{FE39}\u{FE3B}\u{FE3D}\u{FE3F}\u{FE41}\u{FE43}\u{FE47}\u{FE59}\u{FE5B}\
    \u{FE5D}";
const DASH: &str = "\u{2014}\u{2015}";
const GLUE: &str = "\u{00A0}\u{2060}";
const SMALL: &str = "\
    \u{3041}\u{3043}\u{3045}\u{3047}\u{3049}\u{3063}\u{3083}\u{3085}\u{3087}\u{308E}\u{3095}\u{3096}\
    \u{30A1}\u{30A3}\u{30A5}\u{30A7}\u{30A9}\u{30C3}\u{30E3}\u{30E5}\u{30E7}\u{30EE}\u{30F5}\u{30F6}\
    \u{30FC}\
    \u{31F0}\u{31F1}\u{31F2}\u{31F3}\u{31F4}\u{31F5}\u{31F6}\u{31F7}\
    \u{31F8}\u{31F9}\u{31FA}\u{31FB}\u{31FC}\u{31FD}\u{31FE}\u{31FF}\
    \u{FF67}\u{FF68}\u{FF69}\u{FF6A}\u{FF6B}\u{FF6C}\u{FF6D}\u{FF6E}\u{FF6F}\u{FF70}\
    \u{1B132}\u{1B150}\u{1B151}\u{1B152}\u{1B155}\u{1B164}\u{1B165}\u{1B166}\u{1B167}\
    \u{309B}\u{309C}\u{FF9E}\u{FF9F}";
const ITERATION: &str = "\u{3005}\u{303B}\u{309D}\u{309E}\u{30FD}\u{30FE}";
const MIDDLE: &str =
    "\u{203C}\u{2047}\u{2048}\u{2049}\u{30FB}\u{FF01}\u{FF1A}\u{FF1B}\u{FF1F}\u{FF65}";
const LEADER: &str = "\u{2025}\u{2026}";
const POSTFIX: &str =
    "\u{00B0}\u{2030}\u{2032}\u{2033}\u{2035}\u{2103}\u{2109}\u{FE6A}\u{FF05}\u{FFE0}";
const PREFIX: &str = "\u{00A4}\u{00B1}\u{20AC}\u{2116}\u{FE69}\u{FF04}\u{FFE1}\u{FFE5}\u{FFE6}";
const HYPHEN: &str = "\u{2010}\u{2013}";
const WAVE: &str = "\u{301C}\u{30A0}\u{FF5E}";

/// `a` と `b` の間が切れ目かを、loose・normal・strict の順に。
fn answers(a: &str, b: &str) -> [bool; 3] {
    let traits = [traits_of(a), traits_of(b)];
    RULES.map(|rule| may_break(&traits, 1, rule))
}

fn each(list: &str) -> impl Iterator<Item = String> {
    list.chars().map(String::from)
}

#[test]
fn lists_have_the_counts_of_each_row() {
    let counts = [
        CLOSE, STOP, HALF_PUNCT, OPEN, DASH, GLUE, SMALL, ITERATION, MIDDLE, LEADER, POSTFIX,
        PREFIX, HYPHEN, WAVE,
    ]
    .map(|list| list.chars().count());
    assert_eq!(counts, [39, 14, 7, 36, 2, 2, 64, 6, 10, 2, 10, 9, 2, 3]);
}

#[test]
fn no_break_before_closing_brackets_and_punctuation() {
    for list in [CLOSE, STOP, HALF_PUNCT] {
        for c in each(list) {
            assert_eq!(answers("あ", &c), NEVER, "{c:?}");
        }
    }
}

#[test]
fn no_break_after_opening_brackets() {
    for c in each(OPEN) {
        assert_eq!(answers(&c, "あ"), NEVER, "{c:?}");
    }
}

#[test]
fn no_break_between_the_same_dashes() {
    for c in each(DASH) {
        assert_eq!(answers(&c, &c), NEVER, "{c:?}");
        assert_eq!(answers("あ", &c), ALWAYS, "{c:?}");
        assert_eq!(answers(&c, "あ"), ALWAYS, "{c:?}");
    }
    assert_eq!(answers("\u{2014}", "\u{2015}"), ALWAYS);
    assert_eq!(answers("\u{2015}", "\u{2014}"), ALWAYS);
}

#[test]
fn no_break_around_glue() {
    for c in each(GLUE) {
        assert_eq!(answers("あ", &c), NEVER, "{c:?}");
        assert_eq!(answers(&c, "あ"), NEVER, "{c:?}");
    }
}

#[test]
fn only_loose_breaks_before_small_kana_iteration_marks_middle_dots_and_postfixes() {
    for list in [SMALL, ITERATION, MIDDLE, POSTFIX] {
        for c in each(list) {
            assert_eq!(answers("あ", &c), LOOSE_ONLY, "{c:?}");
            assert_eq!(answers(&c, "あ"), ALWAYS, "{c:?}");
        }
    }
}

#[test]
fn only_loose_breaks_after_prefixes() {
    for c in each(PREFIX) {
        assert_eq!(answers(&c, "あ"), LOOSE_ONLY, "{c:?}");
        assert_eq!(answers("あ", &c), ALWAYS, "{c:?}");
    }
}

#[test]
fn leaders_split_only_between_leaders_in_loose() {
    for c in each(LEADER) {
        assert_eq!(answers("あ", &c), NEVER, "{c:?}");
        assert_eq!(answers(&c, "あ"), ALWAYS, "{c:?}");
        for d in each(LEADER) {
            assert_eq!(answers(&c, &d), LOOSE_ONLY, "{c:?}{d:?}");
        }
    }
}

#[test]
fn only_loose_breaks_before_hyphens_after_a_full_width_letter() {
    for c in each(HYPHEN) {
        // 各範囲の端と、小書き（分類キ）の字
        for a in [
            "あ",
            "漢",
            "っ",
            "\u{2E80}",
            "\u{A4CF}",
            "\u{AC00}",
            "\u{D7A3}",
            "\u{F900}",
            "\u{FAFF}",
            "\u{FF21}",
            "\u{FF9E}",
            "\u{1F300}",
            "\u{1FAFF}",
            "\u{20000}",
            "\u{3FFFF}",
        ] {
            assert_eq!(answers(a, &c), LOOSE_ONLY, "{a:?}{c:?}");
        }
        // 半角・範囲の外・全角だが分類が普通の字でないもの
        for a in [
            "a",
            "1",
            "\u{2E7F}",
            "\u{A4D0}",
            "\u{FFA0}",
            "\u{1F2FF}",
            "々",
            "。",
        ] {
            assert_eq!(answers(a, &c), NEVER, "{a:?}{c:?}");
        }
    }
}

#[test]
fn only_strict_forbids_a_break_before_wave_dashes() {
    for c in each(WAVE) {
        assert_eq!(answers("あ", &c), UNLESS_STRICT, "{c:?}");
        assert_eq!(answers(&c, "あ"), ALWAYS, "{c:?}");
    }
}

#[test]
fn earlier_rows_win() {
    // 開き括弧の後と閉じ括弧の前は、後ろの行より先に効く
    assert_eq!(answers("「", "っ"), NEVER);
    assert_eq!(answers("￥", "」"), NEVER);
    // 前置の記号の後は、波ダッシュの前より先に効く
    assert_eq!(answers("￥", "〜"), LOOSE_ONLY);
}

#[test]
fn ordinary_characters_break_everywhere() {
    for (a, b) in [
        ("今", "日"),
        ("は", "ア"),
        ("😀", "あ"),
        ("あ", "〼"),
        ("あ", "\u{22EF}"),
        ("あ", "\u{203D}"),
        ("あ", "\u{FE15}"),
        ("あ", "\u{FE19}"),
        ("あ", "㎏"),
        // `\![*]` の印が占める字
        ("あ", "\u{FFFC}"),
        ("\u{FFFC}", "日"),
    ] {
        assert_eq!(answers(a, b), ALWAYS, "{a:?}{b:?}");
    }
}

#[test]
fn a_cluster_is_classified_by_its_first_code_point() {
    // ‼️
    assert_eq!(answers("あ", "\u{203C}\u{FE0F}"), LOOSE_ONLY);
    // か゚（結合文字）
    assert_eq!(answers("あ", "\u{304B}\u{309A}"), ALWAYS);
    assert_eq!(answers("\u{304B}\u{309A}", "。"), NEVER);
    // 絵文字の組
    assert_eq!(
        answers("\u{1F469}\u{200D}\u{1F4BB}", "\u{1F468}\u{200D}\u{1F373}"),
        ALWAYS
    );
    // っ゙
    assert_eq!(answers("あ", "\u{3063}\u{3099}"), LOOSE_ONLY);
}

#[test]
fn a_keycap_or_emoji_presentation_of_an_ascii_character_is_ordinary() {
    for c in [
        "1\u{FE0F}\u{20E3}",
        "!\u{FE0F}",
        "(\u{20E3}",
        ",\u{FE0F}\u{20E3}",
    ] {
        assert_eq!(answers("あ", c), ALWAYS, "{c:?}");
        assert_eq!(answers(c, "あ"), ALWAYS, "{c:?}");
        assert!(!is_hanging_mark(c), "{c:?}");
    }
}

#[test]
fn hanging_marks_are_the_thirteen_punctuations() {
    let marks = "\u{3001}\u{3002}\u{FF0C}\u{FF0E}\u{002C}\u{002E}\u{FF64}\u{FF61}\
                 \u{060C}\u{06D4}\u{FE50}\u{FE51}\u{FE52}";
    assert_eq!(marks.chars().count(), 13);
    for c in each(marks) {
        assert!(is_hanging_mark(&c), "{c:?}");
    }
    for list in [
        CLOSE, STOP, HALF_PUNCT, OPEN, DASH, GLUE, SMALL, ITERATION, MIDDLE, LEADER, POSTFIX,
        PREFIX, HYPHEN, WAVE,
    ] {
        for c in each(list).filter(|c| !marks.contains(c.as_str())) {
            assert!(!is_hanging_mark(&c), "{c:?}");
        }
    }
    assert!(!is_hanging_mark("\u{FE10}"));
    assert!(!is_hanging_mark("あ"));
    assert!(!is_hanging_mark(""));
}

/// `|` を除いた字の並びを 1 字ずつ判定し、切れ目の全部に `|` を入れて返す。
fn marked(text: &str, rule: LineBreakRule) -> String {
    let chars: Vec<String> = each(text).filter(|c| c != "|").collect();
    let traits: Vec<_> = chars.iter().map(|c| traits_of(c)).collect();
    let mut out = String::new();
    for (at, c) in chars.iter().enumerate() {
        if at > 0 && may_break(&traits, at, rule) {
            out.push('|');
        }
        out.push_str(c);
    }
    out
}

/// 3 つの値のどれでも、切れ目が `|` の所だけである。
fn assert_breaks(expected: &[&str]) {
    for text in expected {
        for rule in RULES {
            assert_eq!(marked(text, rule), *text, "{rule:?}");
        }
    }
}

/// 切れ目が `loose` と、そのほかの 2 つの値とで違う。
fn assert_loose_differs(pairs: &[(&str, &str)]) {
    for (loose, others) in pairs {
        for (rule, expected) in RULES.into_iter().zip([loose, others, others]) {
            assert_eq!(marked(loose, rule), **expected, "{rule:?}");
        }
    }
}

#[test]
fn numbers_and_words_stay_whole() {
    assert_breaks(&[
        "example.com",
        "10-20",
        "foo_bar",
        "2026/12/23",
        "3.14",
        "1,000",
        "12:30",
        "03-1234",
        "50%",
        "Àéɏ\u{1E00}\u{1EFF}z",
    ]);
}

#[test]
fn every_half_width_character_joins_a_run() {
    for c in '!'..='~' {
        let c = c.to_string();
        assert_eq!(answers("a", &c), NEVER, "{c:?}");
        let after = if c == "/" { ALWAYS } else { NEVER };
        assert_eq!(answers(&c, "a"), after, "{c:?}");
    }
}

#[test]
fn characters_outside_the_letter_ranges_do_not_join_a_run() {
    assert_breaks(&[
        "a|×|b",
        "a|÷|b",
        "a|\u{00BF}|b",
        "a|\u{0250}|b",
        "a|\u{1F00}|b",
        "１|２",
        "Ａ|Ｂ",
        "a|１|a",
    ]);
}

#[test]
fn a_run_splits_from_its_japanese_neighbours() {
    assert_breaks(&[
        "今|日|は |well-",
        "¥1,000|円",
        "『本』」|だ",
        "あ|a1|あ",
        "あ|(a)|あ",
        "あ|-5|度",
        "あ|50%|あ",
    ]);
    assert_loose_differs(&[("50|％", "50％")]);
}

#[test]
fn a_hyphen_breaks_only_between_letters() {
    assert_breaks(&[
        "well-|known",
        "é-|é",
        "-a",
        "1-a",
        "a-1",
        "a--b",
        "a-(b)",
        "a |-b",
    ]);
}

#[test]
fn a_slash_breaks_unless_between_digits() {
    assert_breaks(&[
        "and/|or",
        "https://|ex.com/|a",
        "1/2",
        "1/|a",
        "a/|1",
        "/|1",
        "/|a",
        "a/|-1",
        "a/|(b)",
    ]);
}

#[test]
fn the_table_applies_after_a_hyphen_or_a_slash() {
    assert_breaks(&[
        "a-|あ",
        "a/|あ",
        "1/|あ",
        "a-…",
        "a/…",
        "a-。",
        "a/）",
        "a/,",
        "a/\u{2060}b",
    ]);
    assert_loose_differs(&[("a-|っ", "a-っ"), ("a/|っ", "a/っ")]);
}

#[test]
fn half_width_quotes_never_split_from_their_neighbours() {
    assert_breaks(&["\"あ\"", "'あ'", "あ\"a\"あ", "a/\"b\"", "\"っ\"", "\"—\""]);
}

#[test]
fn an_apostrophe_joins_only_between_letters() {
    assert_breaks(&[
        "don’t",
        "don’t |stop",
        "é’é",
        "1’|2",
        "a’|2",
        "1’|a",
        "あ’|a",
        "a’|あ",
        "’|a",
    ]);
}

#[test]
fn a_currency_or_sign_stays_with_the_following_digit() {
    assert_breaks(&[
        "-5", "+5", "$5", "¥100", "£5", "±5", "€5", "¥|あ", "£|a", "¥|１", "あ|¥1",
    ]);
    assert_loose_differs(&[("€|a", "€a"), ("±|あ", "±あ")]);
}

#[test]
fn only_the_symbol_next_to_the_digit_is_kept_when_two_follow() {
    assert_breaks(&["-|¥100", "+|£5", "-|€5", "¥|-5", "¥|£5", "$-5"]);
    assert_loose_differs(&[("€|-5", "€-5")]);
}

#[test]
fn spaces_stay_with_the_previous_character() {
    assert_breaks(&[
        "あ  |い",
        "a  |b",
        "a/ |b",
        "— |—",
        "あ |っ",
        "あ |…",
        "あ |\"a",
    ]);
}

#[test]
fn brackets_and_punctuation_hold_across_spaces() {
    assert_breaks(&["あ 」", "「 あ", "あ  。", "「  あ", "あ /|a", "( a"]);
}

#[test]
fn leading_spaces_have_no_previous_character_to_hold() {
    assert_breaks(&[" |あ", "  |」", " |。"]);
}

#[test]
fn glue_holds_after_a_space() {
    assert_breaks(&[
        "あ \u{00A0}い",
        "あ  \u{2060}い",
        " \u{00A0}い",
        "あ\u{00A0} |い",
    ]);
}

#[test]
fn a_letter_with_a_combining_mark_is_a_letter() {
    let traits = ["e\u{0301}", "-", "e\u{0301}"].map(traits_of);
    for rule in RULES {
        assert!(!may_break(&traits, 1, rule));
        assert!(may_break(&traits, 2, rule));
    }
}

#[test]
fn run_characters_are_half_width_characters_and_letters() {
    for c in ('!'..='~').chain(['é', '\u{1E00}']) {
        assert!(traits_of(&c.to_string()).in_run(), "{c:?}");
    }
    for c in [
        " ",
        "",
        "’",
        "¥",
        "€",
        "×",
        "あ",
        "１",
        "。",
        "1\u{FE0F}\u{20E3}",
    ] {
        assert!(!traits_of(c).in_run(), "{c:?}");
    }
}
