//! # segment_seam_tests — 書き足しの境目で塊を切る檻（純粋層・兄弟テスト）
//!
//! 書き足しても前の台詞の塊が変わらないこと、塊の途中で切っても残った字の塊の長さが切る前と
//! 同じこと、[`BreakMemo`] の答えがどの時点でも [`segment_plan`] と同じことを確かめる。
//!
//! [`super`]（`segment.rs`）の子モジュールとして接続してある。

use super::*;
use crate::look::StyleId;
use crate::state::CursorCoord;

/// 文字列を `TextItem::Glyph` 列へ（クラスタの定義点で切る）。
fn glyphs(s: &str) -> Vec<TextItem> {
    areka_sakura::cluster::clusters(s)
        .map(TextItem::glyph)
        .collect()
}

fn br() -> TextItem {
    TextItem::LineBreak { ratio: 1.0 }
}

fn cursor() -> TextItem {
    TextItem::CursorMove {
        x: CursorCoord::Omitted,
        y: CursorCoord::Omitted,
    }
}

/// `cut` を切った字の残りとして持つ境目。
fn seam(cut: &[TextItem]) -> TextItem {
    TextItem::Seam {
        tail: cut
            .iter()
            .map(|item| match item {
                TextItem::Glyph { text } => (text.clone(), StyleId::DEFAULT),
                other => panic!("残りは字だけ: {other:?}"),
            })
            .collect(),
    }
}

fn seg(start: usize, len: usize) -> Segment {
    Segment { start, len }
}

/// `text` を区切った塊を、通し番号 `base` から始まる塊として返す。
fn alone(text: &str, base: usize) -> Vec<Segment> {
    segment_plan(&glyphs(text))
        .segments()
        .iter()
        .map(|s| seg(base + s.start, s.len))
        .collect()
}

const SENTENCES: [&str; 6] = [
    "今日はいい天気ですね明日も晴れるといいな",
    "Windowsの設定をHello, world!と書いてABC123にする",
    "「選択肢」その一、ふたつめ…（最後）です。",
    "か\u{309A}き\u{309A}く\u{309A}の話をか\u{309A}して",
    "カタカナのテスト",
    "あ",
];

// ── 書き足しても前の字の塊が変わらない ──

#[test]
fn appending_after_a_seam_keeps_the_previous_chunks() {
    for (before, added) in [
        ("今日はいい天", "気ですね"),
        ("明日も晴れ", "るといいな"),
        ("Windowsの設", "定をABC123にする"),
        ("これで終わり", "。」と言った"),
    ] {
        let mut items = glyphs(before);
        let kept = items.len();
        items.push(seam(&[]));
        items.extend(glyphs(added));

        let mut expected = alone(before, 0);
        expected.extend(alone(added, kept));
        assert_eq!(
            segment_plan(&items).segments(),
            expected,
            "{before:?} + {added:?}"
        );
        assert_ne!(
            alone(&format!("{before}{added}"), 0),
            expected,
            "{before:?} + {added:?}: 境目が無くても塊が同じで、境目の働きを確かめられない"
        );
    }
}

/// 境目が列の最後にあるだけの間は、境目の無い列と同じ区切り。
#[test]
fn a_seam_at_the_end_changes_nothing() {
    for s in SENTENCES {
        let mut items = glyphs(s);
        items.push(seam(&[]));
        assert_eq!(segment_plan(&items).segments(), alone(s, 0), "{s:?}");
    }
}

// ── 塊の途中で切っても、残った字の塊の長さが変わらない ──

#[test]
fn a_chunk_cut_in_the_middle_keeps_its_length_before_the_cut() {
    // 「今日は｜いい｜天気ですね」を「天」の後ろで切り、「晴れ」を書き足す。
    let all = glyphs("今日はいい天気ですね");
    assert_eq!(
        segment_plan(&all).segments(),
        [seg(0, 3), seg(3, 2), seg(5, 5)]
    );
    let mut items = all[..6].to_vec();
    items.push(seam(&all[6..]));
    items.extend(glyphs("晴れ"));
    assert_eq!(
        segment_plan(&items).segments(),
        [seg(0, 3), seg(3, 2), seg(5, 5), seg(6, 2)]
    );
}

/// どこで切っても、残った字で始まる塊は切る前と同じ長さで、切った字だけの塊は現れず、
/// 書き足した字は残した字の次の番号から区切られる。
#[test]
fn every_cut_keeps_the_chunks_that_start_in_the_kept_glyphs() {
    let added = "それから、Goodbye";
    for s in SENTENCES {
        let all = glyphs(s);
        for cut in 0..=all.len() {
            let mut items = all[..cut].to_vec();
            items.push(seam(&all[cut..]));
            let mut expected = alone(s, 0);
            expected.retain(|seg| seg.start < cut);
            assert_eq!(segment_plan(&items).segments(), expected, "{s:?}・{cut}");

            items.extend(glyphs(added));
            expected.extend(alone(added, cut));
            assert_eq!(
                segment_plan(&items).segments(),
                expected,
                "{s:?}・{cut}・書き足した後"
            );
        }
    }
}

// ── 覚えの答えは、どの時点でも全部を区切った結果と同じ ──

/// 境目の前後の並び: 1 つずつ届けるので、最後が境目の時点も通る。境目の次は、書き足した字・
/// 改行か `\_l`・別の境目のどれか。
#[test]
fn memo_agrees_with_segment_plan_around_seams() {
    for s in SENTENCES {
        let all = glyphs(s);
        for cut in 0..=all.len() {
            let mut items = glyphs("前の行");
            items.push(br());
            items.extend_from_slice(&all[..cut]);
            items.push(seam(&all[cut..]));
            items.extend(glyphs("足すABC。"));
            items.push(seam(&[]));
            items.extend_from_slice(&all[..cut]);
            items.push(seam(&all[cut..]));
            items.push(if cut % 2 == 0 { br() } else { cursor() });
            items.extend(glyphs("次の行"));

            for steps in [&[1][..], &[5, 1, 7, 2]] {
                let mut memo = BreakMemo::default();
                let mut k = 0;
                for &step in steps.iter().cycle() {
                    if k == items.len() {
                        break;
                    }
                    k = (k + step).min(items.len());
                    assert_eq!(
                        memo.plan(0, &items[..k]),
                        &segment_plan(&items[..k]),
                        "{s:?}・{cut}・刻み {steps:?}・k = {k}"
                    );
                }
            }
        }
    }
}
