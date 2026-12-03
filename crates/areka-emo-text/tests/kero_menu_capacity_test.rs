//! # kero_menu_capacity_test — 実物バルーン × メニュー 3 台本の容量テスト
//!
//! 相方（エモ）側バルーンのダブルクリックメニューで先頭の選択肢が描かれない症状は、行送りが旧式の
//! `ceil(font.height × 1.25)` ＝ 35 で 3 行目の下端 138 が文字描画範囲の下端 133 をあふれ、
//! あふれ判定が 1 行ぶんスクロールを返していたことによる。正典の行送り（`font.height + 行間` ＝ 30）で
//! その症状が二度と起きないことを、実物の資産と実経路（実 `descript.txt` ＋面別上書き層 →
//! `ResolvedBalloonText::resolve` → 実 `menu.pasta` の選択肢 3 台本 → パーサー・`areka_sakura::compile` →
//! `TextLayerState::apply_cue` → `LayoutEngine::layout`／`visible_window`）で固定する。
//! GPU も実窓も要らない（DirectWrite の factory だけを使う）。
//!
//! 実物のジオメトリ（`shipped_fixture_region_test.rs` が別途固定）: 文字描画範囲 (24,40)-(240,133)。
//! 折返し基準（`wordwrappoint.x`）は基層の `-34` を継いで 254 で、描画範囲の右端 240 の外にあるため
//! 実効の折返し位置は 240。フォントは `Yu Gothic UI`・`font.height,28` → 行送り 30（28 ＋ 行間 2）。
//!
//! 行の矩形は「上端＝行送り軸の位置・下端＝上端＋`font.height`」（`layout_scan.rs` の `finish_line`）。
//! 行の上端は 40 → 70 → 100、下端は 68 → 98 → 128 で、3 行目の下端 128 は 133 の内ゆえあふれない。
//! 旧式の 35 だと 3 行目の上端は 110・下端 138 でありあふれる
//! （対照テスト `legacy_pitch_metrics_reproduces_the_dropped_first_line`）。

#[path = "support/mod.rs"]
mod support;

use dola::time::testing::ms;
use support::fixture::{
    assert_real_font_present, balloon_metrics, command_cues, emo2_balloon_root, menu_script,
    state_of,
};

use areka_emo_text::actor::ResolvedBalloonText;
use areka_emo_text::draw::DWriteMetrics;
use areka_emo_text::layout::{GlyphMetrics, LayoutEngine, PositionedLine, WrapPlan};
use areka_emo_text::region::TextRegion;
use areka_emo_text::segment::{SegmentPlan, segment_plan};
use areka_emo_text::state::{TextItem, TextLayerState};
use areka_emo_text::writing::WritingMode;
use areka_parsers::balloon::BalloonModel;
use areka_sakura::contract::ActorKey;

/// 相方（エモ）側バルーンの面別上書き層（scope 1・`balloonk0.png` 288×203 向け）。
const KERO_OVERLAY: &str = "balloonk0s.txt";
/// 本体（さくら）側バルーンの面別上書き層（scope 0・`balloons0.png` 400×224 向け）。
const SAKURA_OVERLAY: &str = "balloons0s.txt";
/// 相方側バルーン画像の原寸（image px）。
const KERO_IMAGE_SIZE: (u32, u32) = (288, 203);
/// 本体側バルーン画像の原寸（image px）。
const SAKURA_IMAGE_SIZE: (u32, u32) = (400, 224);

/// 相方側の文字描画範囲の下端（image px）＝あふれ判定の境界。
const KERO_BOTTOM: f32 = 133.0;
/// 相方側の文字描画範囲の右端（image px）＝行内軸の絶対上限（hard）。
const KERO_RIGHT: f32 = 240.0;
/// 実物の `font.height`（image px）。
const FONT_HEIGHT: f32 = 28.0;
/// 正典の行送りピッチ（`font.height + 行間 2`）。
const PITCH: f32 = 30.0;
/// 書字開始点（相方側・image px）。
const KERO_START: (f32, f32) = (24.0, 40.0);

/// 2 層（`descript.txt` 基層＋面別上書き層）をマージした `BalloonModel`（本番と同じ規約で読む）。
fn merged_model(overlay: &str) -> BalloonModel {
    support::fixture::merged_model(&emo2_balloon_root(), Some(overlay))
}

// ══ 実台本（menu.pasta の 3 本の選択肢台本） ═════════════════════════════════════════════

/// 実 `menu.pasta` の選択肢 3 台本を、見出しの語（`＊<名前>`）で指す（行番号で指さない）。
/// 本文は直後の `　　　エモ：＠通常　<さくらスクリプト>` 行で、最初の ASCII `\` 以降が純さくらスクリプト断片になる。
const MENU_HEADINGS: [&str; 3] = [
    "＊メインメニュー選択肢",
    "＊おしゃべり頻度メニュー選択肢",
    "＊エモの位置調整選択肢",
];

// ══ metrics（実フォント）と、実フォント不在の検出 ═══════════════════════════════════════

/// 行送りだけを旧式（`ceil(font_height × 1.25)`）へ戻すテスト専用の metrics。
/// 送り幅・行ボックス丈は実測に委ね、行送りピッチ 1 点だけを差し替える。
struct LegacyPitchMetrics<'a> {
    real: &'a DWriteMetrics,
}

impl GlyphMetrics for LegacyPitchMetrics<'_> {
    fn advance(&self, text: &str, font_height: f32) -> f32 {
        self.real.advance(text, font_height)
    }

    fn line_pitch(&self, font_height: f32) -> f32 {
        (font_height * 1.25).ceil()
    }

    fn line_box_height(&self, font_height: f32) -> f32 {
        self.real.line_box_height(font_height)
    }
}

// ══ 配置（実経路）と観測ヘルパ ═════════════════════════════════════════════════════════

/// 折返し方式の 2 通り。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WrapKind {
    /// 1 文字ずつ（`WrapPlan::CharByChar`）。
    CharByChar,
    /// budoux による分節（`WrapPlan::Segmented`）。
    Segmented,
}

/// 実台本を実経路で配置し、行列を返す（全グリフ可視）。
fn layout_script(
    state: &TextLayerState,
    actor: &ActorKey,
    region: &TextRegion,
    mode: WritingMode,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    kind: WrapKind,
) -> Vec<PositionedLine> {
    let items = state
        .actor_state(actor)
        .expect("apply_cue 済みの actor 状態が在る")
        .items();
    // 全グリフ可視（リビール完了後の定常状態＝メニューが読める状態）。
    let visible = items
        .iter()
        .filter(|it| matches!(it, TextItem::Glyph { .. }))
        .count();
    let plan: SegmentPlan;
    let wrap = match kind {
        WrapKind::CharByChar => WrapPlan::CharByChar,
        WrapKind::Segmented => {
            plan = segment_plan(items);
            WrapPlan::Segmented(&plan)
        }
    };
    LayoutEngine::layout(items, visible, region, mode, font_height, metrics, wrap)
}

/// 行列を「グリフ通し番号 → 行 index」へ写す。配置はグリフを追記順に並べるので、
/// 行を跨いで数えた i 番目のグリフが `ChoiceSpan::glyph_range` の序数 i に対応する。
fn glyph_line_index(lines: &[PositionedLine]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        out.extend(std::iter::repeat_n(i, line.glyphs.len()));
    }
    out
}

/// 行の上端の列（image px）。
fn line_tops(lines: &[PositionedLine]) -> Vec<f32> {
    lines.iter().map(|l| l.rect.top).collect()
}

/// 行の下端の列（image px）。
fn line_bottoms(lines: &[PositionedLine]) -> Vec<f32> {
    lines.iter().map(|l| l.rect.bottom).collect()
}

// ══ テスト 1: 3 台本 × 2 方式で全選択肢が収まる ══════════════════

/// 実物の相方側バルーンで、実 `menu.pasta` の選択肢 3 台本すべてが
/// (a) スクロールを起こさず（先頭可視行 0）、(b) どの選択肢の行も下端が描画範囲の下端 133 を
/// 超えず、(c) 折返し方式 2 通りで同一の結果になることを固定する。
///
/// 行の上端／下端の期待値（行送り 30 からの導出）:
///
/// | 台本 | 行の上端 | 行の下端 | 備考 |
/// |---|---|---|---|
/// | メインメニュー | 40 / 70 / 100 | 68 / 98 / **128** | 3 項目・`\_l[5em,2lh]` の「閉じる」が 3 行目 |
/// | おしゃべり頻度 | 40 / 70 / 100 / 100 | 68 / 98 / 128 / 128 | 4 項目 3 段——「もどる」は「たまーに」と同じ段の右 |
/// | 位置調整 | 40 / 100 | 68 / 128 | 2 項目・2 段目（上端 70）は文字が無く**行を作らない** |
#[test]
fn three_menu_scripts_fit_without_scrolling_in_both_wrap_plans() {
    let model = merged_model(KERO_OVERLAY);
    let resolved = ResolvedBalloonText::resolve(&model, KERO_IMAGE_SIZE);
    let metrics = balloon_metrics(&resolved);
    assert_real_font_present();

    // 前提の実物ジオメトリ。値が変われば以下の期待値の導出ごと崩れるので先に固定する
    // （`shipped_fixture_region_test.rs` が同じ検体で固定している値）。
    assert_eq!(resolved.mode, WritingMode::HorizontalTb, "相方側は横書き");
    assert_eq!(
        resolved.font.height, FONT_HEIGHT,
        "実 descript の font.height"
    );
    assert_eq!(
        resolved.region.inline_limit(),
        KERO_RIGHT,
        "行内軸の絶対上限は描画範囲の右端 240"
    );
    assert_eq!(
        metrics.line_pitch(FONT_HEIGHT),
        PITCH,
        "行送りは 28 + 2 = 30"
    );

    let expected: [(&str, &[f32], usize); 3] = [
        (MENU_HEADINGS[0], &[40.0, 70.0, 100.0], 3),
        (MENU_HEADINGS[1], &[40.0, 70.0, 100.0, 100.0], 4),
        (MENU_HEADINGS[2], &[40.0, 100.0], 2),
    ];

    for (heading, want_tops, want_choices) in expected {
        let cues = command_cues(&menu_script(heading));
        let (state, actor) = state_of(&cues);
        let choices = state
            .actor_state(&actor)
            .expect("状態が在る")
            .choices()
            .to_vec();
        assert_eq!(choices.len(), want_choices, "{heading}: 実台本の選択肢の数");

        let mut both: Vec<Vec<PositionedLine>> = Vec::new();
        for kind in [WrapKind::CharByChar, WrapKind::Segmented] {
            let lines = layout_script(
                &state,
                &actor,
                &resolved.region,
                resolved.mode,
                resolved.font.height,
                &metrics,
                kind,
            );
            let window = LayoutEngine::visible_window(&lines, &resolved.region, resolved.mode);

            // (a) スクロールしない。
            assert_eq!(
                window.first_visible_line,
                0,
                "{heading}／{kind:?}: 先頭可視行が 0 でない＝先頭の選択肢が描かれない症状の再来。行の下端={:?}",
                line_bottoms(&lines)
            );
            assert_eq!(
                window.block_offset, 0.0,
                "{heading}／{kind:?}: スクロールしないのでオフセットは 0"
            );

            // 行の数と上端が正典の行送り（30）どおりに並ぶ。
            assert_eq!(
                line_tops(&lines),
                want_tops.to_vec(),
                "{heading}／{kind:?}: 行の上端（先頭 40・以降 +30・カーソル指定は 40+2×30=100）"
            );
            // 行の下端＝上端＋font.height（`layout_scan.rs` の `finish_line`）——68 / 98 / 128。
            assert_eq!(
                line_bottoms(&lines),
                want_tops
                    .iter()
                    .map(|t| t + FONT_HEIGHT)
                    .collect::<Vec<f32>>(),
                "{heading}／{kind:?}: 行の下端（上端＋28）"
            );

            // (b) すべての選択肢の行の下端が描画範囲の下端の内。
            let index_of = glyph_line_index(&lines);
            for span in &choices {
                assert!(
                    !span.glyph_range.is_empty(),
                    "{heading}: 選択肢 {} は文字を持つ",
                    span.label
                );
                for g in span.glyph_range.clone() {
                    let line = &lines[index_of[g]];
                    assert!(
                        line.rect.bottom <= KERO_BOTTOM,
                        "{heading}／{kind:?}: 選択肢「{}」の行の下端 {} が描画範囲の下端 {KERO_BOTTOM} を超える",
                        span.label,
                        line.rect.bottom
                    );
                }
            }
            both.push(lines);
        }

        // (c) 折返し方式 2 通りで結果が同一。
        assert_eq!(
            both[0], both[1],
            "{heading}: 1 文字ずつ／分節の折返しで行の配置が食い違う"
        );
    }
}

// ══ テスト 2: `\_l[5em,2lh]` の着地 ═════════════════════════════════════════

/// 実台本の `\_l[5em,2lh]` で置いた選択肢が、(a) 行送り軸は改行 2 回で送った段と同じ高さ
/// （40 ＋ 2 × 30 ＝ 100）に、(b) 行内軸は `font.height` の 5 倍（24 ＋ 5 × 28 ＝ 164）に着地することを確かめる。
/// (b) の `em` の係数は `font.height` のままで、(a) だけが行送りに追随する。
#[test]
fn cursor_tag_lands_on_the_same_row_as_two_newlines_and_keeps_the_em_column() {
    let model = merged_model(KERO_OVERLAY);
    let resolved = ResolvedBalloonText::resolve(&model, KERO_IMAGE_SIZE);
    let metrics = balloon_metrics(&resolved);
    assert_real_font_present();

    let script = menu_script(MENU_HEADINGS[0]);
    assert!(
        script.contains("\\_l[5em,2lh]"),
        "実台本は \\_l[5em,2lh] を含む: {script}"
    );
    let cues = command_cues(&script);
    let (state, actor) = state_of(&cues);
    let lines = layout_script(
        &state,
        &actor,
        &resolved.region,
        resolved.mode,
        resolved.font.height,
        &metrics,
        WrapKind::CharByChar,
    );

    // 「閉じる」の行を選択肢スパンから引く（in-code の行番号決め打ちをしない）。
    let index_of = glyph_line_index(&lines);
    let close = state
        .actor_state(&actor)
        .expect("状態が在る")
        .choices()
        .iter()
        .find(|s| s.label == "閉じる")
        .expect("実台本に「閉じる」が在る")
        .clone();
    let close_line = &lines[index_of[close.glyph_range.start]];

    // (a) 行送り軸: 改行 2 回で送った段と同じ高さ（40 ＋ 2 × 30 ＝ 100。旧式 35 なら 110 で赤）。
    let two_newlines_top = KERO_START.1 + 2.0 * metrics.line_pitch(FONT_HEIGHT);
    assert_eq!(
        close_line.rect.top, two_newlines_top,
        "\\_l[…,2lh] の「閉じる」は改行 2 回で送った段と同じ高さに着地する"
    );
    assert_eq!(
        close_line.rect.bottom,
        two_newlines_top + FONT_HEIGHT,
        "行の下端は上端＋font.height（128 ≤ 133）"
    );

    // (b) 行内軸: font.height の 5 倍（em の係数は不変）。
    let em_column = KERO_START.0 + 5.0 * FONT_HEIGHT;
    assert_eq!(
        close_line.glyphs[0].inline_pos, em_column,
        "\\_l[5em,…] の行内位置は従来と同じ 164（em の係数は font.height のまま）"
    );
    assert_eq!(
        close_line.rect.left, em_column,
        "行の矩形の近端も字下げを反映する（描画とヒットの整合）"
    );
}

// ══ テスト 3: 「閉じる」「もどる」が描画範囲の右端の内に収まる ═══════

/// 折返し基準（254）が描画範囲の右端（240）の外にある実物のバルーンで、`\_l[5em,…]`（x164 起点）に
/// 置かれた「閉じる」「もどる」の全グリフの遠端が右端 240 の内に収まり、行が増えない（折り返されない）ことを固定する。
///
/// `Yu Gothic UI` はプロポーショナルで仮名の送りは em より狭い（全角＝em とした x164..248 は誤り）。
/// 実測（2026-09-06）:
///
/// | 選択肢 | 送りの内訳 | 3 文字の合計 | 遠端（起点 164） |
/// |---|---|---|---|
/// | 「閉じる」 | 閉 28.00 ＋ じ 19.88 ＋ る 21.34 | 69.22 | **233.22** ≤ 240 |
/// | 「もどる」 | も 21.34 ＋ ど 20.22 ＋ る 21.34 | 62.90 | **226.90** ≤ 240 |
///
/// 送りの実測値は環境のフォント版で動きうるので逐語では固定せず、収まり（240 の内）と
/// 「縮退した等幅値ではない」（200 より遠い）の 2 つの境で挟む。
#[test]
fn close_and_back_choices_stay_inside_the_drawing_range_without_wrapping() {
    let model = merged_model(KERO_OVERLAY);
    let resolved = ResolvedBalloonText::resolve(&model, KERO_IMAGE_SIZE);
    let metrics = balloon_metrics(&resolved);
    assert_real_font_present();

    // 「閉じる」＝メインメニュー・「もどる」＝おしゃべり頻度／位置調整の 2 台本に在る。
    let targets: [(&str, &str); 3] = [
        (MENU_HEADINGS[0], "閉じる"),
        (MENU_HEADINGS[1], "もどる"),
        (MENU_HEADINGS[2], "もどる"),
    ];

    for (heading, label) in targets {
        let cues = command_cues(&menu_script(heading));
        let (state, actor) = state_of(&cues);
        for kind in [WrapKind::CharByChar, WrapKind::Segmented] {
            let lines = layout_script(
                &state,
                &actor,
                &resolved.region,
                resolved.mode,
                resolved.font.height,
                &metrics,
                kind,
            );
            let index_of = glyph_line_index(&lines);
            let span = state
                .actor_state(&actor)
                .expect("状態が在る")
                .choices()
                .iter()
                .find(|s| s.label == label)
                .unwrap_or_else(|| panic!("{heading} に「{label}」が在る"))
                .clone();

            // 折り返されない＝当該選択肢の全グリフが 1 つの行に在る。
            let rows: Vec<usize> = span.glyph_range.clone().map(|g| index_of[g]).collect();
            assert!(
                rows.windows(2).all(|w| w[0] == w[1]),
                "{heading}／{kind:?}: 「{label}」が折り返されて複数の行に割れた: rows={rows:?}"
            );

            // 全グリフの遠端が描画範囲の右端の内。
            let line = &lines[rows[0]];
            let base = first_glyph_of(&lines, rows[0]);
            let far = span
                .glyph_range
                .clone()
                .map(|g| {
                    let glyph = &line.glyphs[g - base];
                    glyph.inline_pos + glyph.advance
                })
                .fold(f32::MIN, f32::max);
            assert!(
                far <= KERO_RIGHT,
                "{heading}／{kind:?}: 「{label}」の遠端 {far} が描画範囲の右端 {KERO_RIGHT} を超える"
            );
            assert!(
                far > 200.0,
                "{heading}／{kind:?}: 「{label}」の遠端 {far} が小さすぎる＝送りが縮退している疑い（実測の見込みは ≈ 233）"
            );
        }
    }
}

/// 行 `index` の先頭グリフの通し番号（グリフ通し番号 → 行内 index の変換に使う）。
fn first_glyph_of(lines: &[PositionedLine], index: usize) -> usize {
    lines[..index].iter().map(|l| l.glyphs.len()).sum()
}

// ══ テスト 4: 本体側の折返し位置は描画範囲の判定を持たない参照と一致する ══

/// 本体（さくら）側バルーン `balloons0s.txt` は折返し基準（351）を描画範囲の右端（356）の内に
/// 自ら上書きしている。この場合、行内軸の絶対上限（hard）の判定は発火せず、折返しの位置は
/// 「折返し基準だけを見る参照」（本ファイル内の素朴な実装: 送りを足し込み、基準を超えたら折る）と一致しなければならない。
///
/// 空振りでないことの較正: 参照の基準を 351 から 356 へ替えると参照の折返し位置は [14, 28] になり、
/// 実配置の [13, 26, 39] と食い違って赤になる。
#[test]
fn sakura_side_wrap_positions_match_a_soft_only_reference() {
    let model = merged_model(SAKURA_OVERLAY);
    let resolved = ResolvedBalloonText::resolve(&model, SAKURA_IMAGE_SIZE);
    let metrics = balloon_metrics(&resolved);
    assert_real_font_present();

    // 折返し基準 351 は `shipped_fixture_region_test.rs` の `shipped_sakura_scope_region_is_pinned` が
    // 同じ検体で固定する。ここは絶対上限がその外の右端 356 であることだけを言う。
    let soft = resolved.region.wrap_threshold();
    let hard = resolved.region.inline_limit();
    assert_eq!(
        hard, 356.0,
        "本体側は折返し基準 {soft} を描画範囲の右端 356 の内に自ら上書きしている"
    );

    // 折返し基準を確実に何度も超える長さの 1 行（40 文字・改行もカーソル指定も無い）。
    // 「あ」の送りは実測 22.85 ゆえ 1 行に 13 文字（36 ＋ 13 × 22.85 ＝ 333.0・
    // 14 文字目の遠端 355.9 > 351）で、40 文字なら折返しが 3 度起きる。
    let text = "あ".repeat(40);
    let mut state = TextLayerState::default();
    let actor = ActorKey::from("0");
    state.apply_cue(&support::cue(
        "0",
        ms(0),
        areka_sakura::contract::CueCommand::Text(text.clone()),
        ms(0),
    ));

    for kind in [WrapKind::CharByChar, WrapKind::Segmented] {
        let lines = layout_script(
            &state,
            &actor,
            &resolved.region,
            resolved.mode,
            resolved.font.height,
            &metrics,
            kind,
        );
        // 実際に折り返されていること（折返しが 1 度も起きないと本検査は空振りになる）。
        assert!(
            lines.len() >= 3,
            "{kind:?}: 40 文字は本体側の行幅を超えて何度も折り返されるはず: 行数 {}",
            lines.len()
        );

        // 参照: 折返し基準だけを見る素朴な実装（描画範囲の判定を持たない）。
        let mut want_breaks: Vec<usize> = Vec::new();
        let mut pos = resolved.region.start().0;
        let mut count_in_line = 0usize;
        for (i, ch) in areka_sakura::cluster::clusters(&text).enumerate() {
            let adv = metrics.advance(ch, resolved.font.height);
            if count_in_line > 0 && pos + adv > soft {
                want_breaks.push(i);
                pos = resolved.region.start().0;
                count_in_line = 0;
            }
            pos += adv;
            count_in_line += 1;
        }

        let mut got_breaks: Vec<usize> = Vec::new();
        let mut acc = 0usize;
        for line in &lines {
            if acc > 0 {
                got_breaks.push(acc);
            }
            acc += line.glyphs.len();
        }
        assert_eq!(
            got_breaks, want_breaks,
            "{kind:?}: 本体側（折返し基準が描画範囲の内）の折返し位置が、描画範囲の判定を持たない参照と食い違う"
        );
    }
}

// ══ テスト 5: 旧式の行送りへ戻すと症状が再現する ═══════════════════════════

/// 判定が生きていることの対照。行送りだけを旧式（`ceil(28 × 1.25)` ＝ 35）へ戻すと、メインメニューの
/// 3 行目（上端 110・下端 138）が描画範囲の下端 133 を超え、あふれ判定が 1 行ぶんのスクロールを返す
/// ＝先頭の選択肢が描かれなくなる。旧式の口は製品コードに残さず、テスト専用の metrics で注入する。
#[test]
fn legacy_pitch_metrics_reproduces_the_dropped_first_line() {
    let model = merged_model(KERO_OVERLAY);
    let resolved = ResolvedBalloonText::resolve(&model, KERO_IMAGE_SIZE);
    let real = balloon_metrics(&resolved);
    assert_real_font_present();
    let legacy = LegacyPitchMetrics { real: &real };

    let cues = command_cues(&menu_script(MENU_HEADINGS[0]));
    let (state, actor) = state_of(&cues);
    let lines = layout_script(
        &state,
        &actor,
        &resolved.region,
        resolved.mode,
        resolved.font.height,
        &legacy,
        WrapKind::CharByChar,
    );
    assert_eq!(
        line_tops(&lines),
        vec![40.0, 75.0, 110.0],
        "旧式では 3 行目の上端が 110（40 + 2 × 35）"
    );
    assert_eq!(
        line_bottoms(&lines)[2],
        138.0,
        "旧式では 3 行目の下端が 138 で描画範囲の下端 133 を 5px 超える"
    );

    let window = LayoutEngine::visible_window(&lines, &resolved.region, resolved.mode);
    assert_eq!(
        window.first_visible_line, 1,
        "旧式ではあふれ判定が 1 行ぶんスクロールを返す＝先頭の選択肢「おしゃべり頻度」が描かれない"
    );

    // 同じ入力を正典の行送りで通すとスクロールしない（差は行送りの値 1 点だけ）。
    let canon = layout_script(
        &state,
        &actor,
        &resolved.region,
        resolved.mode,
        resolved.font.height,
        &real,
        WrapKind::CharByChar,
    );
    assert_eq!(
        LayoutEngine::visible_window(&canon, &resolved.region, resolved.mode).first_visible_line,
        0,
        "正典の行送り（30）ではスクロールしない"
    );
}

// ══ テスト 6: 最下行のインクの越えを、最上行の余地で受けて 1 行も送らない ═══

/// 解いた実物のバルーンへ `rows` 行（最上行は日本語の台詞・最下行は `bottom`）を実経路で並べ、
/// 行列と見える窓と最下行のインクの越え・最上行の余地を返す。
fn window_with_bottom(
    overlay: &str,
    image: (u32, u32),
    rows: usize,
    bottom: &str,
) -> (
    Vec<PositionedLine>,
    areka_emo_text::layout::VisibleWindow,
    f32,
    f32,
) {
    let model = merged_model(overlay);
    let resolved = ResolvedBalloonText::resolve(&model, image);
    assert_real_font_present();
    let body = format!("{}{bottom}", "今日はいい天気\n".repeat(rows - 1));
    let lines = support::fixture::lay_out(&resolved, &support::fixture::glyph_items(&body));
    assert_eq!(lines.len(), rows, "{rows} 行に並ぶ");
    let window = LayoutEngine::visible_window(&lines, &resolved.region, resolved.mode);
    let last = &lines[rows - 1];
    let overshoot = last.rect.bottom + last.ink_overhang - resolved.region.bottom();
    let room = lines[0].rect.top + lines[0].ink_top_inset - resolved.region.top();
    (lines, window, overshoot, room)
}

/// 本体側 4 行・相方側 3 行は、`g`・`y` の最下行でも先頭の行を送らず、窓全体を上へ寄せるだけで済む。
/// 仮名だけの最下行は寄せもしない。
#[test]
fn bottom_row_ink_overshoot_slides_without_advancing_on_shipped_balloons() {
    for (side, overlay, image, rows) in [
        ("本体側", SAKURA_OVERLAY, SAKURA_IMAGE_SIZE, 4),
        ("相方側", KERO_OVERLAY, KERO_IMAGE_SIZE, 3),
    ] {
        let (_, kana, kana_over, _) = window_with_bottom(overlay, image, rows, "あいうえお");
        assert_eq!(
            (kana.first_visible_line, kana.block_offset),
            (0, 0.0),
            "{side}: 仮名だけの最下行は送りも寄せもしない（越え {kana_over:+.2}）"
        );

        let (lines, gy, over, room) = window_with_bottom(overlay, image, rows, "gy");
        println!(
            "[{side}] 越え {over:+.2}・最上行の余地 {room:.2}・先頭可視行 {}・オフセット {}・行の上端 {:?}",
            gy.first_visible_line,
            gy.block_offset,
            line_tops(&lines)
        );
        assert!(
            over > 0.0,
            "{side}: g・y の最下行は領域の下端を越える（越え {over:+.2}）"
        );
        assert_eq!(
            gy.first_visible_line, 0,
            "{side}: 先頭の行を送らない（越え {over:+.2}・余地 {room:.2}・オフセット {}）",
            gy.block_offset
        );
        assert!(
            gy.block_offset < 0.0 && gy.block_offset >= -over,
            "{side}: 窓全体を越えの分だけ上へ寄せる（オフセット {}・越え {over:+.2}）",
            gy.block_offset
        );
    }
}
