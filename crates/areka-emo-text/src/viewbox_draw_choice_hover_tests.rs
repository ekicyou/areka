use std::ops::Range;
use std::sync::Arc;

use super::ViewboxExecutor;
use super::decoration::{glyph_underlines, marker_ranges};
use super::marker_underline_tests::{Lines, MODES, hopping};
use super::render::frame_rects;
use super::test_support::{
    FILL_BGRA, Rig, bgra_x_span, build, choice_canvas_from, count_in_x_band, fresh_pixels,
    geo_model, glyph, glyph_items, live_diff_model_font, opaque_count,
};
use crate::bindings::DWRITE_TEXT_RANGE;
use crate::canvas::{ChoiceLineContent, ChoiceRowSegment, ContentCanvas, ResidentContent};
use crate::choice::test_support::filled;
use crate::color::{ChoicePaint, MarkerPen};
use crate::draw::ResolvedFont;
use crate::look::{StyleId, TextLook};
use crate::region::{ScaleContract, TextRegion};
use crate::state::TextItem;
use crate::writing::WritingMode;
use wintf::numerics::RectF;

/// canvas の GlyphRun 住人を、内包 run が等価な非 hover の Choice 住人へ写す
/// （行の全体が、描く結果の空な選択肢 1 つ）。transform/effects は不変。
/// 「Choice は GlyphRun と同格の素描画」を検証するための等価変換。
fn as_choice_canvas(canvas: &ContentCanvas) -> ContentCanvas {
    choice_canvas_from(canvas, |run| ChoiceLineContent {
        run: run.clone(),
        segments: vec![ChoiceRowSegment {
            ordinal: 0,
            inline_range: (0.0, run.size.0),
            paint: ChoicePaint::default(),
        }]
        .into(),
        // 素描画等価の検証ゆえ帯は em ボックス丈（塗りを持たない）・寄せなし。
        band_extent: run.size.1,
        band_offset: 0.0,
    })
}

/// 非 hover の Choice 住人は、内包 run が
/// 等価な GlyphRun 住人と**readback バイト完全一致**で描画される。GlyphRun canvas と
/// Choice canvas をそれぞれ独立の executor/供給面へ初回フレーム描画し、read_back を byte 比較する。
/// （Choice アームが run を GlyphRun と別経路で描く・寸を取り違える等の変異はこの檻で赤くなる。）
#[test]
fn choice_resident_renders_pixel_identical_to_glyph_run() {
    let mut rig = Rig::new();
    let image = (80u32, 40u32);
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0);

    // 2 行（"あい" / "うえお"）＝複数住人。全角混在で実インクを確実に載せる。
    let mut items = glyph_items("あい");
    items.push(TextItem::LineBreak { ratio: 1.0 });
    items.extend(glyph_items("うえお"));
    let (glyph_canvas, window) = build(&items, &region, mode, 10.0);
    let choice_canvas = as_choice_canvas(&glyph_canvas);

    // 等価変換の健全性（偽 GO 防止）: Choice canvas は実際に Choice 住人を持ち、
    // 住人数・寸は GlyphRun canvas と一致する。
    assert!(
        choice_canvas
            .residents
            .iter()
            .any(|r| matches!(r.content, ResidentContent::Choice(_))),
        "変換後 canvas は Choice 住人を含む"
    );
    assert_eq!(
        choice_canvas.residents.len(),
        glyph_canvas.residents.len(),
        "住人数は等価"
    );

    let mut surface_glyph = rig.attach(image, 1.0);
    let mut exec_glyph = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    exec_glyph
        .render(
            &glyph_canvas,
            &window,
            &font,
            mode,
            &contract,
            &mut surface_glyph,
            rig.tree_world(),
        )
        .expect("GlyphRun render 失敗");
    let bytes_glyph = rig.read(&surface_glyph);

    let mut surface_choice = rig.attach(image, 1.0);
    let mut exec_choice = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    exec_choice
        .render(
            &choice_canvas,
            &window,
            &font,
            mode,
            &contract,
            &mut surface_choice,
            rig.tree_world(),
        )
        .expect("Choice render 失敗");
    let bytes_choice = rig.read(&surface_choice);

    assert!(
        opaque_count(&bytes_glyph) > 0,
        "GlyphRun 描画で実インクが載る（空比較で偽 GO にしない）"
    );
    assert_eq!(
        bytes_choice, bytes_glyph,
        "非 hover の Choice 住人は等価な GlyphRun 住人とピクセル同一に描画される（R1.4/R9.5）"
    );
    assert_eq!(
        exec_choice.created, exec_glyph.created,
        "描く結果の空な選択肢では筆を作らない"
    );
}

/// hover 中の Choice 行を描画すると
/// hover セグメント矩形内は塗り色（fill）＋切替文字色（白）の画素になり、セグメント外は素描画
/// （塗りなし）になる。さらに hover 解除フレーム（描く結果が空・同一 executor＝キャッシュ
/// TextLayout 再利用）は塗り画素ゼロ・文字色も既定へ戻る（DrawingEffect リセット正準列＝
/// キャッシュ層 TextLayout を汚さない）。
#[test]
fn hover_choice_line_paints_segment_and_resets_on_hover_off() {
    let mut rig = Rig::new();
    let image = (40u32, 20u32);
    let mut surface = rig.attach(image, 1.0);
    let (w, _h) = surface.size();
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");

    // 1 行「あい」（全角 2・font 10）＝グリフ位置 0/10・送り 10。GlyphRun canvas をベースに
    // 先頭グリフのみ選択肢セグメント（ordinal 0・inline_range (0,10)＝resident-local）にして
    // hover=Some(0)・fixture 実導出色（fill=(105,25,25)・text=(255,255,255)）を焼く。
    let (base_canvas, window) = build(&glyph_items("あい"), &region, mode, 10.0);
    let fill = (105u8, 25u8, 25u8);
    let text_color = (255u8, 255u8, 255u8);
    let make_choice = |paint: ChoicePaint| {
        choice_canvas_from(&base_canvas, |run| ChoiceLineContent {
            run: run.clone(),
            segments: vec![ChoiceRowSegment {
                ordinal: 0,
                inline_range: (0.0, 10.0), // 先頭グリフ（resident-local）。
                paint,
            }]
            .into(),
            // 帯は em ボックス丈（10）より**大きい** 12（font 10 の行送り
            // 10+2＝帯の頭打ち値）——実フォント（Yu Gothic UI 比 1.33）の
            // descent 込み帯と同じ関係を檻に持ち込む。hover 解除フレームの
            // 「塗り画素ゼロ」判定が、ダーティ帯の帯超過分拡張
            // （expand_overhang_for_band）まで含めて赤くなる。
            band_extent: 12.0,
            // 寄せなし（行ボックス丈 ＝ 帯の丈のフォントと同じ関係）——寄せの効き目は
            // `hover_band_offset_shifts_paint_and_leaves_no_residue_on_hover_off` が見る。
            band_offset: 0.0,
        })
    };

    // premultiplied BGRA（α=255 ゆえ非乗算）: 塗り＝(b,g,r,a)=(25,25,105,255)・白文字＝(255,255,255,255)。
    let fill_bgra = FILL_BGRA;
    let white_bgra = [255u8, 255, 255, 255];

    // ── frame 1: hover 中（塗りと文字の色あり）。 ──
    let hover_canvas = make_choice(filled(fill, text_color));
    exec.render(
        &hover_canvas,
        &window,
        &font,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
    )
    .expect("hover render 失敗");
    let hovered_px = rig.read(&surface);

    // セグメント帯（x 0..10）: 塗り画素あり＋白文字画素あり（矩形塗り＋文字色切替の双方）。
    let seg_fill = count_in_x_band(&hovered_px, w, 0, 10, |px| px == fill_bgra);
    let seg_white = count_in_x_band(&hovered_px, w, 0, 10, |px| px == white_bgra);
    assert!(
        seg_fill > 0,
        "hover セグメント矩形内に塗り色（fill）画素が現れる（R4.2）"
    );
    assert!(
        seg_white > 0,
        "hover セグメント範囲の文字が切替色（白）で描かれる（R4.6）"
    );

    // セグメント外（x 10..20＝2 グリフ目）: 塗り画素ゼロ・白文字ゼロ（素描画＝既定色）。
    let out_fill = count_in_x_band(&hovered_px, w, 10, 20, |px| px == fill_bgra);
    let out_white = count_in_x_band(&hovered_px, w, 10, 20, |px| px == white_bgra);
    assert_eq!(
        out_fill, 0,
        "hover セグメント外は塗られない（文字幅＝クリック領域幅・行全幅でない・R4.2）"
    );
    assert_eq!(
        out_white, 0,
        "hover セグメント外の文字は切替色にならない（効果範囲限定・R4.6）"
    );

    // ── frame 2: hover 解除（描く結果が空・同一 executor＝行 TextLayout はキャッシュ再利用）。 ──
    let plain_canvas = make_choice(ChoicePaint::default());
    exec.render(
        &plain_canvas,
        &window,
        &font,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
    )
    .expect("hover 解除 render 失敗");
    let plain_px = rig.read(&surface);

    // 塗り画素は全域ゼロ（塗りが残らない）・白文字も全域ゼロ（効果が全範囲 None へリセット
    // され既定黒へ戻る＝キャッシュ層 TextLayout を汚していない）。
    let all_fill = count_in_x_band(&plain_px, w, 0, w, |px| px == fill_bgra);
    let all_white = count_in_x_band(&plain_px, w, 0, w, |px| px == white_bgra);
    assert_eq!(all_fill, 0, "hover 解除フレームは塗り画素ゼロ（素描画）");
    assert_eq!(
        all_white, 0,
        "hover 解除フレームは切替文字色が残らない（DrawingEffect リセット正準列・4.5）"
    );
    // 非退化: 素描画でも content の非透明インクは在る（vacuous な空面一致を排除）。
    assert!(
        opaque_count(&plain_px) > 0,
        "hover 解除でも素のグリフインクは描かれる"
    );
}

/// premultiplied BGRA 密配列で、列帯 `x0..x1` の行 `y` に指定 BGRA と完全一致する画素数を数える。
fn count_bgra_in_row(bytes: &[u8], w: u32, y: u32, x0: u32, x1: u32, target: [u8; 4]) -> usize {
    let row = &bytes[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
    count_in_x_band(row, w, x0, x1, |px| px == target)
}

/// `band_offset` を持つ Choice 行を描画すると、
/// ハイライトの塗りは行矩形の block 近端から**寄せの分だけ下がって**始まり、寄せの上の行には
/// 1 画素も載らない。さらに hover 解除フレームで塗りが**消し残らない**——ダーティ帯の超過分は
/// `band_offset + band_extent − 行の丈` で組まれるので、寄せを数えないと帯の下端側が
/// クリップの外へ落ちて塗りが残る（`expand_overhang_for_band` の回帰檻）。
#[test]
fn hover_band_offset_shifts_paint_and_leaves_no_residue_on_hover_off() {
    const BAND_EXTENT: f32 = 12.0;
    const BAND_OFFSET: f32 = 3.0;
    let mut rig = Rig::new();
    let image = (40u32, 20u32);
    let mut surface = rig.attach(image, 1.0);
    let (w, h) = surface.size();
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");

    // 1 行「あい」（全角 2・font 10）。先頭グリフのみ選択肢セグメント（ordinal 0）にして
    // 帯の丈 12・寄せ 3 を焼く——帯は y3..15（em ボックス丈 10 の外へ 5 画素出る）。
    let (base_canvas, window) = build(&glyph_items("あい"), &region, mode, 10.0);
    let make_choice = |paint: ChoicePaint| {
        choice_canvas_from(&base_canvas, |run| ChoiceLineContent {
            run: run.clone(),
            segments: vec![ChoiceRowSegment {
                ordinal: 0,
                inline_range: (0.0, 10.0),
                paint,
            }]
            .into(),
            band_extent: BAND_EXTENT,
            band_offset: BAND_OFFSET,
        })
    };
    let fill_bgra = FILL_BGRA;

    // ── frame 1: hover 中。塗りは y3 から始まり y14 で終わる（寄せ 0 なら y0..11）。 ──
    let hover_canvas = make_choice(filled((105, 25, 25), (255, 255, 255)));
    exec.render(
        &hover_canvas,
        &window,
        &font,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
    )
    .expect("hover render 失敗");
    let hovered_px = rig.read(&surface);

    let offset_rows = BAND_OFFSET as u32;
    for y in 0..offset_rows {
        assert_eq!(
            count_bgra_in_row(&hovered_px, w, y, 0, 10, fill_bgra),
            0,
            "寄せの上の行 y{y} には塗りが載らない（寄せを配らないとここが塗られる）"
        );
    }
    assert!(
        count_bgra_in_row(&hovered_px, w, offset_rows, 0, 10, fill_bgra) > 0,
        "帯の 1 行目は寄せの位置 y{offset_rows} にある"
    );
    let last_band_row = offset_rows + BAND_EXTENT as u32 - 1;
    assert!(
        last_band_row < h,
        "帯の最終行 y{last_band_row} は供給面（高さ {h}）の内にある"
    );
    assert!(
        count_bgra_in_row(&hovered_px, w, last_band_row, 0, 10, fill_bgra) > 0,
        "帯の最終行は寄せ＋丈−1（y{last_band_row}）——em ボックス丈 10 の外まで塗られる"
    );
    assert_eq!(
        count_bgra_in_row(&hovered_px, w, last_band_row + 1, 0, 10, fill_bgra),
        0,
        "帯の下は塗られない（丈は寄せても変わらない）"
    );

    // ── frame 2: hover 解除（同一 executor＝キャッシュ再利用）。塗りは 1 画素も残らない。 ──
    let plain_canvas = make_choice(ChoicePaint::default());
    exec.render(
        &plain_canvas,
        &window,
        &font,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
    )
    .expect("hover 解除 render 失敗");
    let plain_px = rig.read(&surface);
    let residue = count_in_x_band(&plain_px, w, 0, w, |px| px == fill_bgra);
    assert_eq!(
        residue, 0,
        "hover 解除フレームに塗りが {residue} 画素消し残った——ダーティ帯の超過分が \
         band_offset を数えていない（expand_overhang_for_band・R13.5）"
    );
    assert!(
        opaque_count(&plain_px) > 0,
        "hover 解除でも素のグリフインクは描かれる（空面一致で緑にしない）"
    );
}

/// 縦書き: 同じ寄せをブロック軸（x）へ適用する。寄せ 0 と寄せ 3 を独立の
/// executor／供給面へ描き、読み戻した塗りの x 範囲が**寄せのぶんだけ右へ平行移動する**ことを
/// 見る（幅は不変＝帯を広げていない）。`highlight_rect` の縦書きアームが寄せを無視すると
/// 平行移動が 0 になって赤くなる。
///
/// 列の書き出し位置そのものは書字方向の縮退規約に依るので、絶対座標ではなく**2 枚の差**を
/// 測る——寄せを配ったかどうかだけを見る形にして、列原点の規約変更に引きずられないようにする。
#[test]
fn vertical_band_offset_shifts_paint_on_block_axis() {
    const BAND_EXTENT: f32 = 12.0;
    const BAND_OFFSET: f32 = 3.0;
    let mut rig = Rig::new();
    let image = (40u32, 40u32);
    let mode = WritingMode::VerticalLr;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0);
    let (base_canvas, window) = build(&glyph_items("あい"), &region, mode, 10.0);
    let fill_bgra = FILL_BGRA;

    let paint_with_offset = |rig: &mut Rig, band_offset: f32| -> Vec<u8> {
        let canvas = choice_canvas_from(&base_canvas, |run| ChoiceLineContent {
            run: run.clone(),
            segments: vec![ChoiceRowSegment {
                ordinal: 0,
                inline_range: (0.0, 10.0),
                paint: filled((105, 25, 25), (255, 255, 255)),
            }]
            .into(),
            band_extent: BAND_EXTENT,
            band_offset,
        });
        let mut surface = rig.attach(image, 1.0);
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        exec.render(
            &canvas,
            &window,
            &font,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
        .expect("縦書き hover render 失敗");
        rig.read(&surface)
    };

    let (w, h) = (image.0, image.1);
    let flat = paint_with_offset(&mut rig, 0.0);
    let shifted = paint_with_offset(&mut rig, BAND_OFFSET);
    let flat_span = bgra_x_span(&flat, w, h, fill_bgra).expect("寄せ 0 でも塗りは在る");
    let shifted_span = bgra_x_span(&shifted, w, h, fill_bgra).expect("寄せ 3 でも塗りは在る");
    // 逆向きにずれたときに桁あふれで落ちず、下のメッセージで赤になるよう checked_sub で比べる。
    assert_eq!(
        shifted_span.0.checked_sub(flat_span.0),
        Some(BAND_OFFSET as u32),
        "縦書きの帯はブロック軸（x）へ寄せのぶんだけずれる: 寄せ 0 で x{}..{} ／ 寄せ {BAND_OFFSET} で x{}..{}",
        flat_span.0,
        flat_span.1,
        shifted_span.0,
        shifted_span.1
    );
    assert_eq!(
        shifted_span.1 - shifted_span.0,
        flat_span.1 - flat_span.0,
        "寄せても帯の厚みは変わらない（帯を広げない）"
    );
}

/// 1 行に並ぶ 2 つの選択肢は、それぞれ自分の塗りと文字の色で描かれる。
#[test]
fn two_choices_on_one_line_are_painted_with_their_own_colors() {
    let mut rig = Rig::new();
    let image = (40u32, 20u32);
    let mut surface = rig.attach(image, 1.0);
    let (w, _) = surface.size();
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let (base_canvas, window) = build(&glyph_items("あい"), &region, mode, 10.0);
    let segment = |ordinal, inline_range, paint| ChoiceRowSegment {
        ordinal,
        inline_range,
        paint,
    };
    let canvas = choice_canvas_from(&base_canvas, |run| ChoiceLineContent {
        run: run.clone(),
        segments: vec![
            segment(0, (0.0, 10.0), filled((105, 25, 25), (255, 255, 255))),
            segment(1, (10.0, 20.0), filled((0, 0, 255), (255, 255, 0))),
        ]
        .into(),
        band_extent: 12.0,
        band_offset: 0.0,
    });
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    exec.render(
        &canvas,
        &window,
        &font,
        mode,
        &ScaleContract::new(1.0),
        &mut surface,
        rig.tree_world(),
    )
    .expect("render 失敗");
    let px = rig.read(&surface);

    let own = [
        (0, 10, FILL_BGRA, [255u8, 255, 255, 255]),
        (10, 20, [255, 0, 0, 255], [0, 255, 255, 255]),
    ];
    for (at, (x0, x1, _, _)) in own.into_iter().enumerate() {
        for (of, (_, _, fill, text)) in own.into_iter().enumerate() {
            for (what, color) in [("塗り", fill), ("文字", text)] {
                let found = count_in_x_band(&px, w, x0, x1, |p| p == color) > 0;
                assert_eq!(
                    found,
                    at == of,
                    "選択肢 {at} の範囲に選択肢 {of} の{what}の色"
                );
            }
        }
    }
}

/// 選択肢ごとの塗り・枠・文字の色が、自分の字の範囲だけに出る（3 方式）。
///
/// 枠は矩形の縁の 1 画素、その内側は塗り。塗らない印は枠だけ、描く結果の空な選択肢は字だけになる。
#[test]
fn each_choice_paints_its_own_fill_frame_and_text() {
    const EM: u32 = 20;
    const CLEAR: [u8; 4] = [0; 4];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    let paint = |fill, frame, text| ChoicePaint {
        fill,
        frame,
        text,
        ..Default::default()
    };
    // 描く結果と、枠・内側・字の画素（BGRA）。
    let cells = [
        (
            paint(
                Some((105, 25, 25)),
                Some((0, 255, 0)),
                Some((255, 255, 255)),
            ),
            [[0, 255, 0, 255], FILL_BGRA, [255; 4]],
        ),
        (
            paint(Some((0, 0, 255)), Some((255, 0, 255)), Some((255, 255, 0))),
            [[255, 0, 255, 255], [255, 0, 0, 255], [0, 255, 255, 255]],
        ),
        (
            paint(None, Some((255, 0, 0)), None),
            [[0, 0, 255, 255], CLEAR, BLACK],
        ),
        (ChoicePaint::default(), [CLEAR, CLEAR, BLACK]),
    ];
    let mut rig = Rig::new();
    for mode in [
        WritingMode::HorizontalTb,
        WritingMode::VerticalRl,
        WritingMode::VerticalLr,
    ] {
        let image = (100, 100);
        let model = live_diff_model_font(None, Some(EM));
        let region = TextRegion::resolve(&model, image, mode);
        let (base, window) = build(&glyph_items("・・・・"), &region, mode, EM as f32);
        let canvas = choice_canvas_from(&base, |run| ChoiceLineContent {
            run: run.clone(),
            segments: (0..)
                .zip(&cells)
                .map(|(ordinal, (paint, _))| ChoiceRowSegment {
                    ordinal,
                    inline_range: (
                        (ordinal as u32 * EM) as f32,
                        ((ordinal as u32 + 1) * EM) as f32,
                    ),
                    paint: *paint,
                })
                .collect(),
            band_extent: EM as f32,
            band_offset: 0.0,
        });
        let font = ResolvedFont::resolve(&model);
        let contract = ScaleContract::new(1.0);
        let px = fresh_pixels(&mut rig, image, &canvas, &window, &font, mode, &contract);
        let (dx, dy) = canvas.residents[0].transform.offset();
        for (at, (_, [frame, inside, text])) in (0u32..).zip(&cells) {
            let (left, top) = match mode {
                WritingMode::HorizontalTb => (dx as u32 + at * EM, dy as u32),
                _ => (dx as u32, dy as u32 + at * EM),
            };
            let mut inked = 0;
            for (x, y) in (0..EM).flat_map(|y| (0..EM).map(move |x| (x, y))) {
                let i = (((top + y) * image.0 + left + x) * 4) as usize;
                let got = &px[i..i + 4];
                let edge = x.min(y).min(EM - 1 - x).min(EM - 1 - y);
                match edge {
                    0 => assert_eq!(got, frame, "{mode:?} 選択肢 {at} の枠 ({x}, {y})"),
                    // 「・」の墨は真ん中だけに在る。
                    1..4 => assert_eq!(got, inside, "{mode:?} 選択肢 {at} の内側 ({x}, {y})"),
                    _ => inked += usize::from(got == text),
                }
            }
            assert!(inked > 0, "{mode:?} 選択肢 {at} の字の色");
        }
    }
}

/// 文字の色と下線の区間は、列の後ろの色が上になり、色の無い選択肢は下の色を隠さず、空文字の字を飛ばす。
#[test]
fn marker_ranges_layer_later_choices_and_skip_empty_glyphs() {
    const RED: (u8, u8, u8) = (255, 0, 0);
    const BLUE: (u8, u8, u8) = (0, 0, 255);
    // 位置は 1 字 10 ずつ。「𠮷」は UTF-16 で 2 単位。
    let line = |texts: &[&str]| {
        let mut at = 0.0;
        let glyphs = texts.iter().map(|text| {
            let mut g = glyph(text, StyleId::DEFAULT);
            g.inline_pos = at;
            g.advance = if text.is_empty() { 0.0 } else { 10.0 };
            at += g.advance;
            g
        });
        glyphs.collect::<Vec<_>>()
    };
    let plain = ["あ", "𠮷", "い", "う"];
    type Choices<'a> = &'a [((f32, f32), Option<(u8, u8, u8)>)];
    type Ranges<'a> = &'a [(u32, u32, (u8, u8, u8))];
    let table: [(&str, &[&str], Choices, Ranges); 8] = [
        ("選択肢なし", &plain, &[], &[]),
        ("色なし", &plain, &[((0.0, 40.0), None)], &[]),
        (
            "中の選択肢が上",
            &plain,
            &[((0.0, 40.0), Some(RED)), ((10.0, 20.0), Some(BLUE))],
            &[(0, 1, RED), (1, 2, BLUE), (3, 2, RED)],
        ),
        (
            "中の色なしは隠さない",
            &plain,
            &[((0.0, 40.0), Some(RED)), ((10.0, 20.0), None)],
            &[(0, 5, RED)],
        ),
        (
            "隣り合う同じ色は 1 つ",
            &plain,
            &[((0.0, 10.0), Some(RED)), ((10.0, 30.0), Some(RED))],
            &[(0, 4, RED)],
        ),
        (
            "離れた同じ色は 2 つ",
            &plain,
            &[((0.0, 10.0), Some(RED)), ((30.0, 40.0), Some(RED))],
            &[(0, 1, RED), (4, 1, RED)],
        ),
        (
            "空文字の字を挟んでも途切れない",
            &["", "あ", "", "い", ""],
            &[((-1.0, 21.0), Some(RED))],
            &[(0, 2, RED)],
        ),
        (
            "空文字の字だけ",
            &["あ", ""],
            &[((9.0, 11.0), Some(RED))],
            &[],
        ),
    ];
    for (what, texts, choices, want) in table {
        let ranges_of = |paint: fn(Option<(u8, u8, u8)>) -> ChoicePaint| {
            let segments: Vec<_> = (0..)
                .zip(choices)
                .map(|(ordinal, &(inline_range, color))| ChoiceRowSegment {
                    ordinal,
                    inline_range,
                    paint: paint(color),
                })
                .collect();
            marker_ranges(&line(texts), &segments)
        };
        fn triples<T: Copy>(list: &[(DWRITE_TEXT_RANGE, T)]) -> Vec<(u32, u32, T)> {
            list.iter()
                .map(|(range, value)| (range.startPosition, range.length, *value))
                .collect()
        }
        let text = ranges_of(|text| ChoicePaint {
            text,
            ..Default::default()
        });
        assert_eq!(triples(&text.text), want, "文字の色: {what}");
        assert!(text.underlines.is_empty(), "文字の色: {what}");
        // 赤を字の色の下線、青を決まった色の下線にする。
        fn pen(color: (u8, u8, u8)) -> MarkerPen {
            match color {
                RED => MarkerPen::Glyph,
                color => MarkerPen::Fixed(color),
            }
        }
        let underline = ranges_of(|color| ChoicePaint {
            underline: color.map(pen),
            ..Default::default()
        });
        let want: Vec<_> = want.iter().map(|&(at, len, c)| (at, len, pen(c))).collect();
        assert_eq!(triples(&underline.underlines), want, "下線: {what}");
        assert!(underline.text.is_empty(), "下線: {what}");
    }
}

/// 字の色の下線の区間は、作者の下線から決まった色の印と重なる所を除き、字の色の印の区間を足したもの。
#[test]
fn glyph_underlines_lose_fixed_marks_and_gain_glyph_colored_ones() {
    const FIXED: MarkerPen = MarkerPen::Fixed((0, 0, 0));
    const GLYPH: MarkerPen = MarkerPen::Glyph;
    let range = |(start_position, length)| DWRITE_TEXT_RANGE {
        startPosition: start_position,
        length,
    };
    type Ranges<'a> = &'a [(u32, u32)];
    type Marks<'a> = &'a [((u32, u32), MarkerPen)];
    let table: [(&str, Ranges, Marks, Ranges); 13] = [
        ("印なし", &[(0, 3), (5, 2)], &[], &[(0, 3), (5, 2)]),
        ("作者の下線なし", &[], &[((0, 3), FIXED)], &[]),
        ("同じ区間", &[(2, 3)], &[((2, 3), FIXED)], &[]),
        ("中を抜く", &[(0, 6)], &[((2, 2), FIXED)], &[(0, 2), (4, 2)]),
        (
            "端にかかる",
            &[(2, 4)],
            &[((0, 3), FIXED), ((5, 4), FIXED)],
            &[(3, 2)],
        ),
        (
            "接するだけ・離れている",
            &[(4, 2)],
            &[
                ((0, 1), FIXED),
                ((2, 2), FIXED),
                ((6, 1), FIXED),
                ((9, 1), FIXED),
            ],
            &[(4, 2)],
        ),
        (
            "2 つにまたがる",
            &[(0, 3), (3, 3)],
            &[((2, 2), FIXED)],
            &[(0, 2), (4, 2)],
        ),
        (
            "続く 2 つの印",
            &[(0, 6)],
            &[((1, 2), FIXED), ((3, 2), FIXED)],
            &[(0, 1), (5, 1)],
        ),
        ("字の色の印だけ", &[], &[((1, 3), GLYPH)], &[(1, 3)]),
        (
            "字の色の印と作者の下線が重なる",
            &[(0, 6)],
            &[((2, 2), GLYPH)],
            &[(0, 2), (2, 2), (4, 2)],
        ),
        (
            "字の色の印が作者の下線の端にかかる",
            &[(2, 4)],
            &[((0, 3), GLYPH), ((5, 4), GLYPH)],
            &[(0, 3), (3, 2), (5, 4)],
        ),
        (
            "字の色の印が作者の下線の前と後ろに在る",
            &[(4, 2)],
            &[((0, 1), GLYPH), ((6, 1), GLYPH)],
            &[(0, 1), (4, 2), (6, 1)],
        ),
        (
            "両方の印",
            &[(0, 6)],
            &[((1, 2), GLYPH), ((3, 2), FIXED)],
            &[(0, 1), (1, 2), (5, 1)],
        ),
    ];
    for (what, author, marks, want) in table {
        let author: Vec<_> = author.iter().copied().map(range).collect();
        let marks: Vec<_> = marks.iter().map(|&(at, pen)| (range(at), pen)).collect();
        let want: Vec<_> = want.iter().copied().map(range).collect();
        assert_eq!(glyph_underlines(&author, &marks), want, "{what}");
    }
}

/// 字の色の下線だけを持つ印の行は、同じ字に作者の下線を引いた行と 1 画素も違わない
/// （3 方式・2 倍率・面の端の行・途中の字も）。
#[test]
fn a_glyph_colored_marker_underline_is_the_authored_underline() {
    const LINED: ChoicePaint = ChoicePaint {
        fill: None,
        frame: None,
        underline: Some(MarkerPen::Glyph),
        text: None,
    };
    const GREEN: ChoicePaint = ChoicePaint {
        text: Some((20, 160, 60)),
        underline: None,
        ..LINED
    };
    const BLUE: ChoicePaint = ChoicePaint {
        underline: Some(MarkerPen::Fixed((30, 60, 210))),
        ..LINED
    };
    #[derive(Clone, Copy)]
    enum Look {
        Plain,
        Red,
        Big,
    }
    use Look::{Big, Plain, Red};
    type Case<'a> = (
        &'a str,
        [Look; 4],
        Range<usize>,
        &'a [(Range<usize>, ChoicePaint)],
        Range<usize>,
    );
    let cases: [Case; 9] = [
        ("飾りの無い字", [Plain; 4], 0..0, &[(1..4, LINED)], 1..4),
        ("作者の下線の後ろ", [Plain; 4], 0..2, &[(2..4, LINED)], 0..4),
        ("作者の下線の前", [Plain; 4], 2..4, &[(0..2, LINED)], 0..4),
        ("作者の下線の中", [Plain; 4], 0..4, &[(1..3, LINED)], 0..4),
        (
            "色が変わる",
            [Plain, Red, Red, Plain],
            0..0,
            &[(0..4, LINED)],
            0..4,
        ),
        (
            "作者の下線に続き、色が変わる",
            [Red, Red, Plain, Red],
            0..1,
            &[(1..4, LINED)],
            0..4,
        ),
        (
            "作者の下線に続き、大きさが変わる",
            [Plain, Big, Plain, Big],
            0..1,
            &[(1..4, LINED)],
            0..4,
        ),
        (
            "中の選択肢が字の色を決める",
            [Plain; 4],
            0..0,
            &[(0..4, LINED), (1..3, GREEN)],
            0..4,
        ),
        (
            "中の選択肢が決まった色の線を持つ",
            [Plain; 4],
            0..0,
            &[(0..4, LINED), (1..3, BLUE)],
            0..4,
        ),
    ];
    let mut rig = Rig::new();
    for mode in MODES {
        let mut lines = Lines::new(mode, (90, 47), 20, &["ｇあ・ｙ", "ｇあ・ｙ"]);
        let default = lines.font.looks.default.clone();
        for (what, looks, authored, choices, want) in &cases {
            let mut dressed = |row: usize, under: &Range<usize>, choices: &[_]| {
                let mut canvas = lines.with(row, 0..0, choices);
                let ResidentContent::Choice(line) = &mut canvas.residents[row].content else {
                    panic!("選択肢の行のはず");
                };
                for (at, g) in Arc::make_mut(&mut line.run.glyphs).iter_mut().enumerate() {
                    let mut look = TextLook {
                        underline: under.contains(&at),
                        ..default.clone()
                    };
                    match looks[at] {
                        Plain => {}
                        Red => look.color = (255, 0, 0),
                        Big => look.height *= 1.5,
                    }
                    g.style = lines.styles.intern(&look, &default);
                }
                canvas
            };
            let bare: Vec<_> = choices
                .iter()
                .map(|(at, paint)| {
                    let underline = paint.underline.filter(|pen| *pen != MarkerPen::Glyph);
                    (
                        at.clone(),
                        ChoicePaint {
                            underline,
                            ..*paint
                        },
                    )
                })
                .collect();
            let rows =
                [0, 1].map(|row| [dressed(row, authored, choices), dressed(row, want, &bare)]);
            let without = dressed(0, &(0..0), &bare);
            assert!(
                lines.fresh(&mut rig, &without, 1.0) != lines.fresh(&mut rig, &rows[0][1], 1.0),
                "前提: {mode:?} {what} 線が見える"
            );
            for k in [1.0, 1.25] {
                for (row, canvases) in rows.iter().enumerate() {
                    let what = format!("{mode:?} k={k} 行 {row} {what}");
                    let [marked, authored] =
                        canvases.each_ref().map(|c| lines.fresh(&mut rig, c, k));
                    let differ = marked.iter().zip(&authored).filter(|(a, b)| a != b).count();
                    assert_eq!(differ, 0, "{what}");
                }
                let [marked, authored] = rows[0]
                    .each_ref()
                    .map(|c| lines.midway(&mut rig, c, k, (vec![(1, 0.5)], hopping(2..3, 0.75))));
                assert!(marked == authored, "{mode:?} k={k} 途中の字 {what}");
            }
        }
    }
}

/// 枠の 4 本は重ならずに縁の 1 画素を覆い、2 画素より短い辺でも矩形の外へ出ない。
#[test]
fn frame_rects_stay_inside_and_never_overlap() {
    let area = |r: &RectF| {
        assert!(r.left <= r.right && r.top <= r.bottom, "裏返らない: {r:?}");
        (r.right - r.left) * (r.bottom - r.top)
    };
    for (w, h) in [
        (10.0, 6.0),
        (2.0, 5.0),
        (1.5, 5.0),
        (5.0, 1.5),
        (0.5, 0.5),
        (0.0, 3.0),
    ] {
        let outer = RectF {
            left: 3.0,
            top: 4.0,
            right: 3.0 + w,
            bottom: 4.0 + h,
        };
        let rects = frame_rects(outer);
        for (i, a) in rects.iter().enumerate() {
            assert!(
                a.left >= outer.left
                    && a.top >= outer.top
                    && a.right <= outer.right
                    && a.bottom <= outer.bottom,
                "{w}x{h}: 外へ出ない {a:?}"
            );
            for b in &rects[i + 1..] {
                let across = a.right.min(b.right) - a.left.max(b.left);
                let along = a.bottom.min(b.bottom) - a.top.max(b.top);
                assert!(
                    across <= 0.0 || along <= 0.0,
                    "{w}x{h}: 重ならない {a:?} {b:?}"
                );
            }
        }
        let inside = (w - 2.0f32).max(0.0) * (h - 2.0f32).max(0.0);
        let total: f32 = rects.iter().map(area).sum();
        assert_eq!(total, w * h - inside, "{w}x{h}: 縁の 1 画素を残らず覆う");
    }
}
