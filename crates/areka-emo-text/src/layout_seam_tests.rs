//! 書き足しの境目（`TextItem::Seam`）が配置を動かさないことの檻。
//!
//! 共通の前提: `FixedMetrics`・大きさ 10（全角の送り幅 10・半角 5・行送り 12）。区切りは本物の
//! [`segment_plan`]。「今日はいい天気ですね」は「今日は｜いい｜天気ですね」に区切れる。

use areka_sakura::cluster::clusters;

use super::test_support::{IMAGE, cursor_px, model, newline, rects};
use super::{FixedMetrics, LayoutEngine, PositionedLine, WrapPlan};
use crate::look::{GlyphStyles, StyleId, StyleTable, TextLook};
use crate::region::TextRegion;
use crate::segment::segment_plan;
use crate::state::TextItem;
use crate::writing::WritingMode;

const MODES: [WritingMode; 3] = [
    WritingMode::HorizontalTb,
    WritingMode::VerticalRl,
    WritingMode::VerticalLr,
];

const SENTENCE: &str = "今日はいい天気ですね";

fn glyphs(text: &str) -> Vec<TextItem> {
    clusters(text).map(TextItem::glyph).collect()
}

/// 行の長さが `limit` の領域（折り返しの位置を行内の軸で指定する）。
fn region(mode: WritingMode, limit: i32) -> TextRegion {
    let (origin, wrap) = match mode {
        WritingMode::HorizontalTb => ((Some(0), Some(0)), (Some(limit), None)),
        WritingMode::VerticalRl => ((Some(400), Some(0)), (None, Some(limit))),
        WritingMode::VerticalLr => ((Some(0), Some(0)), (None, Some(limit))),
    };
    TextRegion::resolve(&model(origin, wrap), IMAGE, mode)
}

/// 先頭の `cut` 字を残し、後ろを境目の残りにした列（`ids` は切る前の字ごとの装飾の番号）。
fn cut_at(all: &[TextItem], cut: usize, ids: &[StyleId]) -> Vec<TextItem> {
    let tail = all[cut..]
        .iter()
        .enumerate()
        .map(|(i, item)| match item {
            TextItem::Glyph { text } => (
                text.clone(),
                ids.get(cut + i).copied().unwrap_or(StyleId::DEFAULT),
            ),
            other => panic!("残りは字だけ: {other:?}"),
        })
        .collect();
    let mut items = all[..cut].to_vec();
    items.push(TextItem::Seam { tail });
    items
}

fn with(mut items: Vec<TextItem>, added: &str) -> Vec<TextItem> {
    items.extend(glyphs(added));
    items
}

/// 既定の見た目と、大きさ 20 の見た目を 1 つ持つ表とその番号。
fn big_style() -> (TextLook, StyleTable, StyleId) {
    let default = TextLook::ukadoc_default();
    let mut table = StyleTable::default();
    let big = table.intern(
        &TextLook {
            height: 20.0,
            ..default.clone()
        },
        &default,
    );
    (default, table, big)
}

/// 分かち書きの配置（見える字の数は `visible`）。
fn segmented(
    items: &[TextItem],
    visible: usize,
    mode: WritingMode,
    limit: i32,
    styles: Option<GlyphStyles<'_>>,
) -> Vec<PositionedLine> {
    LayoutEngine::layout_inner(
        items,
        visible,
        &region(mode, limit),
        mode,
        10.0,
        &FixedMetrics,
        WrapPlan::Segmented(&segment_plan(items)),
        None,
        styles,
    )
}

/// 行ごとの字（行をまたぐ折り返しの位置を見る）。
fn texts(lines: &[PositionedLine]) -> Vec<String> {
    lines
        .iter()
        .map(|l| l.glyphs.iter().map(|g| &*g.text).collect())
        .collect()
}

/// 先頭の `n` 字の（行の番号・行の頭の側の辺・行内の位置・字）。
fn places(lines: &[PositionedLine], n: usize, mode: WritingMode) -> Vec<(usize, f32, f32, String)> {
    lines
        .iter()
        .enumerate()
        .flat_map(|(i, l)| {
            let near = match mode {
                WritingMode::HorizontalTb => l.rect.top,
                WritingMode::VerticalRl => l.rect.right,
                WritingMode::VerticalLr => l.rect.left,
            };
            l.glyphs
                .iter()
                .map(move |g| (i, near, g.inline_pos, g.text.to_string()))
        })
        .take(n)
        .collect()
}

/// 前の台詞の最後の字と足した字が 1 つの塊になる台詞で、足した後にその塊が行末をまたぐ。
#[test]
fn appended_text_that_crosses_the_line_end_does_not_pull_the_previous_glyph() {
    let before = glyphs("今日はいい天");
    for mode in MODES {
        let shown = segmented(&before, 6, mode, 60, None);
        assert_eq!(texts(&shown), ["今日はいい天"], "{mode:?}");

        let after = segmented(
            &with(cut_at(&before, 6, &[]), "気ですね"),
            10,
            mode,
            60,
            None,
        );
        assert_eq!(texts(&after), ["今日はいい天", "気ですね"], "{mode:?}");
        assert_eq!(places(&after, 6, mode), places(&shown, 6, mode), "{mode:?}");

        let joined = segmented(&glyphs(SENTENCE), 10, mode, 60, None);
        assert_eq!(
            texts(&joined),
            ["今日はいい", "天気ですね"],
            "{mode:?}: 境目が無くても字が動かず、境目の働きを確かめられない"
        );
    }
}

/// 塊の途中で切っても、残った字は切る前の行に残る（足した字は幅に数えない）。
#[test]
fn a_chunk_cut_in_the_middle_stays_on_its_line() {
    let all = glyphs(SENTENCE);
    for mode in MODES {
        let shown = segmented(&all, 6, mode, 80, None);
        assert_eq!(texts(&shown), ["今日はいい", "天"], "{mode:?}");

        let cut = cut_at(&all, 6, &[]);
        assert_eq!(segmented(&cut, 6, mode, 80, None), shown, "{mode:?}");

        let after = segmented(&with(cut, "晴れ"), 8, mode, 80, None);
        assert_eq!(texts(&after), ["今日はいい", "天晴れ"], "{mode:?}");
        assert_eq!(places(&after, 6, mode), places(&shown, 6, mode), "{mode:?}");
    }
}

/// どこで切り、どの行の長さでも、残った字は切る前と同じ所にある。
#[test]
fn every_cut_and_line_length_keeps_the_previous_glyphs() {
    let all = glyphs(SENTENCE);
    for mode in MODES {
        for limit in (10..=110).step_by(10) {
            for cut in 0..=all.len() {
                let label = format!("{mode:?}・行の長さ {limit}・{cut} 字で切る");
                let shown = segmented(&all, cut, mode, limit, None);
                let items = cut_at(&all, cut, &[]);
                assert_eq!(segmented(&items, cut, mode, limit, None), shown, "{label}");
                for added in ["", "晴れ", "それから、Goodbye"] {
                    let items = with(items.clone(), added);
                    let visible = cut + clusters(added).count();
                    assert_eq!(
                        places(&segmented(&items, visible, mode, limit, None), cut, mode),
                        places(&shown, cut, mode),
                        "{label}・{added:?} を足す"
                    );
                }
            }
        }
    }
}

/// 切った塊の残りの数を持ち越さず、足した字の最初の塊も自分の幅で折り返す。
#[test]
fn appended_text_after_a_cut_chunk_wraps_by_its_own_chunks() {
    let all = glyphs(SENTENCE);
    for mode in MODES {
        // 「天気で」の後ろの残りは 50。足した塊の幅は 60 で、行頭からなら 80 に収まる。
        let items = with(cut_at(&all, 8, &[]), "ABCDEFGHIJKL");
        assert_eq!(
            texts(&segmented(&items, 20, mode, 80, None)),
            ["今日はいい", "天気で", "ABCDEFGHIJKL"],
            "{mode:?}"
        );
    }
}

/// 残りの字の幅は、足した字の装飾でも既定でもなく、残りの字が持つ装飾で測る。
#[test]
fn the_cut_part_is_measured_with_its_own_look() {
    let (default, table, big) = big_style();
    let mut ids = vec![StyleId::DEFAULT; 8];
    ids.extend([big; 2]);
    let styles = |ids| GlyphStyles {
        table: &table,
        ids,
        default: &default,
    };
    let all = glyphs(SENTENCE);
    // 「天気ですね」は既定の大きさなら 100 に収まり、「すね」が大きいと収まらない。
    for mode in MODES {
        let shown = segmented(&all, 6, mode, 100, Some(styles(&ids)));
        assert_eq!(texts(&shown), ["今日はいい", "天"], "{mode:?}");
        let items = with(cut_at(&all, 6, &ids), "晴れ");
        let after = segmented(&items, 8, mode, 100, Some(styles(&ids[..6])));
        assert_eq!(texts(&after), ["今日はいい", "天晴れ"], "{mode:?}");
        assert_eq!(places(&after, 6, mode), places(&shown, 6, mode), "{mode:?}");
    }
}

/// 同じ行に大きい字を足すと、行は 1 本のまま丈だけが大きい字に合い、前の字は動かない。
#[test]
fn a_bigger_appended_glyph_shares_the_line_and_its_far_edge() {
    let (default, table, big) = big_style();
    let ids = [StyleId::DEFAULT, StyleId::DEFAULT, big];
    let styles = || {
        Some(GlyphStyles {
            table: &table,
            ids: &ids,
            default: &default,
        })
    };
    let before = glyphs("今日");
    let items = with(cut_at(&before, 2, &[]), "晴");
    for (mode, small, large) in [
        (
            WritingMode::HorizontalTb,
            (0.0, 0.0, 20.0, 10.0),
            (0.0, 0.0, 40.0, 20.0),
        ),
        (
            WritingMode::VerticalRl,
            (390.0, 0.0, 400.0, 20.0),
            (380.0, 0.0, 400.0, 40.0),
        ),
        (
            WritingMode::VerticalLr,
            (0.0, 0.0, 10.0, 20.0),
            (0.0, 0.0, 20.0, 40.0),
        ),
    ] {
        let shown = segmented(&before, 2, mode, 100, styles());
        let after = segmented(&items, 3, mode, 100, styles());
        assert_eq!(rects(&shown), [small], "{mode:?}");
        assert_eq!(rects(&after), [large], "{mode:?}");
        assert_eq!(places(&after, 2, mode), places(&shown, 2, mode), "{mode:?}");
    }
}

/// 1 字ずつ折り返す設定では、残りを持つ境目がどこにあっても、無い列と同じ配置になる。
/// 改行と `\_l` の保留・後ろの字の大きさの先読みも境目をまたぐ。
#[test]
fn char_by_char_layout_ignores_seams_everywhere() {
    let (default, table, big) = big_style();
    let ids = [StyleId::DEFAULT, StyleId::DEFAULT, big, StyleId::DEFAULT];
    let mut plain = glyphs("今日");
    plain.extend([newline(), cursor_px(5.0, 40.0), newline()]);
    plain.extend(glyphs("晴れABC"));
    let seam = cut_at(&glyphs("残りの字"), 0, &[]).remove(0);
    for mode in MODES {
        let layout = |items: &[TextItem]| {
            LayoutEngine::layout_inner(
                items,
                7,
                &region(mode, 30),
                mode,
                10.0,
                &FixedMetrics,
                WrapPlan::CharByChar,
                None,
                Some(GlyphStyles {
                    table: &table,
                    ids: &ids,
                    default: &default,
                }),
            )
        };
        let expected = layout(&plain);
        assert!(
            expected.len() >= 3,
            "{mode:?}: 折り返しも改行も起きていない"
        );
        for at in 0..=plain.len() {
            let mut items = plain.clone();
            items.insert(at, seam.clone());
            assert_eq!(layout(&items), expected, "{mode:?}・位置 {at}");
        }
    }
}
