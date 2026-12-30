//! # 横書きの帯と書体の行間
//!
//! 書体の行間を持つ書体（游ゴシック）の横書きで、選択肢の帯が字の箱の中央に在るかを測る。
//! 縦書きの前例 `viewbox_draw_vertical_band_readback_tests.rs` と同じく、本番と同じ道
//! （`FontCatalog::pick` → 配置 → `line_bands` → 描く → 読み戻す）で回す。
//!
//! 記号（image px・行矩形の上端 0）: `B` 字の箱の丈（`line_box_height`）・
//! `t` 字の箱の上端（基線 − ascent）・`E` 帯の厚み・帯の寄せ `round(max(0, t) + max(0, B − E) / 2)`。

use super::ViewboxExecutor;
use super::test_support::{
    FILL_BGRA, R_FONTS, Rig, bgra_x_span, bgra_y_span, block_axis_ink_span, glyph_items,
    live_diff_model_font,
};
use crate::bindings::{DWRITE_LINE_METRICS, IDWriteFactory2, IDWriteTextFormat};
use crate::canvas::{ContentCanvas, ResidentContent};
use crate::choice::{
    ResolvedChoiceStyle, annotate_lines, choice_paints, decorate_canvas, derive_hit_rows,
    highlight_band_offset, line_bands, to_window_physical,
};
use crate::cursor_tag::CursorWarnGuard;
use crate::draw::test_support::shared_factory;
use crate::draw::{
    DWriteMetrics, FontCatalog, ResolvedFont, create_line_layout, create_text_format,
    measure_font_metrics,
};
use crate::layout::{
    FixedMetrics, GlyphMetrics, LayoutEngine, PositionedLine, VisibleWindow, WrapPlan,
};
use crate::look::{GlyphStyles, StyleId, StyleTable, TextLook};
use crate::region::{ScaleContract, TextRegion};
use crate::state::{ChoiceSpan, SpanKind, TextItem, TextLayerConfig};
use crate::writing::WritingMode;
use dola::cue::ActorKey;

/// 測る書体（本番と同じ `FontCatalog::pick` に通す）。先頭が書体の行間を持つ書体。
const GAP_FONTS: [&str; 3] = ["游ゴシック", "Yu Gothic UI", "ＭＳ ゴシック"];
/// 仮名の行と漢字の行（同じ大きさの隣り合う 2 行）。
const GAP_WORDS: [&str; 2] = ["あいうえお", "漢字選択肢"];

/// 書体の字の箱 `(t, ascent + descent)`（image px）。基線は本番と同じ生成口の「あ」1 字の
/// TextLayout から、ascent・descent は書体の寸法から取る（帯の式の値は使わない）。記録の行も出す。
fn char_box(factory: &IDWriteFactory2, picked: &ResolvedFont, em: f32, tag: &str) -> (f32, f32) {
    let mode = WritingMode::HorizontalTb;
    let format = create_text_format(factory, picked, mode).expect("TextFormat 生成");
    let format = format.as_interface::<IDWriteTextFormat>();
    let layout = create_line_layout(factory, "あ", format, em, mode).expect("create_line_layout");
    let mut lm = [DWRITE_LINE_METRICS::default(); 4];
    let mut count = 0;
    // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の変数で、配列なら長さはその要素の数。
    unsafe { layout.GetLineMetrics(Some(lm.as_mut_ptr()), lm.len() as u32, &mut count) }
        .ok()
        .expect("GetLineMetrics");
    assert!(count > 0, "{tag} 行が 0 本");
    let fm = measure_font_metrics(factory, format).expect("書体の寸法");
    let upem = f32::from(fm.designUnitsPerEm);
    let (ascent, descent) = (
        f32::from(fm.ascent) / upem * em,
        f32::from(fm.descent) / upem * em,
    );
    let t = lm[0].baseline - ascent;
    println!(
        "{tag} DirectWrite 行の高さ {:.3}・基線 {:.3}・ascent {ascent:.3}・descent {descent:.3}（upem {}）・\
         字の箱 {t:.3}..{:.3}（丈 {:.3}）・t {t:.4}",
        lm[0].height,
        lm[0].baseline,
        fm.designUnitsPerEm,
        t + ascent + descent,
        ascent + descent,
    );
    (t, ascent + descent)
}

/// 書体の行間を持つ偽の計測器（游ゴシックの見込みの数: 字の箱の丈 B ＝ 1.287·h・字の箱の上端
/// t ＝ 0.315·h・行送り h ＋ 2）。字幅は `FixedMetrics` と同じ。
struct LineGapMetrics;

impl GlyphMetrics for LineGapMetrics {
    fn advance(&self, text: &str, h: f32) -> f32 {
        FixedMetrics.advance(text, h)
    }
    fn line_pitch(&self, h: f32) -> f32 {
        h + 2.0
    }
    fn line_box_height(&self, h: f32) -> f32 {
        1.287 * h
    }
    fn horizontal_char_box_top(&self, h: f32) -> f32 {
        0.315 * h
    }
}

/// 決定論のテスト（GPU なし）: 書体の行間を持つ偽の
/// 計測器で、同じ大きさの横書き 2 行（1 行ずつ選択肢／アンカー）の帯を本番と同じ道
/// （配置 → `choice_ranges`（`line_bands`・`derive_hit_rows`）→ `decorate_canvas`）で出し、
/// (a) 帯の中心が字の箱 [t, t ＋ B] の中心から 1 image px 以内、(b) 厚みが em 以上・行送り以下、
/// (c) 2 行の帯が接するだけで重ならない（境の点はたかだか 1 行に当たる）、(d) 当たりのブロック軸の
/// 範囲と焼いた帯が数値まで同じ、(e) アンカーの範囲も選択肢と同じ帯、を確かめる。
///
/// 較正: `line_bands` で t を読まないと (a) が赤（em 20 で中心差 −6.17）。
#[test]
fn line_gap_metrics_centre_the_horizontal_band_on_the_char_box() {
    let mode = WritingMode::HorizontalTb;
    let m = LineGapMetrics;
    for size in [20u32, 28] {
        let em = size as f32;
        let (t, b, pitch) = (
            m.horizontal_char_box_top(em),
            m.line_box_height(em),
            m.line_pitch(em),
        );
        assert!(t > 0.0 && b > em, "前提: 書体の行間を持つ（t {t}・B {b}）");
        let model = live_diff_model_font(None, Some(size));
        let region = TextRegion::resolve(&model, ((em * 7.0) as u32, (em * 4.0) as u32), mode);
        let mut items = glyph_items(GAP_WORDS[0]);
        items.push(TextItem::LineBreak { ratio: 1.0 });
        items.extend(glyph_items(GAP_WORDS[1]));
        let lines = LayoutEngine::layout(&items, 10, &region, mode, em, &m, WrapPlan::CharByChar);
        assert_eq!(lines.len(), 2, "em {em}: 2 行に並ぶ");

        let mut rows_by_kind = Vec::new();
        for kind in [SpanKind::Choice, SpanKind::Anchor] {
            let span = |ordinal, glyph_range| ChoiceSpan {
                kind,
                ordinal,
                id: String::new(),
                label: String::new(),
                references: vec![],
                glyph_range,
                marker: Default::default(),
            };
            let spans = [span(0, 0..5), span(1, 5..10)];
            let ranges = crate::actor::choice_ranges(&lines, &spans, mode, &region, &m);
            let bands = &ranges.bands;
            for (i, band) in bands.iter().enumerate() {
                // (a) 字の箱の中心は帯の式ではなく偽の計測器の t・B から出す。
                let diff = band.offset + band.extent / 2.0 - (t + b / 2.0);
                assert!(
                    diff.abs() <= 1.0,
                    "em {em} {kind:?} 行 {i}: 帯 {band:?} の中心と字の箱の中心の差 {diff:+.3} が 1 image px を超える"
                );
                // (b)
                assert!(
                    band.extent >= em && band.extent <= pitch,
                    "em {em} {kind:?} 行 {i}: 厚み {} が em {em}〜行送り {pitch} の外",
                    band.extent
                );
            }
            // (c) 前の行の帯の遠端と次の行の帯の近端が同じ（接する・重ならない）。
            assert_eq!(
                lines[0].rect.top + bands[0].offset + bands[0].extent,
                lines[1].rect.top + bands[1].offset,
                "em {em} {kind:?}: 2 行の帯が接するだけでない: {bands:?}"
            );
            // (d) 焼いた帯（住人原点 ＋ 寄せ 〜 ＋ 厚み）と当たりのブロック軸の範囲。
            let rows = ranges.hit_rows();
            assert_eq!(rows.len(), 2, "em {em} {kind:?}: 当たりの行 2 つ");
            let out = decorate_canvas(
                ContentCanvas::from_layout(&lines, &region, mode),
                &ranges.segments,
                &choice_paints(&spans, None, &ResolvedChoiceStyle::NoMarker, (0, 0, 0)),
                &region,
                mode,
                bands,
            );
            for (seg, row) in ranges.segments.iter().zip(&rows) {
                let resident = &out.residents[seg.line_index];
                let ResidentContent::Choice(c) = &resident.content else {
                    panic!(
                        "em {em} {kind:?}: 行 {} が Choice 住人でない",
                        seg.line_index
                    );
                };
                let y0 = resident.transform.offset().1 + c.band_offset;
                assert_eq!(
                    (y0, y0 + c.band_extent),
                    (row.rect.top, row.rect.bottom),
                    "em {em} {kind:?}: 行 {} の焼いた帯と当たりのブロック軸の範囲が違う",
                    seg.line_index
                );
            }
            // 境の点（半開区間 `y >= top && y < bottom`）はたかだか 1 行に当たる。
            let x = rows[0].rect.left;
            for y in [rows[0].rect.bottom, rows[0].rect.bottom - 0.5] {
                let hits = rows
                    .iter()
                    .filter(|r| {
                        let q = r.rect;
                        x >= q.left && x < q.right && y >= q.top && y < q.bottom
                    })
                    .count();
                assert_eq!(
                    hits, 1,
                    "em {em} {kind:?}: 点 ({x},{y}) が {hits} 行に当たる"
                );
            }
            rows_by_kind.push(rows);
        }
        // (e) アンカーの当たりは選択肢と同じ帯。
        assert_eq!(
            rows_by_kind[0], rows_by_kind[1],
            "em {em}: アンカーと選択肢の帯"
        );
    }
}

/// 実物の読み戻しの 1 組（書体 × 大きさ × 拡大率）。本番と同じ道（配置 → `line_bands` → 塗りの住人へ
/// 焼く → 描く → 読み戻す）で横書きの選択肢 2 行を描き、赤になった確かめを返す。
/// `expect` が `Some` の書体は書体の行間を持つ書体として (a)〜(f) を、`None` の書体は行間 0 の書体と
/// して (g) を確かめる。測った数は標準出力へ出す。
fn readback_case(
    rig: &mut Rig,
    factory: &IDWriteFactory2,
    name: &str,
    expect: Option<&str>,
    size: u32,
    k: f32,
) -> Vec<String> {
    let mode = WritingMode::HorizontalTb;
    let em = size as f32;
    let mut red = Vec::new();
    let model = live_diff_model_font(Some(name), Some(size));
    let font = ResolvedFont::resolve(&model);
    let picked = FontCatalog::new(factory)
        .expect("FontCatalog 生成")
        .pick(&font);
    let tag = format!("[{} {size} k={k}]", picked.name);
    let metrics = DWriteMetrics::new(factory, &font, mode, &TextLayerConfig::default())
        .expect("DWriteMetrics 生成");
    // 本番の計測器が測った字の箱の上端（帯の式が読む値）。
    let t = metrics.horizontal_char_box_top(em);
    let b = metrics.line_box_height(em);

    let image = ((em * 7.0) as u32, (em * 4.0) as u32);
    let region = TextRegion::resolve(&model, image, mode);
    let mut items = Vec::new();
    let mut spans = Vec::new();
    let mut glyphs = 0usize;
    for (ordinal, word) in GAP_WORDS.iter().enumerate() {
        if !items.is_empty() {
            items.push(TextItem::LineBreak { ratio: 1.0 });
        }
        let word_items = glyph_items(word);
        let start = glyphs;
        glyphs += word_items.len();
        items.extend(word_items);
        spans.push(ChoiceSpan {
            kind: SpanKind::Choice,
            ordinal,
            id: format!("OnLgTest{}", ordinal + 1),
            label: (*word).to_owned(),
            references: Vec::new(),
            glyph_range: start..glyphs,
            marker: Default::default(),
        });
    }
    let lines = LayoutEngine::layout(
        &items,
        glyphs,
        &region,
        mode,
        em,
        &metrics,
        WrapPlan::CharByChar,
    );
    assert_eq!(lines.len(), GAP_WORDS.len(), "{tag} 2 行に並ぶ");
    let bands = line_bands(&lines, mode, &metrics);
    println!("{tag} t {t:.4}・B {b:.3}・帯 {bands:?}");

    let Some(expect) = expect else {
        // (g) 行間 0 の書体: 本番の寄せが t ＝ 0 の式の値と等しい。
        for (i, band) in bands.iter().enumerate() {
            let want = highlight_band_offset(b, band.extent);
            if band.offset != want {
                red.push(format!(
                    "{tag} 行 {i} (g): 寄せ {} が t ＝ 0 の式の値 {want} でない（t {t:.4}）",
                    band.offset
                ));
            }
        }
        return red;
    };
    // (a) 本番の解決で引けた書体の名前（代わりの書体のまま緑にしない）。
    if picked.name != expect {
        red.push(format!(
            "{tag} (a): 書体 {name} が {} に引けた（{expect} のはず）",
            picked.name
        ));
    }
    // (b) 測った比が正（行間 0 の書体へ縮退していない）。
    if t <= 0.0 {
        red.push(format!("{tag} (b): 字の箱の上端 t {t} が正でない"));
        return red;
    }
    // (d) の基準: 字の箱は帯の式でなく DirectWrite の基線 − ascent から出す。
    let (box_top, box_height) = char_box(factory, &picked, em, &tag);

    let window = LayoutEngine::visible_window(&lines, &region, mode);
    let segments = annotate_lines(&lines, &spans);
    let base = ContentCanvas::from_layout(&lines, &region, mode);
    let contract = ScaleContract::new(k);
    let style = ResolvedChoiceStyle::SquareFill {
        fill: (105, 25, 25),
        text: (255, 255, 255),
    };
    let decorate = |hovered: Option<usize>| {
        decorate_canvas(
            base.clone(),
            &segments,
            &choice_paints(&spans, hovered, &style, font.color),
            &region,
            mode,
            &bands,
        )
    };
    // 乗せていない面: 行ごとのインク（その行の住人だけを描いて読む）。
    let ink: Vec<Option<(u32, u32)>> = (0..lines.len())
        .map(|i| {
            let only = ContentCanvas {
                residents: vec![base.residents[i].clone()],
                size: base.size,
            };
            let mut surface = rig.attach(image, k);
            let (w, h) = surface.size();
            let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
            exec.render(
                &only,
                &window,
                &font,
                mode,
                &contract,
                &mut surface,
                rig.tree_world(),
            )
            .expect("横書きの描画に失敗");
            let px = rig.read(&surface);
            block_axis_ink_span(&px, w, h, mode)
        })
        .collect();
    let hit_rows = derive_hit_rows(&lines, &segments, mode, &region, &bands);
    let plain = decorate(None);

    for seg in &segments {
        let word = GAP_WORDS[seg.ordinal];
        let line = &lines[seg.line_index];
        let band = bands[seg.line_index];
        // 乗せたフレームと、同じ描き手で hover を外したフレーム（キャッシュを使い回す本番の形）。
        let mut surface = rig.attach(image, k);
        let (w, h) = surface.size();
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        let hovered = decorate(Some(seg.ordinal));
        exec.render(
            &hovered,
            &window,
            &font,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
        .expect("乗せたフレームの描画に失敗");
        let px = rig.read(&surface);
        let committed = exec.scroll_state().committed;
        exec.render(
            &plain,
            &window,
            &font,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
        .expect("hover を外したフレームの描画に失敗");
        let off = rig.read(&surface);

        let (Some(fx), Some(fy)) = (
            bgra_x_span(&px, w, h, FILL_BGRA),
            bgra_y_span(&px, w, h, FILL_BGRA),
        ) else {
            red.push(format!("{tag} {word}: 乗せたのに塗りが 1 画素も無い"));
            continue;
        };
        println!(
            "{tag} {word} に乗せた: 塗り x{}..{}・y{}..{}・インク {:?}",
            fx.0, fx.1, fy.0, fy.1, ink[seg.line_index]
        );
        // (c) 帯の塗りが行のインク（仮名の行・漢字の行）を上下とも覆う。
        match ink[seg.line_index] {
            Some(i) if i.0 >= fy.0 && i.1 <= fy.1 => {}
            Some(i) => red.push(format!(
                "{tag} {word} (c): インク y{}..{} が塗り y{}..{} の外へ出る（上 {}・下 {}）",
                i.0,
                i.1,
                fy.0,
                fy.1,
                i64::from(fy.0) - i64::from(i.0),
                i64::from(i.1) - i64::from(fy.1)
            )),
            None => red.push(format!("{tag} {word}: 乗せていない面に行のインクが無い")),
        }
        // (e) 当たりの行の矩形（物理）が塗りの範囲を含む＝帯の中のインクの上の点が当たる。
        let row = hit_rows
            .iter()
            .find(|r| r.ordinal == seg.ordinal)
            .expect("選択肢ごとに当たりの行が 1 つ");
        let hit = to_window_physical(row, &region, mode, committed, &contract, (0.0, 0.0));
        let (x1, y1) = ((fx.1 + 1) as f32, (fy.1 + 1) as f32);
        let contains = hit.left <= fx.0 as f32
            && hit.top <= fy.0 as f32
            && hit.right >= x1
            && hit.bottom >= y1;
        if !contains {
            red.push(format!(
                "{tag} {word} (e): 当たり {hit:?} が塗り x{}..{x1}・y{}..{y1} を含まない",
                fx.0, fy.0
            ));
        }
        // (d) 塗りの中心と字の箱の中心の差が k 物理画素以内。写像の足し分は当たりの矩形から取る。
        let shift = hit.top - k * (line.rect.top + band.offset);
        let box_centre = shift + k * (line.rect.top + box_top + box_height / 2.0);
        let fill_centre = (fy.0 + fy.1 + 1) as f32 / 2.0;
        println!("{tag} {word}: 塗りの中心 {fill_centre:.2}・字の箱の中心 {box_centre:.2}");
        if (fill_centre - box_centre).abs() > k {
            red.push(format!(
                "{tag} {word} (d): 塗りの中心 {fill_centre:.2} が字の箱の中心 {box_centre:.2} から {k} 物理画素より離れる"
            ));
        }
        // (f) hover を外したフレームに塗りが残らない（ダーティ帯が遠端まで広がる）。
        if let Some(rest) = bgra_y_span(&off, w, h, FILL_BGRA) {
            red.push(format!(
                "{tag} {word} (f): hover を外したフレームに塗りが y{}..{} に残る",
                rest.0, rest.1
            ));
        }
    }
    red
}

/// 実物の読み戻し: 游ゴシック（ぱすたの候補列・`R_FONTS` と
/// 同じ固定で `Yu Gothic` に引ける）20・28 × k ＝ 1・2 の横書きの選択肢 2 行で (a)〜(f) を、行間 0 の
/// 書体（Yu Gothic UI・ＭＳ ゴシック）の同じ組で (g) を確かめる。
///
/// 赤の確かめは組ごとに集めて最後に 1 度だけ落とす。測った数は標準出力へ出る（`--nocapture`）。
#[test]
fn line_gap_band_covers_char_box_readback() {
    let factory = shared_factory().expect("DWrite factory");
    let mut rig = Rig::new();
    let (yu_gothic, expect) = R_FONTS[1];
    let fonts = [
        (yu_gothic, Some(expect)),
        (GAP_FONTS[1], None),
        (GAP_FONTS[2], None),
    ];
    let mut red = Vec::new();
    for (name, expect) in fonts {
        for size in [20u32, 28] {
            for k in [1.0f32, 2.0] {
                red.extend(readback_case(&mut rig, &factory, name, expect, size, k));
            }
        }
    }
    assert!(
        red.is_empty(),
        "横書きの帯の読み戻しで {} 件が赤:\n{}",
        red.len(),
        red.join("\n")
    );
}

/// 決定論のテスト（GPU なし）: 書体の行間を持つ偽の計測器で、既定の em 20 の字と
/// `\f[height,40]` の字が混ざる横書きの 1 行の帯が、その行の最大の em（40）から厚みと寄せを決め、
/// 帯の中心がその行の字の箱 [t(40), t(40) ＋ B(40)] の中心から 1 image px 以内に在るかを確かめる。
#[test]
fn line_gap_metrics_band_follows_the_big_glyph_of_the_line() {
    let mode = WritingMode::HorizontalTb;
    let m = LineGapMetrics;
    let default = TextLook {
        height: 20.0,
        ..TextLook::ukadoc_default()
    };
    let mut table = StyleTable::default();
    let big = table.intern(
        &TextLook {
            height: 40.0,
            ..default.clone()
        },
        &default,
    );
    // 「あい」は既定・「うえお」は大きい字（同じ行）。
    let items = glyph_items(GAP_WORDS[0]);
    let ids = [StyleId::DEFAULT, StyleId::DEFAULT, big, big, big];
    let model = live_diff_model_font(None, Some(20));
    let region = TextRegion::resolve(&model, (40 * 7, 200), mode);
    let styles = GlyphStyles {
        table: &table,
        ids: &ids,
        default: &default,
    };
    let lines = LayoutEngine::layout_styled(
        &items,
        ids.len(),
        &region,
        mode,
        20.0,
        &m,
        WrapPlan::CharByChar,
        styles,
        &ActorKey::from("0"),
        &mut CursorWarnGuard::default(),
    );
    assert_eq!(lines.len(), 1, "混ざった字が 1 行に並ぶ");
    let em = 40.0;
    assert_eq!(
        lines[0].rect.bottom - lines[0].rect.top,
        em,
        "前提: 行の大きさは大きい字の em"
    );
    let (t, b) = (m.horizontal_char_box_top(em), m.line_box_height(em));
    let band = line_bands(&lines, mode, &m)[0];
    // 偽の計測器の em 40 の値（t 12.6・B 51.48・行送り 42）から手で求めた数。em 20 から
    // 決めると厚み 22・寄せ 8 になる。厚み＝B を行送りで頭打ち＝42。寄せ＝t ＋ (B − 42)/2 の丸め＝17。
    assert_eq!(band.extent, 42.0, "厚みは em 40 から: {band:?}");
    assert_eq!(band.offset, 17.0, "寄せは em 40 の t・B から: {band:?}");
    let diff = band.offset + band.extent / 2.0 - (t + b / 2.0);
    assert!(
        diff.abs() <= 1.0,
        "帯 {band:?} の中心と em 40 の字の箱の中心の差 {diff:+.3} が 1 image px を超える"
    );
}

/// 実の計測器（GPU なし）: Yu Gothic UI 28 の字ごとのインク。`g`・`y` はインクの下端が em の箱の
/// 下端（行の箱の上端から em）より下・仮名は下がりが `g`・`y` より小さい・空白はインクの上端と下端が
/// 基線・下線の有無で答えが変わらない（既定の見た目と、試験用書式を通る太字の見た目の両方）。
#[test]
fn real_metrics_read_glyph_ink_from_the_probe_layout() {
    let factory = shared_factory().expect("DWrite factory");
    let em = 28.0;
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(28));
    let font = ResolvedFont::resolve(&model);
    let metrics = DWriteMetrics::new(
        &factory,
        &font,
        WritingMode::HorizontalTb,
        &TextLayerConfig::default(),
    )
    .expect("DWriteMetrics 生成");
    let ink = |text: &str| {
        let ink = metrics.horizontal_ink(text, em);
        println!("[Yu Gothic UI 28] {text:?} {ink:?}");
        ink
    };
    let descent = |text: &str| {
        let i = ink(text);
        i.ink_bottom - i.baseline
    };
    for text in ["g", "y"] {
        let i = ink(text);
        assert!(
            i.ink_bottom > em && i.ink_bottom > i.baseline && i.ink_top < i.baseline,
            "{text:?} のインクの下端は em の箱の下端 {em} と基線より下: {i:?}"
        );
    }
    for kana in ["あ", "の", "ア"] {
        assert!(
            descent(kana) < descent("g").min(descent("y")),
            "{kana:?} の下がり {} は g・y より小さい",
            descent(kana)
        );
    }
    let space = ink(" ");
    assert_eq!(
        (space.ink_top, space.ink_bottom),
        (space.baseline, space.baseline),
        "空白はインクが無い: {space:?}"
    );
    let plain = font.looks.default.clone();
    let bold = TextLook {
        bold: true,
        ..plain.clone()
    };
    for look in [plain, bold] {
        let underlined = TextLook {
            underline: true,
            ..look.clone()
        };
        for text in ["g", "あ"] {
            assert_eq!(
                metrics.horizontal_ink_styled(text, &underlined),
                metrics.horizontal_ink_styled(text, &look),
                "{text:?} bold={}: 下線の有無でインクの答えが変わらない",
                look.bold
            );
        }
    }
    assert_eq!(
        metrics.horizontal_ink_styled("g", &font.looks.default),
        metrics.horizontal_ink("g", em),
        "既定の見た目は horizontal_ink と同じ経路"
    );
}

/// 最下行の欠けの測りの字の大きさ（Yu Gothic UI・image px）。
const CLIP_EM: f32 = 28.0;
/// 本体側の面 0 に相当する文字の領域（image px・4 行）。
const MAIN_AREA: (u32, u32) = (320, 122);
/// 相方側のメニューの文字の領域（image px・3 行）。
const PARTNER_AREA: (u32, u32) = (216, 93);
/// 対照の面を下へ高くする量（image px）。
const CONTROL_EXTRA: u32 = 16;
/// 最下行より上の行（最上行は日本語の台詞）。
const UPPER_ROWS: [&str; 3] = ["今日はいい天気", "ですね", "明日も"];

/// `UPPER_ROWS` の先頭 `rows - 1` 行の下に `bottom` を置いた台詞の字の列と、最下行の字の序数の始まり。
fn rows_with_bottom(rows: usize, bottom: &str) -> (Vec<TextItem>, usize) {
    let mut items = Vec::new();
    let mut glyphs = 0;
    for row in UPPER_ROWS.iter().take(rows - 1) {
        let row_items = glyph_items(row);
        glyphs += row_items.len();
        items.extend(row_items);
        items.push(TextItem::LineBreak { ratio: 1.0 });
    }
    items.extend(glyph_items(bottom));
    (items, glyphs)
}

/// 行 `y_from..h` の画素のうち、どれかの成分が 4/255 を越える画素の数（`skip` の行は数えない）。
fn ink_pixels_below(px: &[u8], w: u32, h: u32, y_from: u32, skip: &[u32]) -> usize {
    (y_from..h)
        .filter(|y| !skip.contains(y))
        .map(|y| {
            let row = &px[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
            row.as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p.iter().any(|&c| c > 4))
                .count()
        })
        .sum()
}

/// 実 GPU: 本体側の面 0 に相当する寸（文字の領域 320×122・Yu Gothic UI 28・拡大率 1.0〜3.0）で、
/// 最下行が (a) 下線の区間の中の `gy`、(b) 下線の無い `gyjpq`、(c) 仮名だけ、(d) 漢字だけ、
/// (e) 句読点 `。」）` の台詞を、描く拡大率の見える窓で描き、
/// 同じ窓で面を下へ 16 画素高くした対照のうち、面の下端より下に出た字の画素を欠けた画素として数える
/// （(a) は対照の下線の行を除く）。見える窓は最下行のインクの越えだけ全体を上へ寄せるので、どの台詞も
/// 欠けた画素は 0 で、(c) 以外の字の下の部分は面の下端のすぐ上で塗られる。寄せを装置の画素へ
/// 切り上げないと、拡大率 2.5・3.0 の (a)(b) は送りの量の丸めが寄せを戻して欠ける。下線の有無で行の位置と
/// 見える窓は変わらず、面の寸は文字の領域のまま。
#[test]
fn bottom_row_ink_is_drawn_inside_the_text_area() {
    let factory = shared_factory().expect("DWrite factory");
    let mut rig = Rig::new();
    let mode = WritingMode::HorizontalTb;
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(CLIP_EM as u32));
    let font = ResolvedFont::resolve(&model);
    let metrics = DWriteMetrics::new(&factory, &font, mode, &TextLayerConfig::default())
        .expect("DWriteMetrics 生成");
    let region = TextRegion::resolve(&model, MAIN_AREA, mode);
    let control = (MAIN_AREA.0, MAIN_AREA.1 + CONTROL_EXTRA);
    let default = font.looks.default.clone();
    let mut table = StyleTable::default();
    let under = table.intern(
        &TextLook {
            underline: true,
            ..default.clone()
        },
        &default,
    );
    // (台詞の名, 最下行, 最下行の中の下線の区間, 最下行に字の下の部分があるか)
    let cases: [(&str, &str, std::ops::Range<usize>, bool); 5] = [
        ("(a) 下線の区間の gy", "あのgyです", 1..5, true),
        ("(b) 下線の無い gyjpq", "あのgyjpq", 0..0, true),
        ("(c) 仮名だけ", "かなだけです", 0..0, false),
        ("(d) 漢字だけ", "今日本当東京", 0..0, true),
        ("(e) 句読点", "了解。」）", 0..0, true),
    ];
    let mut red = Vec::new();
    for k in [1.0f32, 1.25, 1.5, 2.0, 2.5, 3.0] {
        let contract = ScaleContract::new(k);
        let mut draw = |canvas: &ContentCanvas, window: &VisibleWindow, size: (u32, u32)| {
            let mut surface = rig.attach(size, k);
            let (w, h) = surface.size();
            let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
            exec.render_styled(
                canvas,
                window,
                &font,
                mode,
                &contract,
                &mut surface,
                rig.tree_world(),
                &table,
            )
            .expect("横書きの描画に失敗");
            (rig.read(&surface), w, h)
        };
        for (name, bottom, span, descends) in &cases {
            let (items, start) = rows_with_bottom(4, bottom);
            let glyphs = start + glyph_items(bottom).len();
            let ids: Vec<StyleId> = (0..glyphs)
                .map(|i| {
                    if span.contains(&(i.wrapping_sub(start))) {
                        under
                    } else {
                        StyleId::DEFAULT
                    }
                })
                .collect();
            let styles = GlyphStyles {
                table: &table,
                ids: &ids,
                default: &default,
            };
            let plain_ids = vec![StyleId::DEFAULT; glyphs];
            let plain_styles = GlyphStyles {
                ids: &plain_ids,
                ..styles
            };
            let lay = |styles| {
                LayoutEngine::layout_styled(
                    &items,
                    glyphs,
                    &region,
                    mode,
                    CLIP_EM,
                    &metrics,
                    WrapPlan::CharByChar,
                    styles,
                    &ActorKey::from("0"),
                    &mut CursorWarnGuard::default(),
                )
            };
            let lines = lay(styles);
            let tag = format!("[k={k} {name}]");
            assert_eq!(lines.len(), 4, "{tag} 4 行に並ぶ");
            let window = LayoutEngine::visible_window_scaled(&lines, &region, mode, &contract);
            let plain_lines = lay(plain_styles);
            let place = |l: &PositionedLine| (l.rect, l.ink_overhang, l.ink_top_inset);
            assert_eq!(
                lines.iter().map(place).collect::<Vec<_>>(),
                plain_lines.iter().map(place).collect::<Vec<_>>(),
                "{tag} 下線の有無で行の位置が変わらない"
            );
            assert_eq!(
                window,
                LayoutEngine::visible_window_scaled(&plain_lines, &region, mode, &contract),
                "{tag} 下線の有無で見える窓が変わらない"
            );
            let canvas = ContentCanvas::from_layout(&lines, &region, mode);
            assert_eq!(
                canvas.size,
                (MAIN_AREA.0 as f32, MAIN_AREA.1 as f32),
                "{tag} 面の寸は文字の領域のまま"
            );
            let (px, w, h) = draw(&canvas, &window, control);
            let underline_rows = if span.is_empty() {
                Vec::new()
            } else {
                let mut plain = canvas.clone();
                for resident in &mut plain.residents {
                    if let ResidentContent::GlyphRun(run) = &mut resident.content {
                        std::sync::Arc::make_mut(&mut run.glyphs)
                            .iter_mut()
                            .for_each(|g| g.style = StyleId::DEFAULT);
                    }
                }
                let (plain_px, _, _) = draw(&plain, &window, control);
                let rows = super::test_support::diff_rows(&px, &plain_px, w, h);
                assert!(!rows.is_empty(), "{tag} 前提: 対照に下線が描かれる");
                rows
            };
            let area_bottom = (MAIN_AREA.1 as f32 * k).ceil() as u32;
            let count = ink_pixels_below(&px, w, h, area_bottom, &underline_rows);
            let band = (2.0 * k).ceil() as u32;
            let near = ink_pixels_below(&px, w, area_bottom, area_bottom - band, &underline_rows);
            let ink_bottom = block_axis_ink_span(&px, w, h, mode).map(|s| (s.1 + 1) as f32 / k);
            let bottom_line = &lines[3];
            let report = format!(
                "{tag} 行の矩形の下端 {}・対照のインクの下端 {ink_bottom:?}・文字の領域の下端 {}・\
                 欠けた画素 {count}・境界のすぐ上の画素 {near}・ink_overhang {:.3}・下線の行 {underline_rows:?}・送り {}",
                bottom_line.rect.bottom,
                region.bottom(),
                bottom_line.ink_overhang,
                window.block_offset,
            );
            println!("{report}");
            if count > 0 || (*descends && near == 0) {
                red.push(report);
            }
        }
    }
    assert!(
        red.is_empty(),
        "最下行の字（欠けた画素 0・(a)(b) は字の下の部分が面の下端のすぐ上に在る）が {} 件で外れた:\n{}",
        red.len(),
        red.join("\n")
    );
}

/// 実の計測器（GPU なし）: Yu Gothic UI 28 の本体側（4 行）と相方側（3 行）で、最下行のインクが
/// 文字の領域の下端を越える量と、最上行（日本語の台詞）のインクの上端の余地を測る。`g`・`y` を含む
/// 最下行の越えは、どちらの面でも最上行の余地の内に収まる（全体を上へ寄せて 1 行も送らずに済む）。
#[test]
fn bottom_row_overshoot_fits_in_the_top_row_room_with_real_metrics() {
    let factory = shared_factory().expect("DWrite factory");
    let mode = WritingMode::HorizontalTb;
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(CLIP_EM as u32));
    let font = ResolvedFont::resolve(&model);
    let metrics = DWriteMetrics::new(&factory, &font, mode, &TextLayerConfig::default())
        .expect("DWriteMetrics 生成");
    let bottoms = [
        ("漢字だけ", "今日本当東京"),
        ("句読点", "了解。」）"),
        ("英大文字と数字", "ABC123XYZ"),
        ("g・y", "gy"),
    ];
    for (side, area, rows) in [("本体側", MAIN_AREA, 4), ("相方側", PARTNER_AREA, 3)] {
        let region = TextRegion::resolve(&model, area, mode);
        for (name, bottom) in bottoms {
            let (items, _) = rows_with_bottom(rows, bottom);
            let lines = LayoutEngine::layout(
                &items,
                usize::MAX,
                &region,
                mode,
                CLIP_EM,
                &metrics,
                WrapPlan::CharByChar,
            );
            assert_eq!(lines.len(), rows, "[{side} {name}] {rows} 行に並ぶ");
            let last = &lines[rows - 1];
            let overshoot = last.rect.bottom + last.ink_overhang - region.bottom();
            let room = lines[0].rect.top + lines[0].ink_top_inset - region.top();
            println!(
                "[{side} {name}] 行の矩形の下端 {}・インクの下端 {:.2}・領域の下端 {}・越え {overshoot:+.2}・\
                 最上行の余地 {room:.2}",
                last.rect.bottom,
                last.rect.bottom + last.ink_overhang,
                region.bottom(),
            );
            if name == "g・y" {
                assert!(
                    overshoot > 0.0 && overshoot <= room,
                    "[{side}] g・y の最下行の越え {overshoot:.2} が最上行の余地 {room:.2} に収まらない"
                );
            }
        }
    }
}
