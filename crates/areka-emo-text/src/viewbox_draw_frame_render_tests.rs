use crate::bindings::IDWriteTextFormat;
use bevy_ecs::hierarchy::Children;

use super::test_support::{
    Rig, build, diff_rows, fresh_pixels, geo_model, glyph_items, opaque_count, require_hardware,
    table_with,
};
use super::{DrawStats, ViewboxExecutor};
use crate::canvas::{ContentCanvas, ResidentContent};
use crate::draw::{FontCatalog, FontFace, ResolvedFont, create_text_format};
use crate::layout::VisibleWindow;
use crate::look::TextLook;
use crate::region::{ScaleContract, TextRegion};
use crate::state::TextItem;
use crate::surface::TextSurface;
use crate::writing::WritingMode;

fn line_node_count(rig: &mut Rig, surface: &TextSurface) -> usize {
    let scroll = surface.scroll_node();
    rig.tree_world()
        .get::<Children>(scroll)
        .map_or(0, |c| c.len())
}

/// content ありの初回フレーム → render `Ok(true)`・read_back に
/// content の非透明ピクセルが現れる（初回は全部の行を 1 度ずつ記録する）。
#[test]
fn initial_frame_renders_content() {
    let mut rig = Rig::new();
    let image = (80u32, 40u32);
    let mut surface = rig.attach(image, 1.0);
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0, None);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");

    let items = glyph_items("■■");
    let (canvas, window) = build(&items, &region, mode, 10.0);
    let changed = exec
        .render(
            &canvas,
            &window,
            &font,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
        .expect("render 失敗");
    assert!(
        changed,
        "content ありの初回フレームは変化あり（present 要）"
    );

    let bytes = rig.read(&surface);
    assert!(
        opaque_count(&bytes) > 0,
        "初回描画で content の非透明ピクセルが現れる"
    );

    let stats: DrawStats = exec.stats();
    assert_eq!(
        stats.line_records, 1,
        "初回は 1 行の住人をちょうど 1 度記録する"
    );
}

/// 台詞の切れ目の消去: 次フレームに別の字があれば、そのフレームで全面を消して字を描く
/// （透明のフラッシュを挟まない）＝描いた面が新しく付けた区画の 1 フレーム目と画素で一致し、
/// `full_clears` はちょうど 1 増える。次の同じ入力は何も数えない。見える行の無い消去は行の節を
/// 全部消し、`full_clears` を 1 増やす。
#[test]
fn request_clear_draws_same_frame_glyphs_and_counts_one_clear() {
    let mut rig = Rig::new();
    let image = (80u32, 40u32);
    let mut surface = rig.attach(image, 1.0);
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0, None);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let render = |exec: &mut ViewboxExecutor,
                  rig: &mut Rig,
                  surface: &mut TextSurface,
                  canvas: &ContentCanvas,
                  window: &VisibleWindow| {
        exec.render(
            canvas,
            window,
            &font,
            mode,
            &contract,
            surface,
            rig.tree_world(),
        )
        .expect("render 失敗")
    };

    let (canvas_a, window_a) = build(&glyph_items("■■■■"), &region, mode, 10.0);
    render(&mut exec, &mut rig, &mut surface, &canvas_a, &window_a);
    assert!(
        opaque_count(&rig.read(&surface)) > 0,
        "content A の非透明ピクセルが現れる"
    );
    let full_before = exec.stats().full_clears;

    exec.request_clear();
    let (canvas_b, window_b) = build(&glyph_items("あ"), &region, mode, 10.0);
    assert!(render(
        &mut exec,
        &mut rig,
        &mut surface,
        &canvas_b,
        &window_b
    ));
    let drawn = rig.read(&surface);
    assert!(opaque_count(&drawn) > 0, "消去のフレームで字 B が描かれる");
    let fresh = fresh_pixels(
        &mut rig, image, &canvas_b, &window_b, &font, mode, &contract,
    );
    assert!(
        fresh == drawn,
        "消去と同じフレームの面が新しい区画の 1 フレーム目と画素で一致する（食い違う行: {:?}）",
        diff_rows(&fresh, &drawn, image.0, image.1)
    );
    assert_eq!(
        exec.stats().full_clears,
        full_before + 1,
        "消去の要求が立っていたフレームを 1 と数える"
    );

    assert!(
        !render(&mut exec, &mut rig, &mut surface, &canvas_b, &window_b),
        "同じ入力の再フレームは変化なし"
    );
    assert_eq!(
        rig.read(&surface),
        drawn,
        "同じ入力の再フレームは面を変えない"
    );
    assert_eq!(
        exec.stats().full_clears,
        full_before + 1,
        "要求の下りた後のフレームは full_clears を増やさない"
    );

    exec.request_clear();
    let (canvas_e, window_e) = build(&[], &region, mode, 10.0);
    render(&mut exec, &mut rig, &mut surface, &canvas_e, &window_e);
    assert_eq!(
        line_node_count(&mut rig, &surface),
        0,
        "行の無い消去は行の節を全部消す"
    );
    assert_eq!(
        exec.stats().full_clears,
        full_before + 2,
        "行の無い消去も 1 と数える"
    );
}

/// 台詞の切れ目: `request_clear` がブラシの記憶を空にし、書体の台帳の台詞を進める。
#[test]
fn request_clear_forgets_brushes_and_advances_the_talk() {
    let mut rig = Rig::new();
    let image = (40u32, 20u32);
    let mut surface = rig.attach(image, 1.0);
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0, None);
    let red = TextLook {
        color: (255, 0, 0),
        ..font.looks.default.clone()
    };
    let (styles, id) = table_with(&red, &font.looks.default);
    let (mut canvas, window) = build(&glyph_items("あ"), &region, mode, 10.0);
    for r in &mut canvas.residents {
        if let ResidentContent::GlyphRun(run) = &mut r.content {
            std::sync::Arc::make_mut(&mut run.glyphs)
                .iter_mut()
                .for_each(|g| g.style = id);
        }
    }
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    exec.render_styled(
        &canvas,
        &window,
        &font,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
        &styles,
    )
    .expect("render_styled 失敗");
    assert_eq!(exec.brushes.len(), 1, "赤のブラシを 1 本覚える");
    let epoch = exec.fonts.talk_epoch();

    exec.request_clear();
    assert_eq!(exec.brushes.len(), 0, "消去の要求でブラシの記憶が空になる");
    assert_eq!(exec.fonts.talk_epoch(), epoch + 1, "台帳の台詞が 1 進む");
}

/// 候補列が同じでも、台詞の切れ目の後に別の書体へ解けたら、残した行も記録し直す。
#[test]
fn rows_are_recorded_again_when_a_font_name_resolves_to_another_face_after_a_clear() {
    let ledger = |family: &str| {
        let installed = ["MS Gothic", "Yu Gothic UI"];
        let face = FontFace::regular(family);
        std::rc::Rc::new(FontCatalog::with_faces(&installed, &[("かざり", face)]))
    };
    let mut rig = Rig::new();
    require_hardware(rig.core());
    let image = (80u32, 40u32);
    let mut surface = rig.attach(image, 1.0);
    let (mode, model) = (WritingMode::HorizontalTb, geo_model(Some(20)));
    let font = ResolvedFont::resolve(&model);
    let region = TextRegion::resolve(&model, image, mode);
    let look = TextLook {
        name: vec!["かざり".to_owned()].into(),
        ..font.looks.default.clone()
    };
    let (styles, id) = table_with(&look, &font.looks.default);
    let (mut canvas, window) = build(&glyph_items("あg"), &region, mode, 20.0);
    let ResidentContent::GlyphRun(run) = &mut canvas.residents[0].content else {
        panic!("字の行のはず");
    };
    for g in std::sync::Arc::make_mut(&mut run.glyphs) {
        g.style = id;
    }
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let mut talk = |fonts: &std::rc::Rc<FontCatalog>| {
        exec.request_clear();
        exec.fonts = std::rc::Rc::clone(fonts);
        let drawn = exec
            .render_styled(
                &canvas,
                &window,
                &font,
                mode,
                &ScaleContract::new(1.0, None),
                &mut surface,
                rig.tree_world(),
                &styles,
            )
            .expect("render_styled 失敗");
        assert!(drawn, "行の在る消去は描き替えたと答える");
        (exec.stats().line_records, rig.read(&surface))
    };
    let (gothic, yu) = (ledger("MS Gothic"), ledger("Yu Gothic UI"));
    let before = talk(&gothic);
    assert_eq!(before.0, 1);
    assert_eq!(talk(&gothic).0, 1, "同じ書体なら記録し直さない");
    let after = talk(&yu);
    assert_eq!(after.0, 2, "別の書体");
    assert!(after.1 != before.1, "別の書体の画素");
    assert_eq!(talk(&yu).0, 2, "替わった後の書体のままなら残す");
}

fn multiline_items(chars: &[&str]) -> Vec<TextItem> {
    let mut items = Vec::new();
    for (i, &ch) in chars.iter().enumerate() {
        if i > 0 {
            items.push(TextItem::LineBreak { ratio: 1.0 });
        }
        items.push(TextItem::glyph(ch));
    }
    items
}

/// フォント（高さ）変更を注入すると format と行キャッシュが組み直され、覚えた行の鍵を忘れて全住人が
/// 記録し直される（`line_records` 増分＝全 GlyphRun 住人数・`line_layout_creations` 増分＝全住人数
/// ＝キャッシュ破棄で全再生成・`full_clears` 不変・read_back は font B の content で非透明）。
///
/// canvas と可視窓は font A のまま変えない＝ふつうの差分なら何も記録しない入力（対照で 0 を確かめる）
/// なので、全住人の記録し直しは組み直しだけから来る。
#[test]
fn font_change_forgets_prev_and_redraws_full_domain() {
    let mut rig = Rig::new();
    let image = (120u32, 120u32);
    let mut surface = rig.attach(image, 1.0);
    let mode = WritingMode::HorizontalTb;
    let contract = ScaleContract::new(1.0, None);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");

    let chars = ["あ", "い", "う"];
    let items = multiline_items(&chars);

    let font_a = ResolvedFont::resolve(&geo_model(Some(10)));
    let region_a = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let (canvas_a, window_a) = build(&items, &region_a, mode, 10.0);
    let total = canvas_a.residents.len();
    assert_eq!(
        total, 3,
        "3 行の GlyphRun 住人（全住人の記録し直しを数える台）"
    );
    exec.render(
        &canvas_a,
        &window_a,
        &font_a,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
    )
    .expect("font A render 失敗");
    let before_control = exec.stats().line_records;
    assert!(
        !exec
            .render(
                &canvas_a,
                &window_a,
                &font_a,
                mode,
                &contract,
                &mut surface,
                rig.tree_world(),
            )
            .expect("font A 再 render 失敗"),
        "前提: 同じ入力は変化なし"
    );
    let stats_a = exec.stats();
    assert_eq!(
        stats_a.line_records, before_control,
        "前提: 同じ入力のふつうの差分は 0 行を記録する"
    );
    let full_before = stats_a.full_clears;

    let font_b = ResolvedFont::resolve(&geo_model(Some(14)));
    let changed = exec
        .render(
            &canvas_a,
            &window_a,
            &font_b,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
        .expect("font B render 失敗");
    assert!(
        changed,
        "font 変更フレームは変化あり（組み直しで覚えた行を忘れ、全部記録し直す）"
    );
    let stats_b = exec.stats();

    assert_eq!(
        stats_b.line_records - stats_a.line_records,
        total as u64,
        "組み直しのフレームは全 GlyphRun 住人を記録し直す"
    );
    assert_eq!(
        stats_b.line_layout_creations - stats_a.line_layout_creations,
        total as u64,
        "行キャッシュ破棄ゆえ全住人ぶん行レイアウトを再生成する"
    );
    assert_eq!(stats_b.full_clears, full_before, "組み直しは消去を数えない");
    assert!(
        opaque_count(&rig.read(&surface)) > 0,
        "font B の content が描かれる（透明のままでない）"
    );
}

/// 束縛書式の記憶の鍵は書式を決める値すべてを見る。同じ実行部で、先頭の
/// 候補・大きさ・書字方向が同じで既定の見た目の太字・斜体だけが違うフォントを続けて描くと、
/// 書式が組み直され、2 度目の束縛書式の太さ・斜体が新しい値（同じ経路で作った書式の値）になる。
#[test]
fn bold_or_italic_only_change_rebuilds_the_bound_format() {
    let mut rig = Rig::new();
    let image = (80u32, 40u32);
    let mut surface = rig.attach(image, 1.0);
    let mode = WritingMode::HorizontalTb;
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0, None);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let (canvas, window) = build(&glyph_items("■■"), &region, mode, 10.0);

    let font_a = ResolvedFont::resolve(&geo_model(Some(10)));
    let mut font_b = font_a.clone();
    font_b.looks.default.bold = true;
    font_b.looks.default.italic = true;

    let bound = |exec: &ViewboxExecutor| {
        let (_, format) = exec.format.as_ref().expect("描いた後は書式を持つ");
        unsafe { (format.GetFontWeight(), format.GetFontStyle()) }
    };

    exec.render(
        &canvas,
        &window,
        &font_a,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
    )
    .expect("font A render 失敗");
    let first = bound(&exec);
    let creations_a = exec.stats().line_layout_creations;
    let records_a = exec.stats().line_records;

    let changed = exec
        .render(
            &canvas,
            &window,
            &font_b,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
        .expect("font B render 失敗");
    let second = bound(&exec);
    assert!(changed, "太字・斜体だけの変更フレームは変化あり");
    assert_eq!(
        exec.stats().line_records - records_a,
        canvas.residents.len() as u64,
        "太字・斜体だけの変更でも全住人を記録し直す（古い絵を残さない）"
    );

    let expected =
        create_text_format(&exec.dwrite, &exec.fonts.pick(&font_b), mode).expect("期待値の書式");
    let expected = expected.as_interface::<IDWriteTextFormat>();
    // SAFETY: Windows API 境界。生きている書式の値を読むだけ。
    let expected = unsafe { (expected.GetFontWeight(), expected.GetFontStyle()) };
    assert_ne!(first, expected, "弁別の前提: 太字・斜体で書式の値が変わる");
    assert_eq!(
        second, expected,
        "太字・斜体だけの変更でも束縛書式が組み直され新しい値になる"
    );
    assert!(
        exec.stats().line_layout_creations > creations_a,
        "組み直しで行キャッシュも捨てられ行レイアウトを作り直す"
    );
}

/// 字送りのフレームごとに既定の文字色のブラシを作らない。ブラシは台詞のあいだ 1 つ
/// （`request_clear` で捨てて次の台詞で 1 つ作る）。
#[test]
fn typing_frames_reuse_the_default_brush() {
    let mut rig = Rig::new();
    let image = (320u32, 122u32);
    let mut surface = rig.attach(image, 1.0);
    let mode = WritingMode::HorizontalTb;
    let model = geo_model(Some(28));
    let font = ResolvedFont::resolve(&model);
    let region = TextRegion::resolve(&model, image, mode);
    let contract = ScaleContract::new(1.0, None);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let mut frame = |exec: &mut ViewboxExecutor, rig: &mut Rig, text: &str| {
        let (canvas, window) = build(&glyph_items(text), &region, mode, font.height);
        exec.render(
            &canvas,
            &window,
            &font,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
        .unwrap_or_else(|e| panic!("{text}: render 失敗: {e:?}"));
        assert!(
            opaque_count(&rig.read(&surface)) > 0,
            "{text}: 面に墨が無い"
        );
    };
    for text in ["あ", "あい", "あいう", "あいうえ", "あいうえお"] {
        frame(&mut exec, &mut rig, text);
    }
    assert_eq!(exec.created, 1, "5 フレームでブラシは 1 つだけ作る");
    exec.request_clear();
    for text in ["か", "かき"] {
        frame(&mut exec, &mut rig, text);
    }
    assert_eq!(exec.created, 2, "台詞の切れ目でブラシを捨てて 1 つ作り直す");
}

/// 選択肢の帯の超過分は既定の字の高さでなく、その行の丈（`run.size` の行送りの軸＝
/// `resident_rect` と同じ）と比べる。既定 28・行の em 14・横書きの帯 15（寄せ 1）なら超過は 2
/// （横書きの寄せは 0 以上・縦書きは帯 17（寄せ −1））。
#[test]
fn choice_band_overflow_uses_row_extent_not_default_height() {
    use super::render::expand_overhang_for_band;
    use crate::viewbox::LineOverhang;
    let none = LineOverhang::default();
    let h = expand_overhang_for_band(none, 15.0, 1.0, (40.0, 14.0), WritingMode::HorizontalTb);
    assert_eq!(h.bottom, 2.0, "横書き: 帯の下端 16 − 行の丈 14");
    assert_eq!(h.top, 0.0, "横書き: 寄せは 0 以上ゆえ上へは広げない");
    let v = expand_overhang_for_band(none, 17.0, -1.0, (14.0, 40.0), WritingMode::VerticalRl);
    assert_eq!(v.right, 2.0, "縦書き: 帯の右端 16 − 列の丈 14");
    assert_eq!(v.left, 1.0, "縦書き: 負の寄せの分だけ左へ");
}

/// 画像・サーフェスの型シームの住人は描く実体を持たない: 描いても失敗せず、行の節も足さず、
/// `error!` も残さない。
#[test]
fn image_and_surface_seam_residents_draw_nothing_and_do_not_fail() {
    use crate::canvas::{ImageSeam, RegionTransform, Resident, SurfaceSeam, TextEffects};

    let mut rig = Rig::new();
    let image = (120u32, 60u32);
    let mut surface = rig.attach(image, 1.0);
    let font = ResolvedFont::resolve(&geo_model(None));
    let mode = WritingMode::HorizontalTb;
    let contract = ScaleContract::new(1.0, None);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let canvas = ContentCanvas {
        residents: vec![
            Resident {
                content: ResidentContent::Image(ImageSeam::default()),
                transform: RegionTransform::translation(5.0, 5.0),
                effects: TextEffects::default(),
            },
            Resident {
                content: ResidentContent::Surface(SurfaceSeam::default()),
                transform: RegionTransform::identity(),
                effects: TextEffects::default(),
            },
        ],
        size: (120.0, 60.0),
    };
    let window = VisibleWindow {
        first_visible_line: 0,
        block_offset: 0.0,
    };

    let (result, counts) = log_capture_kit::count_levels(|| {
        exec.render(
            &canvas,
            &window,
            &font,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
        )
    });
    assert!(
        !result.expect("シーム住人があっても render は成功する"),
        "描く実体が無いので変化なし"
    );
    assert_eq!(counts.error, 0);
    assert_eq!(line_node_count(&mut rig, &surface), 0, "行の節を足さない");
}
