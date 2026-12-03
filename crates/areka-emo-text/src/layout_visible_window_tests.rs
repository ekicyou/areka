use super::test_support::{IMAGE, broken_lines, model_rect, window_for};
use super::{LayoutEngine, VisibleWindow};
use crate::region::TextRegion;
use crate::state::TextItem;
use crate::writing::WritingMode;

/// 領域内に収まる間はあふれ非発火（先頭可視行 0・オフセット 0）。
/// 最新行の下端が validrect.bottom とちょうど一致する境界は「超えていない」
/// （判定は `>`・境界檻）。
#[test]
fn horizontal_within_region_does_not_scroll() {
    // validrect top0/bottom34: 3 行の下端 10/22/34——3 行目はちょうど 34（3 行ちょうどが収まる）。
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(34), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    let window = window_for(&broken_lines(3), &region, WritingMode::HorizontalTb, 10.0);
    assert_eq!(
        window,
        VisibleWindow {
            first_visible_line: 0,
            block_offset: 0.0
        }
    );
}

/// 横書きのあふれは縦スクロール: 1 行超過で先頭可視行が 1 行進み、
/// 内容は上（−y）へ pitch 分オフセットする。行単位＝オフセットは行位置差そのもの。
#[test]
fn horizontal_overflow_scrolls_vertically_by_whole_lines() {
    // 境界 34 は「3 行ちょうどが収まる」値（最小スキップ後の下端が境界ちょうどになり、
    // 最小性を確かめられる）。
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(34), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    // 4 行目の下端 46 > 34 → 1 行スキップで 46-12=34 ≤ 34（最小スキップ檻）。
    let one_over = window_for(&broken_lines(4), &region, WritingMode::HorizontalTb, 10.0);
    assert_eq!(
        one_over,
        VisibleWindow {
            first_visible_line: 1,
            block_offset: -12.0
        }
    );
    // 6 行（最新行下端 70）→ 3 行スキップ（70-36=34）・オフセット −36。
    let three_over = window_for(&broken_lines(6), &region, WritingMode::HorizontalTb, 10.0);
    assert_eq!(
        three_over,
        VisibleWindow {
            first_visible_line: 3,
            block_offset: -36.0
        }
    );
}

/// vertical_rl のあふれは横スクロール: 最新列の左端 < validrect.left で発火し、
/// 内容は右（+x）へオフセットする（古い列が右端から消える——正準表）。
#[test]
fn vertical_rl_overflow_scrolls_content_rightward() {
    // validrect left360/right400。列の左端 390/378/366/354——4 列目 354 < 360。
    let region = TextRegion::resolve(
        &model_rect((None, None), (Some(0), Some(224), Some(360), Some(400))),
        IMAGE,
        WritingMode::VerticalRl,
    );
    assert_eq!(region.start(), (400.0, 0.0));
    let fits = window_for(&broken_lines(3), &region, WritingMode::VerticalRl, 10.0);
    assert_eq!(fits.first_visible_line, 0);
    assert_eq!(fits.block_offset, 0.0);
    let over = window_for(&broken_lines(4), &region, WritingMode::VerticalRl, 10.0);
    assert_eq!(
        over,
        VisibleWindow {
            first_visible_line: 1,
            block_offset: 12.0
        }
    );
}

/// vertical_lr のあふれは横スクロール: 最新列の右端 > validrect.right で発火し、
/// 内容は左（−x）へオフセットする（正準表）。
#[test]
fn vertical_lr_overflow_scrolls_content_leftward() {
    // validrect left0/right40。列の右端 10/22/34/46——4 列目 46 > 40。
    let region = TextRegion::resolve(
        &model_rect((None, None), (Some(0), Some(224), Some(0), Some(40))),
        IMAGE,
        WritingMode::VerticalLr,
    );
    let fits = window_for(&broken_lines(3), &region, WritingMode::VerticalLr, 10.0);
    assert_eq!(fits.first_visible_line, 0);
    assert_eq!(fits.block_offset, 0.0);
    let over = window_for(&broken_lines(4), &region, WritingMode::VerticalLr, 10.0);
    assert_eq!(
        over,
        VisibleWindow {
            first_visible_line: 1,
            block_offset: -12.0
        }
    );
}

/// 空の行列は既定窓（先頭 0・オフセット 0）——失敗経路なしの純関数。
#[test]
fn empty_lines_yield_default_window() {
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(34), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    let window = LayoutEngine::visible_window(&[], &region, WritingMode::HorizontalTb);
    assert_eq!(
        window,
        VisibleWindow {
            first_visible_line: 0,
            block_offset: 0.0
        }
    );
}

/// 全行超過（どこまでスキップしても最新行が収まらない）は最新行へ飽和する
/// （最新行は常に可視・行を失わない縮退規則）。
#[test]
fn all_lines_overflowing_saturates_to_newest_line() {
    // font 50 → pitch 52・行下端 50/102/154 は全て validrect.bottom 40 超過。
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(40), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    let window = window_for(&broken_lines(3), &region, WritingMode::HorizontalTb, 50.0);
    assert_eq!(
        window,
        VisibleWindow {
            first_visible_line: 2,
            block_offset: -104.0
        }
    );
    // 1 行だけで領域より厚い場合も先頭 0・オフセット 0（それ以上戻せない）。
    let single = window_for(&broken_lines(1), &region, WritingMode::HorizontalTb, 50.0);
    assert_eq!(
        single,
        VisibleWindow {
            first_visible_line: 0,
            block_offset: 0.0
        }
    );
}

/// ratio 付き改行の端数行送り（pitch 15 × 0.5 = 7.5）でもオフセットは
/// 実際の行位置差＝端数そのもの（整数量子化しない・端数檻）。
/// `pitch = font + 行間 2` では ratio 0.5 が端数を生むのは pitch が奇数のとき
/// ＝font が奇数のときなので、font 13（pitch 15・送り 7.5）を使う。
#[test]
fn fractional_ratio_feed_scrolls_by_fractional_line_distance() {
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(30), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    // font 13 → pitch 15（13 + 行間 2）。ratio 0.5 区切り 4 行:
    // 上端 0/7.5/15/22.5・下端 13/20.5/28/35.5——最新行 35.5 > 30。
    let items = [
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 0.5 },
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 0.5 },
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 0.5 },
        TextItem::glyph("あ"),
    ];
    let window = window_for(&items, &region, WritingMode::HorizontalTb, 13.0);
    assert_eq!(
        window,
        VisibleWindow {
            first_visible_line: 1,
            block_offset: -7.5
        }
    );
}

/// 末尾の保留改行はあふれ判定に参加しない（内容ビューボックスを増やさない）。
/// 満杯 3 行（ちょうど収まる）＋trailing `\n` → 保留のまま
/// 蒸発しあふれ不発火（`first_visible_line=0`）。`layout_wrap_tests.rs` の
/// `materialized_newline_near_full_triggers_overflow`（実体化後発火）と対を成す。
#[test]
fn trailing_pending_newline_does_not_trigger_overflow() {
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(34), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    // 3 行（下端 10/22/34——ちょうど収まる）＋末尾改行は保留のまま蒸発＝空 4 行目を
    // 開かないためあふれ入力に現れない。
    let mut items = broken_lines(3);
    items.push(TextItem::LineBreak { ratio: 1.0 });
    let window = window_for(&items, &region, WritingMode::HorizontalTb, 10.0);
    assert_eq!(
        window,
        VisibleWindow {
            first_visible_line: 0,
            block_offset: 0.0
        },
        "保留改行はあふれ判定に不参加（スクロール不発火）"
    );
}

/// 送り量の原点は描画範囲の開始側であり、最初の行の開始側ではない。
///
/// 相方側バルーンと同じ幾何（上端 40・下端 133＝丈 93・`font_height` 28 → 行送り 30）で
/// 2 つの入力を並べる。先に置く対照は冒頭に空きが無い入力で、原点をどちらに取っても同じ値に
/// なる。後に置くのが台詞冒頭の `\n[150]`（＝`LineBreak { ratio: 1.5 }`）で 45 の空きが先に
/// 立つ入力。
#[test]
fn leading_gap_scrolls_from_region_start_not_from_first_line() {
    let region = TextRegion::resolve(
        &model_rect(
            (Some(0), Some(40)),
            (Some(40), Some(133), Some(0), Some(400)),
        ),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    assert_eq!(region.start(), (0.0, 40.0));
    // 対照: 空きは 1 行目と 2 行目の間に在る。1 行目 40..68・
    // 2 行目 85..113・3 行目 115..143——最新行の下端 143 > 133 であふれ、1 行スキップで
    // 143 − 45 = 98 ≤ 133。`near(lines[0])` が描画範囲の開始側 40 と一致するため、
    // 原点をどちらに取っても同じ値になる。
    let without_gap = [
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 1.5 },
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 1.0 },
        TextItem::glyph("あ"),
    ];
    let control = window_for(&without_gap, &region, WritingMode::HorizontalTb, 28.0);
    assert_eq!(
        control,
        VisibleWindow {
            first_visible_line: 1,
            block_offset: -45.0
        },
        "冒頭の空きが無い入力は従来どおりの値（原点の直しで動かない）"
    );
    // 冒頭の空き 1.5 行（45）＋明示改行で 3 行（折返しは本題でないので
    // 明示改行で足りる）。1 行目 85..113・2 行目 115..143・3 行目 145..173——最新行の
    // 下端 173 > 133 であふれる。原点を描画範囲の開始側 40 に取ると 0 行スキップ・
    // オフセット −45（空きだけを送る）で 3 行とも 40／70／100..130 に収まる。原点が
    // 最初の行の開始側 85 だと空きは候補に入らず「2 行スキップ・−60」＝最新の 1 行だけになる。
    let with_gap = [
        TextItem::LineBreak { ratio: 1.5 },
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 1.0 },
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 1.0 },
        TextItem::glyph("あ"),
    ];
    let window = window_for(&with_gap, &region, WritingMode::HorizontalTb, 28.0);
    assert_eq!(
        window,
        VisibleWindow {
            first_visible_line: 0,
            block_offset: -45.0
        },
        "冒頭の空きが最初に送られ、収まる行はすべて見える（症状 F の再現）"
    );
}

/// vertical_rl でも原点は描画範囲の開始側（＝右辺）——原点の符号の檻。
///
/// 正規化ブロック座標（行送り方向が正）は `−x` ゆえ、描画範囲の開始側は `−region.start().0`。
/// 横書きの檻と同じ寸法を右辺基準へ写す: 開始側 x=400（＝正規化 −400）・
/// validrect.left 307（＝正規化の遠端 −307・丈 93）・行送り 30。冒頭の空き 45 で
/// 1 列目 327..355・2 列目 297..325・3 列目 267..295——最新列の左端 267 < 307 であふれる。
/// 原点を −400 に取ると 0 列スキップ・オフセット +45（内容が右へ＝正準表）。
/// 原点を最初の列の開始側に取る実装は「2 列スキップ・+60」＝最新の 1 列だけを返し、赤になる。
#[test]
fn vertical_rl_leading_gap_scrolls_from_region_start() {
    let region = TextRegion::resolve(
        &model_rect((None, None), (Some(0), Some(224), Some(307), Some(400))),
        IMAGE,
        WritingMode::VerticalRl,
    );
    assert_eq!(region.start(), (400.0, 0.0));
    let with_gap = [
        TextItem::LineBreak { ratio: 1.5 },
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 1.0 },
        TextItem::glyph("あ"),
        TextItem::LineBreak { ratio: 1.0 },
        TextItem::glyph("あ"),
    ];
    let window = window_for(&with_gap, &region, WritingMode::VerticalRl, 28.0);
    assert_eq!(
        window,
        VisibleWindow {
            first_visible_line: 0,
            block_offset: 45.0
        },
        "縦書きでも冒頭の空きが最初に送られる（オフセットの符号は行送り方向の逆＝右へ）"
    );
}

/// 位置が有限でなくなる保留の改行（`\n[3e38]`×10＋字・`\n[-3e38]`×20＋字）でも、
/// 見える窓の `block_offset` は有限（送りを捨てた行は書き始めの位置に残る）。
#[test]
fn non_finite_pending_newline_keeps_block_offset_finite() {
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(34), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    let mut items = vec![TextItem::glyph("あ")];
    items.extend(std::iter::repeat_n(TextItem::LineBreak { ratio: 3e38 }, 10));
    items.push(TextItem::glyph("あ"));
    items.extend(std::iter::repeat_n(
        TextItem::LineBreak { ratio: -3e38 },
        20,
    ));
    items.push(TextItem::glyph("あ"));
    let window = window_for(&items, &region, WritingMode::HorizontalTb, 10.0);
    assert!(window.block_offset.is_finite(), "{window:?}");
    assert_eq!(
        window.block_offset, 0.0,
        "3 行とも書き始めの位置＝あふれない"
    );
}

/// 既定の計測器は字のインクを em の箱いっぱいと答え、配置した行のインクの欄は横書きでも縦書きでも 0。
#[test]
fn default_metrics_ink_is_zero_and_lines_carry_zero_ink_fields() {
    use super::{FixedMetrics, GlyphInk, GlyphMetrics};
    use crate::look::TextLook;
    use crate::region::TextRegion;
    use crate::state::TextItem;

    let ink = FixedMetrics.horizontal_ink("あ", 12.0);
    assert_eq!(
        ink,
        GlyphInk {
            baseline: 12.0,
            ink_top: 0.0,
            ink_bottom: 12.0
        }
    );
    let look = TextLook {
        height: 20.0,
        ..TextLook::ukadoc_default()
    };
    assert_eq!(
        FixedMetrics.horizontal_ink_styled("あ", &look),
        FixedMetrics.horizontal_ink("あ", 20.0)
    );

    let items = [TextItem::glyph("あ"), TextItem::glyph("い")];
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        let region = TextRegion::resolve(
            &model_rect((Some(0), Some(0)), (Some(0), Some(34), Some(0), Some(400))),
            IMAGE,
            mode,
        );
        let lines = super::test_support::layout_all(&items, &region, mode, 10.0);
        assert!(!lines.is_empty());
        for line in &lines {
            assert_eq!(line.ink_overhang, 0.0);
            assert_eq!(line.ink_top_inset, 0.0);
        }
    }
}

/// `g` だけが基線より 3 下へインクを持ち、インクの上端が em の 4 分の 1 だけ下にある計測器。
struct DescenderG;

impl super::GlyphMetrics for DescenderG {
    fn advance(&self, text: &str, font_height: f32) -> f32 {
        super::FixedMetrics.advance(text, font_height)
    }

    fn line_pitch(&self, font_height: f32) -> f32 {
        super::FixedMetrics.line_pitch(font_height)
    }

    fn line_box_height(&self, font_height: f32) -> f32 {
        super::FixedMetrics.line_box_height(font_height)
    }

    fn horizontal_ink(&self, text: &str, font_height: f32) -> super::GlyphInk {
        if text == "g" {
            super::GlyphInk {
                baseline: font_height,
                ink_top: font_height / 4.0,
                ink_bottom: font_height + 3.0,
            }
        } else {
            super::FixedMetrics.horizontal_ink(text, font_height)
        }
    }
}

fn lines_with(
    text_lines: &[&str],
    mode: WritingMode,
    metrics: &dyn super::GlyphMetrics,
) -> Vec<super::PositionedLine> {
    let mut items = Vec::new();
    for (i, line) in text_lines.iter().enumerate() {
        if i > 0 {
            items.push(TextItem::LineBreak { ratio: 1.0 });
        }
        items.extend(areka_sakura::cluster::clusters(line).map(TextItem::glyph));
    }
    let visible = items
        .iter()
        .filter(|i| matches!(i, TextItem::Glyph { .. }))
        .count();
    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(400), Some(0), Some(400))),
        IMAGE,
        mode,
    );
    LayoutEngine::layout(
        &items,
        visible,
        &region,
        mode,
        10.0,
        metrics,
        super::WrapPlan::CharByChar,
    )
}

fn ink_fields(lines: &[super::PositionedLine]) -> Vec<(f32, f32)> {
    lines
        .iter()
        .map(|l| (l.ink_overhang, l.ink_top_inset))
        .collect()
}

/// 横書きの行のインクの欄は、行の基線と字ごとの下がり・インクの上端から組む。`g` を含む行だけ下へはみ出す。
#[test]
fn horizontal_lines_carry_the_ink_of_their_glyphs() {
    let lines = lines_with(
        &["あ", "g", "あ", "あg"],
        WritingMode::HorizontalTb,
        &DescenderG,
    );
    assert_eq!(
        ink_fields(&lines),
        vec![(0.0, 0.0), (3.0, 2.5), (0.0, 0.0), (3.0, 0.0)]
    );
}

/// 既定の計測器ではインクの欄は全行 0。
#[test]
fn default_metrics_leave_every_line_without_ink() {
    let lines = lines_with(
        &["あ", "g", "あ", "あg"],
        WritingMode::HorizontalTb,
        &super::FixedMetrics,
    );
    assert!(ink_fields(&lines).iter().all(|&f| f == (0.0, 0.0)));
}

/// 縦書きの 2 方向ではインクの欄を埋めない。
#[test]
fn vertical_lines_leave_the_ink_fields_zero() {
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let lines = lines_with(&["g", "あg"], mode, &DescenderG);
        assert_eq!(lines.len(), 2, "{mode:?}");
        assert!(
            ink_fields(&lines).iter().all(|&f| f == (0.0, 0.0)),
            "{mode:?}"
        );
    }
}

/// 太字の見た目でだけ `g` が下へはみ出す計測器（見た目なしの問いはインク 0）。
struct BoldDescender;

impl super::GlyphMetrics for BoldDescender {
    fn advance(&self, text: &str, font_height: f32) -> f32 {
        super::FixedMetrics.advance(text, font_height)
    }

    fn line_pitch(&self, font_height: f32) -> f32 {
        super::FixedMetrics.line_pitch(font_height)
    }

    fn line_box_height(&self, font_height: f32) -> f32 {
        super::FixedMetrics.line_box_height(font_height)
    }

    fn horizontal_ink_styled(&self, text: &str, look: &crate::look::TextLook) -> super::GlyphInk {
        if look.bold {
            DescenderG.horizontal_ink(text, look.height)
        } else {
            self.horizontal_ink(text, look.height)
        }
    }
}

/// 字のインクは送り幅と同じ分け方で問う: 既定の番号の字は見た目なし、それ以外は見た目込み。
#[test]
fn ink_is_queried_with_the_same_look_as_the_advance() {
    use super::GlyphMetrics;
    use crate::look::{GlyphStyles, StyleId, StyleTable, TextLook};

    let region = TextRegion::resolve(
        &model_rect((Some(0), Some(0)), (Some(0), Some(400), Some(0), Some(400))),
        IMAGE,
        WritingMode::HorizontalTb,
    );
    let default = TextLook {
        height: 10.0,
        ..TextLook::ukadoc_default()
    };
    let mut table = StyleTable::default();
    let bold = table.intern(
        &TextLook {
            bold: true,
            ..default.clone()
        },
        &default,
    );
    assert_ne!(bold, StyleId::DEFAULT);
    assert_eq!(
        BoldDescender.horizontal_ink_styled("g", &default),
        BoldDescender.horizontal_ink("g", 10.0)
    );
    let ids = [StyleId::DEFAULT, bold];
    let items = [
        TextItem::glyph("g"),
        TextItem::LineBreak { ratio: 1.0 },
        TextItem::glyph("g"),
    ];
    let lines = LayoutEngine::layout_inner(
        &items,
        2,
        &region,
        WritingMode::HorizontalTb,
        10.0,
        &BoldDescender,
        super::WrapPlan::CharByChar,
        None,
        Some(GlyphStyles {
            table: &table,
            ids: &ids,
            default: &default,
        }),
    );
    assert_eq!(ink_fields(&lines), vec![(0.0, 0.0), (3.0, 2.5)]);
}

/// 字のインクの上端が em の上端から 4 下にある計測器。`g` は基線より 3 下まで、`q` は 2.5 下まで、
/// `j` は 14 下までインクを持ち、`^` と `~` はインクの上端が浅い（1 下・3 下）。
struct Inked;

impl super::GlyphMetrics for Inked {
    fn advance(&self, text: &str, font_height: f32) -> f32 {
        super::FixedMetrics.advance(text, font_height)
    }

    fn line_pitch(&self, font_height: f32) -> f32 {
        super::FixedMetrics.line_pitch(font_height)
    }

    fn line_box_height(&self, font_height: f32) -> f32 {
        super::FixedMetrics.line_box_height(font_height)
    }

    fn horizontal_ink(&self, text: &str, font_height: f32) -> super::GlyphInk {
        let (ink_top, below) = match text {
            "g" => (4.0, 3.0),
            "q" => (4.0, 2.5),
            "j" => (4.0, 14.0),
            "^" => (1.0, 0.0),
            "~" => (3.0, 0.0),
            _ => (4.0, 0.0),
        };
        super::GlyphInk {
            baseline: font_height,
            ink_top,
            ink_bottom: font_height + below,
        }
    }
}

/// 3 行ちょうどが収まる境界（上端 0・下端 `bottom`）の横書きの領域。
fn three_line_region(bottom: i32) -> TextRegion {
    TextRegion::resolve(
        &model_rect(
            (Some(0), Some(0)),
            (Some(0), Some(bottom), Some(0), Some(400)),
        ),
        IMAGE,
        WritingMode::HorizontalTb,
    )
}

fn window_of(text_lines: &[&str], region: &TextRegion) -> VisibleWindow {
    let lines = lines_with(text_lines, WritingMode::HorizontalTb, &Inked);
    LayoutEngine::visible_window(&lines, region, WritingMode::HorizontalTb)
}

/// 最下行のインクが境界を 3 越え、最上行のインクの上端に 4 の余地があれば、見える窓全体を 3 上へ寄せる。
#[test]
fn bottom_row_ink_past_the_boundary_slides_the_whole_window_up() {
    let region = three_line_region(34);
    assert_eq!(
        window_of(&["あ", "あ", "g"], &region),
        VisibleWindow {
            first_visible_line: 0,
            block_offset: -3.0
        }
    );
    // 行の矩形であふれて 1 行送った窓にも、インクの分の寄せを足す。
    assert_eq!(
        window_of(&["あ", "あ", "あ", "g"], &region),
        VisibleWindow {
            first_visible_line: 1,
            block_offset: -15.0
        }
    );
}

/// 端数の越えの寄せは描く拡大率の装置の画素へ切り上げ、最上行の余地もその切り上げた量で確かめる。
#[test]
fn slide_is_rounded_up_to_device_pixels_and_the_top_room_is_checked_with_that_amount() {
    use crate::region::ScaleContract;

    let region = three_line_region(34);
    let lines = lines_with(&["~", "あ", "q"], WritingMode::HorizontalTb, &Inked);
    let at = |k| {
        LayoutEngine::visible_window_scaled(
            &lines,
            &region,
            WritingMode::HorizontalTb,
            &ScaleContract::new(k, None),
        )
    };
    let window = |first_visible_line, block_offset| VisibleWindow {
        first_visible_line,
        block_offset,
    };
    // 越え 2.5・余地 3: 拡大率 1.0 は 3 画素、2.0 は 5 画素（2.5）寄せる。
    assert_eq!(at(1.0), window(0, -3.0));
    assert_eq!(at(2.0), window(0, -2.5));
    // 1.25 は 3.125 画素を 4 画素（3.2）へ切り上げると余地 3 を越えるので、寄せずに 1 行送る。
    assert_eq!(at(1.25), window(1, -12.0));
    assert_eq!(
        LayoutEngine::visible_window(&lines, &region, WritingMode::HorizontalTb),
        at(1.0)
    );
}

/// 寄せると最上行の浅いインクの上端が境界の上に出るなら、寄せずに 1 行送る。
#[test]
fn slide_that_would_push_the_top_row_ink_out_advances_one_line_instead() {
    let region = three_line_region(34);
    assert_eq!(
        window_of(&["^", "あ", "g"], &region),
        VisibleWindow {
            first_visible_line: 1,
            block_offset: -12.0
        }
    );
}

/// 1 行送った位置でもインクが境界を越えるなら、その位置の最上行の余地で寄せ直す。
#[test]
fn after_advancing_the_slide_is_measured_again_at_the_new_position() {
    let region = three_line_region(34);
    // `j` の下端は 34 + 14 = 48。行 0 の `^` は余地 1 で寄せきれず、行 1 へ送ると 48 − 12 = 36 で
    // まだ 2 越える。行 1 の `あ` の余地 4 で寄せる。
    assert_eq!(
        window_of(&["^", "あ", "j"], &region),
        VisibleWindow {
            first_visible_line: 1,
            block_offset: -14.0
        }
    );
}

/// インクが境界の内側か境界ちょうどなら、寄せも送りも起きない。
#[test]
fn ink_inside_or_on_the_boundary_neither_slides_nor_advances() {
    let unchanged = VisibleWindow {
        first_visible_line: 0,
        block_offset: 0.0,
    };
    assert_eq!(window_of(&["あ", "g"], &three_line_region(34)), unchanged);
    assert_eq!(
        window_of(&["g", "あ", "あ"], &three_line_region(34)),
        unchanged
    );
    assert_eq!(
        window_of(&["あ", "あ", "g"], &three_line_region(37)),
        unchanged,
        "インクの下端 37 が境界 37 ちょうど"
    );
}

/// 既定の計測器では、同じ台詞でも今の数え方の窓のまま。
#[test]
fn default_metrics_keep_the_line_rect_window() {
    let region = three_line_region(34);
    for (text, expected) in [
        (&["あ", "あ", "g"][..], (0, 0.0)),
        (&["^", "あ", "j"][..], (0, 0.0)),
        (&["あ", "あ", "あ", "g"][..], (1, -12.0)),
    ] {
        let lines = lines_with(text, WritingMode::HorizontalTb, &super::FixedMetrics);
        assert_eq!(
            LayoutEngine::visible_window(&lines, &region, WritingMode::HorizontalTb),
            VisibleWindow {
                first_visible_line: expected.0,
                block_offset: expected.1
            },
            "{text:?}"
        );
    }
}

/// 縦書きの 2 方向はインクの欄が在っても窓を変えない。
#[test]
fn vertical_windows_ignore_the_ink_fields() {
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let region = TextRegion::resolve(
            &model_rect((None, None), (Some(0), Some(224), Some(366), Some(400))),
            IMAGE,
            mode,
        );
        let mut lines = super::test_support::layout_all(&broken_lines(3), &region, mode, 10.0);
        let before = LayoutEngine::visible_window(&lines, &region, mode);
        for line in &mut lines {
            line.ink_overhang = 50.0;
            line.ink_top_inset = 0.0;
        }
        assert_eq!(
            LayoutEngine::visible_window(&lines, &region, mode),
            before,
            "{mode:?}"
        );
    }
}

/// 寄せた量は送りの量に入り、字の当たりの位置も同じ量だけ上へ動く。
#[test]
fn slide_moves_the_glyph_hit_cells_by_the_same_amount() {
    use crate::choice::glyph_cells;
    use crate::region::ScaleContract;
    use crate::viewbox::ScrollPlanner;

    let region = three_line_region(34);
    let lines = lines_with(&["あ", "あ", "g"], WritingMode::HorizontalTb, &Inked);
    let window = LayoutEngine::visible_window(&lines, &region, WritingMode::HorizontalTb);
    for k in [1.0, 2.0] {
        let contract = ScaleContract::new(k, None);
        let committed = ScrollPlanner::new()
            .resolve_position(window.block_offset, &contract)
            .committed;
        let slid = glyph_cells(
            &lines,
            &[],
            WritingMode::HorizontalTb,
            &region,
            committed,
            &contract,
        );
        let still = glyph_cells(
            &lines,
            &[],
            WritingMode::HorizontalTb,
            &region,
            0,
            &contract,
        );
        assert_eq!(slid.len(), 3);
        for (s, u) in slid.iter().zip(&still) {
            assert_eq!(s.top - u.top, -3.0 * k, "k={k}");
            assert_eq!(s.left, u.left);
        }
    }
}

/// 寄せは自動の追従の窓にだけ入る。手動の送りの位置は行の上端で決め、新しい側の端まで戻ると
/// 自動の窓（寄せた窓）に戻る。
#[test]
fn manual_scroll_positions_are_not_slid_and_returning_to_auto_restores_the_slide() {
    use crate::region::ScaleContract;
    use crate::scroll_marker::{PlaceScroll, ScrollDir, window_for};

    let region = three_line_region(34);
    let unit = &ScaleContract::new(1.0, None);
    let at = |first_visible_line, block_offset| VisibleWindow {
        first_visible_line,
        block_offset,
    };

    let lines = lines_with(&["あ", "あ", "あ", "g"], WritingMode::HorizontalTb, &Inked);
    let mut scroll = PlaceScroll::default();
    let mode = WritingMode::HorizontalTb;
    assert_eq!(
        window_for(&lines, &region, mode, &mut scroll, unit).0,
        at(1, -15.0)
    );
    scroll.step(ScrollDir::Older, 2);
    assert_eq!(
        window_for(&lines, &region, mode, &mut scroll, unit).0,
        at(0, 0.0)
    );
    scroll.step(ScrollDir::Newer, 2);
    assert_eq!(
        window_for(&lines, &region, mode, &mut scroll, unit).0,
        at(1, -15.0)
    );

    // 寄せきれず 1 行送った台詞では、その 1 つ手前の手動の位置は寄せない（最下行のインクは欠ける）。
    let lines = lines_with(&["^", "あ", "g"], mode, &Inked);
    let mut scroll = PlaceScroll::default();
    assert_eq!(
        window_for(&lines, &region, mode, &mut scroll, unit).0,
        at(1, -12.0)
    );
    scroll.step(ScrollDir::Older, 1);
    assert_eq!(
        window_for(&lines, &region, mode, &mut scroll, unit).0,
        at(0, 0.0)
    );
}
