use std::rc::Rc;

use areka_parsers::balloon::{Font, FontColor};
use areka_sakura::cluster::{cluster_count, clusters};
use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, IDWriteFactory2};
use wintf::com::dwrite::DWriteTextLayoutExt;
use wintf::com::dwrite::dwrite_create_factory;

use super::test_support::{default_metrics, model_with_font};
use super::{
    DEFAULT_FONT_HEIGHT, DWriteMetrics, FontCatalog, LineLayoutStore, ProbeCache, ResolvedFont,
    create_text_format,
};
use crate::layout::test_support::model_full;
use crate::layout::{GlyphMetrics, LayoutEngine, WrapPlan};
use crate::look::TextLook;
use crate::region::TextRegion;
use crate::state::{TextItem, TextLayerConfig};
use crate::viewbox_draw::test_support::glyph_items;
use crate::writing::WritingMode;

/// 観測可能な完了状態: LayoutEngine の外部注入点（&dyn GlyphMetrics）へ
/// 実測値ベースの送り幅を提供でき、折返しが実測 advance で決まる——probe（計測）が
/// 折返し決定より前＝鶏卵にならない順序で機能する単体確認。
#[test]
fn layout_engine_wraps_using_measured_advances() {
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
    let metrics = default_metrics(&factory, WritingMode::HorizontalTb);
    let full = metrics.advance("あ", DEFAULT_FONT_HEIGHT);
    // 折返し閾値＝実測全角 1.5 個分: 2 文字目で「行内位置＋次グリフ幅 > 閾値」が成立。
    let threshold = (full * 1.5).round() as i32;
    let model = model_full(
        (Some(0), Some(0)),
        (Some(threshold), None),
        (None, None, None, None),
    );
    let region = TextRegion::resolve(&model, (400, 224), WritingMode::HorizontalTb);
    let items = [TextItem::glyph("あ"), TextItem::glyph("あ")];
    let lines = LayoutEngine::layout(
        &items,
        2,
        &region,
        WritingMode::HorizontalTb,
        DEFAULT_FONT_HEIGHT,
        &metrics,
        WrapPlan::CharByChar,
    );
    assert_eq!(lines.len(), 2, "実測 advance が折返し判定を駆動する");
    assert_eq!(lines[0].glyphs.len(), 1);
    assert_eq!(
        lines[0].glyphs[0].advance, full,
        "配置グリフの advance は実測値"
    );
    assert_eq!(
        lines[1].glyphs[0].inline_pos, 0.0,
        "折返し行は行内開始へ戻る"
    );
}

// ── probe/描画行 TextLayout の送り幅一致 invariant ──
//
// 同一 TextFormat・同一テキストで
// probe layout（DWriteMetrics＝クラスタごとの計測）と描画行 TextLayout
// （行の保持庫の line_layout＝記録が DrawTextLayout へ渡す実物）の cluster
// advance が**同値**であることを、等幅（ＭＳ ゴシック）＋プロポーショナル欧文混在
// （ＭＳ Ｐゴシック）の両方で檻化する。
//
// 許容誤差: なし（f32 完全一致）。同一 factory・同一 create_text_format 経路・
// 同一テキストに対する DirectWrite 計測は決定論であり、「同値」が正準
// ——epsilon を挟むとクラスタごとの probe と行文脈（カーニング等）の乖離
// を握りつぶすため導入しない。

/// テキストごとの invariant 検証ケース（フォント名 None＝既定 ＭＳ ゴシック）。
const INVARIANT_CASES: [(Option<&str>, &str); 2] = [
    // 等幅: 既定 ＭＳ ゴシック・全角/半角混在。
    (None, "あiWa。漢！x"),
    // プロポーショナル欧文混在: ＭＳ Ｐゴシック・'i'/'W' 等の可変幅＋全角同居。
    (Some("ＭＳ Ｐゴシック"), "iWMjlあ。W"),
];

/// ケースの ResolvedFont（height 12 固定・color 既定）。
fn invariant_font(name: Option<&str>) -> ResolvedFont {
    let font = Font::new(
        name.map(str::to_owned),
        Some(12),
        FontColor::new(None, None, None),
    );
    ResolvedFont::resolve(&model_with_font(font))
}

/// 6 形（ZWJ 列・国旗・肌色・異体字セレクタ・キーキャップ・結合文字）を前後の
/// 普通の文字で挟んだ組（既定 ＭＳ ゴシック）。国旗だけは DirectWrite が 2 クラスタに
/// 分けるので、束ねる判定の分岐を実際に踏む。
const CLUSTER_CASE: (Option<&str>, &str) = (
    None,
    concat!(
        "a",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", // 👨‍👩‍👧（UTF-16 で 8 単位）
        "\u{1F1EF}\u{1F1F5}",                          // 🇯🇵（地域表示記号 2 つ）
        "\u{1F44D}\u{1F3FB}",                          // 👍🏻（肌色つき）
        "\u{2764}\u{FE0F}",                            // ❤️（異体字セレクタつき）
        "\u{0031}\u{FE0F}\u{20E3}",                    // 1️⃣（キーキャップ）
        "\u{304B}\u{309A}",                            // か゚（結合文字）
        "あ",
    ),
);

/// 行 TextLayout の生成口（書体の台帳で解いた書式＋行の保持庫の `line_layout`）を持つ検証用の組。
/// 本番の `ViewboxExecutor` が行を組む経路と同じ部品で、実描画の送り幅を読む。
struct DrawnLines {
    dwrite: IDWriteFactory2,
    fonts: FontCatalog,
    store: LineLayoutStore,
}

impl DrawnLines {
    fn new(dwrite: &IDWriteFactory2) -> DrawnLines {
        DrawnLines {
            dwrite: dwrite.clone(),
            fonts: FontCatalog::new(dwrite).expect("FontCatalog::new 失敗"),
            store: LineLayoutStore::new(dwrite),
        }
    }

    /// 行 TextLayout を組み、cluster metrics の（UTF-16 長, 幅）の列を返す。
    fn cluster_widths(
        &mut self,
        text: &str,
        font: &ResolvedFont,
        mode: WritingMode,
    ) -> Vec<(u16, f32)> {
        let format = create_text_format(&self.dwrite, &self.fonts.pick(font), mode)
            .expect("create_text_format 失敗");
        // 書式が変わると保持庫の前提（同じ書式で組んだ行）が崩れるので、毎回捨てて組み直す。
        self.store.clear();
        let layout = self
            .store
            .line_layout(0, text, &format, font.height, mode)
            .expect("line_layout 失敗");
        layout
            .get_cluster_metrics()
            .expect("GetClusterMetrics(描画行) 失敗")
            .iter()
            .map(|c| (c.length, c.width))
            .collect()
    }
}

/// 行の DirectWrite のクラスタを、こちらのクラスタ（UAX #29）ごとに UTF-16 長で束ねて
/// 幅を合計する（国旗は 2 つが 1 つに束なる）。束の切れ目がこちらのクラスタの境界と
/// 合わなければ理由つきで失敗する。合計は probe と同じ形（先頭から `sum`）で取る。
fn widths_per_cluster<'a>(text: &'a str, drawn: &[(u16, f32)]) -> Vec<(&'a str, f32)> {
    let mut rest = drawn.iter();
    let mut grouped = Vec::new();
    for cluster in clusters(text) {
        let want = cluster.encode_utf16().count();
        let mut got = 0usize;
        let mut widths = Vec::new();
        while got < want {
            let (len, width) = rest
                .next()
                .unwrap_or_else(|| panic!("{cluster:?}: 行のクラスタが途中で尽きた"));
            got += usize::from(*len);
            widths.push(*width);
        }
        assert_eq!(
            got, want,
            "{cluster:?}: DirectWrite のクラスタの切れ目がこちらのクラスタの境界と合わない"
        );
        grouped.push((cluster, widths.iter().sum()));
    }
    assert!(rest.next().is_none(), "行のクラスタが余った");
    grouped
}

/// 観測可能な完了状態: 同一フォント設定・同一テキストで、計測専用
/// probe のクラスタごとの advance と、描画行 TextLayout のクラスタを UTF-16 長で
/// クラスタごとに束ねた幅の合計が完全一致し、束ねた数がクラスタ数と一致する
/// （等幅＋プロポーショナル欧文混在＋6 形 × 3 方向）。プロポーショナルの行文脈調整
/// （カーニング等）で probe と行計測が乖離するなら、本檻がそのクラスタで赤くなる
/// （クリップでは隠れない metrics 述語）。
#[test]
fn probe_advances_match_drawn_line_advances_per_cluster() {
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
    let mut drawn_lines = DrawnLines::new(&factory);
    for (name, text) in INVARIANT_CASES.into_iter().chain([CLUSTER_CASE]) {
        let font = invariant_font(name);
        for mode in [
            WritingMode::HorizontalTb,
            WritingMode::VerticalRl,
            WritingMode::VerticalLr,
        ] {
            let metrics = DWriteMetrics::new(&factory, &font, mode, &TextLayerConfig::default())
                .expect("DWriteMetrics 生成失敗");
            let drawn = drawn_lines.cluster_widths(text, &font, mode);
            let grouped = widths_per_cluster(text, &drawn);
            assert_eq!(
                grouped.len(),
                cluster_count(text),
                "{} {mode:?}: 束ねた数＝クラスタ数",
                font.name
            );
            for (cluster, width) in grouped {
                let probe = metrics.advance(cluster, font.height);
                assert!(
                    probe > 0.0,
                    "{} {mode:?} {cluster:?}: probe は正値",
                    font.name
                );
                assert_eq!(
                    probe, width,
                    "{} {mode:?} {cluster:?}: probe advance（計測専用）と描画行を束ねた \
                     advance（実描画）の同値 invariant",
                    font.name
                );
            }
        }
    }
}

/// 乖離の検出形式: probe 駆動で折返した各行に
/// ついて、描画行 TextLayout の送り終端（行内開始＋cluster advance の同順逐次加算
/// ——LayoutEngine の inline_pos 累積と同じ f32 結合順）が行矩形の行内終端と完全
/// 一致し、かつ折返し閾値を超えない。probe と実描画の送り幅が乖離すれば、行終端の
/// 不一致＝**折返し位置のズレ**としてここで赤くなる（供給面クリップに依存しない
/// metrics 述語）。
#[test]
fn advance_divergence_would_surface_as_wrap_position_drift() {
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
    let mut drawn_lines = DrawnLines::new(&factory);
    for (name, text) in INVARIANT_CASES {
        let font = invariant_font(name);
        for mode in [
            WritingMode::HorizontalTb,
            WritingMode::VerticalRl,
            WritingMode::VerticalLr,
        ] {
            let metrics = DWriteMetrics::new(&factory, &font, mode, &TextLayerConfig::default())
                .expect("DWriteMetrics 生成失敗");
            // 折返し閾値＝先頭 4 文字の probe 送り終端の floor——実測値が閾値と
            // 折返し位置の両方を駆動する形（metrics が違えば折返しもズレる）。
            let cum4: f32 = clusters(text)
                .take(4)
                .map(|ch| metrics.advance(ch, font.height))
                .sum();
            let threshold = cum4.floor() as i32;
            assert!(threshold >= 1, "{} {mode:?}: 閾値は正値", font.name);
            // 幾何モデル: 横書き＝origin(0,0)＋wordwrappoint.x・縦書き＝origin 既定
            // （書字開始角）＋wordwrappoint.y（軸読み替え正準表）。
            let (origin, wordwrap) = match mode {
                WritingMode::HorizontalTb => ((Some(0), Some(0)), (Some(threshold), None)),
                WritingMode::VerticalRl | WritingMode::VerticalLr => {
                    ((None, None), (None, Some(threshold)))
                }
            };
            let model = model_full(origin, wordwrap, (None, None, None, None));
            let region = TextRegion::resolve(&model, (400, 224), mode);
            let items = glyph_items(text);
            let lines = LayoutEngine::layout(
                &items,
                items.len(),
                &region,
                mode,
                font.height,
                &metrics,
                WrapPlan::CharByChar,
            );
            assert!(
                lines.len() >= 2,
                "{} {mode:?}: 実測駆動の折返しが実際に発生する構成",
                font.name
            );
            let placed: usize = lines.iter().map(|l| l.glyphs.len()).sum();
            assert_eq!(placed, cluster_count(text), "折返しでグリフを失わない");
            for (i, line) in lines.iter().enumerate() {
                let line_text: String = line.glyphs.iter().map(|g| &*g.text).collect();
                let widths = drawn_lines.cluster_widths(&line_text, &font, mode);
                let (inline_start, inline_end) = match mode {
                    WritingMode::HorizontalTb => (line.rect.left, line.rect.right),
                    WritingMode::VerticalRl | WritingMode::VerticalLr => {
                        (line.rect.top, line.rect.bottom)
                    }
                };
                // LayoutEngine の inline_pos 累積と同じ逐次加算（f32 結合順まで一致）。
                let mut drawn_end = inline_start;
                for (_, w) in &widths {
                    drawn_end += *w;
                }
                assert_eq!(
                    drawn_end, inline_end,
                    "{} {mode:?} 行 {i} ({line_text:?}): 実描画の送り終端＝計測 \
                     レイアウトの行内終端（不一致＝折返し位置のズレとして検出）",
                    font.name
                );
                assert!(
                    inline_end <= threshold as f32 || line.glyphs.len() == 1,
                    "{} {mode:?} 行 {i}: 行終端 {inline_end} は折返し閾値 {threshold} 内 \
                     （行頭 1 グリフ縮退を除く）",
                    font.name
                );
            }
        }
    }
}

/// 大きさ `height`・方向 `mode` の計測器と既定の見た目。`cache` が None なら自前の控えを持つ。
fn measurer(
    factory: &IDWriteFactory2,
    cache: Option<&Rc<ProbeCache>>,
    height: u32,
    mode: WritingMode,
) -> (DWriteMetrics, TextLook) {
    let font = Font::new(None, Some(height), FontColor::new(None, None, None));
    let resolved = ResolvedFont::resolve(&model_with_font(font));
    let config = TextLayerConfig::default();
    let metrics = match cache {
        Some(cache) => {
            let fonts = Rc::new(FontCatalog::new(factory).expect("FontCatalog::new"));
            DWriteMetrics::new_shared(factory, &resolved, mode, &config, fonts, cache.clone())
        }
        None => DWriteMetrics::new(factory, &resolved, mode, &config),
    };
    (metrics.expect("計測器の生成"), resolved.looks.default)
}

/// 送り幅とインクの 4 値（ビット比較用）。
fn bits(m: &DWriteMetrics, look: &TextLook, text: &str) -> [u32; 4] {
    let ink = m.horizontal_ink_styled(text, look);
    [
        m.advance_styled(text, look),
        ink.baseline,
        ink.ink_top,
        ink.ink_bottom,
    ]
    .map(f32::to_bits)
}

/// 大きさ 12・24 × 横・縦の 4 つの計測器が 1 つの控えを共有して同じ字を交互に測っても、
/// 値は自前の控えを持つ同じ見た目・方向の計測器とビットで同じ。
#[test]
fn measurers_of_different_size_and_direction_sharing_a_cache_agree_with_own_cache_ones() {
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
    let cache = Rc::new(ProbeCache::new());
    let places = [
        (12, WritingMode::HorizontalTb),
        (24, WritingMode::HorizontalTb),
        (12, WritingMode::VerticalRl),
        (24, WritingMode::VerticalRl),
    ];
    let shared = places.map(|(h, mode)| measurer(&factory, Some(&cache), h, mode));
    let own = places.map(|(h, mode)| measurer(&factory, None, h, mode));
    for _ in 0..2 {
        for text in ["あ", "i", "W", "。", "漢", "か\u{309A}"] {
            for ((s, look), (o, own_look)) in shared.iter().zip(&own) {
                assert_eq!(bits(s, look, text), bits(o, own_look, text), "{text:?}");
            }
        }
    }
}

/// 同じフォントの 2 つ目の計測器は、1 つ目が測った字を測らずに引き、値は自前の控えの計測器と
/// ビットで同じ。
#[test]
fn a_second_measurer_of_the_same_font_reads_the_first_ones_glyph_without_probing() {
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("factory");
    let cache = Rc::new(ProbeCache::new());
    let (first, look) = measurer(&factory, Some(&cache), 12, WritingMode::HorizontalTb);
    let measured = bits(&first, &look, "あ");
    let probes = cache.probes();
    let (second, look) = measurer(&factory, Some(&cache), 12, WritingMode::HorizontalTb);
    assert_eq!(bits(&second, &look, "あ"), measured);
    assert_eq!(cache.probes(), probes, "測り直さず引く");
    let (own, look) = measurer(&factory, None, 12, WritingMode::HorizontalTb);
    assert_eq!(bits(&own, &look, "あ"), measured);
}
