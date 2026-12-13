//! `viewbox_draw_underline.rs` の兄弟檻。実 DirectWrite（と、ブラシを作る所だけ実 GPU の D2D）で固定する。
//!
//! | § | 内容 |
//! |---|---|
//! | §1 | 横書きの線の上端がベースラインと一致し、太さが書体の `underlineThickness`×大きさ÷upem と一致する（Yu Gothic UI 28・ＭＳ ゴシック 12・Segoe UI 16） |
//! | §2 | 集めた後に区間の下線が立てる前の状態へ戻る（区間の外と、もともと立っていた所を含む） |
//! | §3 | 集めるのが失敗しても戻し、`error!` を残して `Err` |
//! | §4 | 描画効果のブラシを持ち、無い・写せない効果は既定の文字色の印（`None`） |
//! | §5 | `render_styled` の中で集めるのに失敗したフレームは提示を見送り（面は前のまま）、次のフレームで再試行して塗る。変化の無いフレームは集めない。失敗を仕込むのは行の生成のときの集め（可謬・plan より前）で、Phase 1 の `collect_underlines(...)?` は `apply_color_ranges` と同じ BeginDraw 前の `?` の結線を使う。Phase 1 で戻すのに失敗した行は保持庫から外し、次のフレームで作り直す |
//! | §6 | 縦書き（2 方向・3 書体・拡大率 1.0／1.25／1.5・整数でない原点）の areka の塗り方（集める → `stroke_rect` → 字の後に `FillRectangle`）が、D2D 自身の下線（`SetUnderline` を焼いた `DrawTextLayout`）と、覆う画素の範囲が同じ・各画素の各成分の差 4/255 以下で一致する |
//! | §7 | 既定の見た目が下線つきのバルーンでは、飾りの無い行にも線が出る＝全部の字に下線を積んだ行とバイトで一致し、線の無い行とは違う |
//! | §8 | 線を面の内側へ寄せた最下行の後に 1 行送ったフレームが、同じ中身を 1 フレームで全部描いた面とバイトで一致する（寄せた線が送られて字の下に残らない・実 GPU） |
//! | §9 | 右から左の横書き（右から左の段落のアラビア文字・左から右の段落の中のアラビア文字の区間）の areka の塗り方を `offset` だけ下げると、D2D 自身の下線と覆う画素の範囲が同じ・各成分の差 4/255 以下で一致する（実 GPU） |
//! | §10 | 受け手は `Send + Sync + 'static`。記録の錠が毒か再入で取れないと、受け手と呼び手が `error!` を残し、集めは `Err` |

use crate::bindings::{
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, ID2D1Brush, ID2D1DeviceContext, ID2D1SolidColorBrush,
};
use crate::bindings::{
    DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_TEXT_RANGE, IDWriteFactory2, IDWriteTextFormat,
    IDWriteTextLayout,
};
use crate::draw::test_support::shared_factory;
use windows_core::{BOOL, HSTRING, IUnknown, Interface};
use wintf::ecs::types::ColorF;

use super::super::test_support::{
    Rig, default_and_decorated_strokes, draw_offscreen, live_diff_model_font,
};
use super::{FAIL_RECORDING, FAIL_RESTORE, UnderlineRecorder, collect_underlines, draw_recording};
use crate::TextLayerError;
use crate::draw::{ResolvedFont, create_text_format};
use crate::underline::{ReadingAxis, stroke_rect};
use crate::writing::WritingMode;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::world::World;

/// 実機の書体と大きさ（実機で見た Yu Gothic UI 28・既定の ＭＳ ゴシック 12・欧文の Segoe UI 16）。
const FONTS: &[(&str, u32, &str)] = &[
    ("Yu Gothic UI", 28, "あいうえお"),
    ("ＭＳ ゴシック", 12, "あいうえお"),
    ("Segoe UI", 16, "underline"),
];

/// 位置の比べの許し（f32 の丸めだけ）。
const EPS: f32 = 1e-3;

fn factory() -> IDWriteFactory2 {
    shared_factory().expect("DWrite factory が作れる")
}

/// 本番と同じ生成経路（`create_text_format`）の横書きの format と行の TextLayout。
fn layout(
    factory: &IDWriteFactory2,
    name: &str,
    height: u32,
    text: &str,
) -> (IDWriteTextFormat, IDWriteTextLayout) {
    let font = ResolvedFont::resolve(&live_diff_model_font(Some(name), Some(height)));
    let format =
        create_text_format(factory, &font, WritingMode::HorizontalTb).expect("TextFormat が作れる");
    let format = format.as_interface::<IDWriteTextFormat>().clone();
    let text = HSTRING::from(text);
    // SAFETY: Windows API 境界。`text` は呼び出しの間生きている UTF-16 の列で、長さはその要素の数。
    let layout = unsafe {
        factory.CreateTextLayout(text.as_ptr(), text.len() as u32, &format, 4096.0, 4096.0)
    }
    .expect("行の TextLayout が作れる");
    (format, layout)
}

/// 書体の設計値（システムのフォント集から名前で引く・標準の太さ・幅・字形）。
fn font_metrics(factory: &IDWriteFactory2, family: &str) -> DWRITE_FONT_METRICS {
    unsafe {
        let mut collection = None;
        factory
            .GetSystemFontCollection(&mut collection, false)
            .ok()
            .expect("システムのフォント集");
        let collection = collection.expect("フォント集がある");
        let mut index = 0;
        let mut exists = BOOL(0);
        collection
            .FindFamilyName(HSTRING::from(family).as_ptr(), &mut index, &mut exists)
            .ok()
            .expect("FindFamilyName");
        assert!(exists.as_bool(), "{family} がこの機械に入っている");
        let font = collection
            .GetFontFamily(index)
            .expect("GetFontFamily")
            .GetFirstMatchingFont(
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
            )
            .expect("GetFirstMatchingFont");
        let mut metrics = DWRITE_FONT_METRICS::default();
        font.GetMetrics(&mut metrics);
        metrics
    }
}

/// 1 行目のベースライン（行の上端からの距離・行の上端は 0）。
fn first_baseline(layout: &IDWriteTextLayout) -> f32 {
    let mut lines = [DWRITE_LINE_METRICS::default(); 4];
    let mut count = 0;
    // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の変数で、配列なら長さはその要素の数。
    unsafe { layout.GetLineMetrics(Some(lines.as_mut_ptr()), lines.len() as u32, &mut count) }
        .ok()
        .expect("GetLineMetrics");
    assert_eq!(count, 1, "1 行に収まる");
    lines[0].baseline
}

/// 位置ごとの下線の有無。
fn underline_at(layout: &IDWriteTextLayout, position: u32) -> bool {
    let mut has = BOOL(0);
    // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の変数で、配列なら長さはその要素の数。
    unsafe { layout.GetUnderline(position, &mut has, None) }
        .ok()
        .expect("GetUnderline");
    has.as_bool()
}

fn range(start: u32, length: u32) -> DWRITE_TEXT_RANGE {
    DWRITE_TEXT_RANGE {
        startPosition: start,
        length,
    }
}

// ────────────────────────── §1 上端はベースライン・太さは書体の値

/// 3 書体・拡大率 1.0／1.25／1.5 で、横書きの線の上端が `GetLineMetrics` のベースライン
/// （D2D の描画と同じく装置の画素へ寄せた位置＝`round(baseline × k) ÷ k`。字もこの位置に描かれる）
/// と一致し、太さが書体の `underlineThickness`×大きさ÷upem と一致する（拡大率によらない）。
#[test]
fn horizontal_stroke_top_is_the_baseline_and_thickness_is_the_fonts_value() {
    let factory = factory();
    for &(name, height, text) in FONTS {
        let (_format, layout) = layout(&factory, name, height, text);
        let length = text.encode_utf16().count() as u32;
        let baseline = first_baseline(&layout);
        let m = font_metrics(&factory, name);
        let thickness = m.underlineThickness as f32 * height as f32 / m.designUnitsPerEm as f32;
        for k in [1.0f32, 1.25, 1.5] {
            let recorded = collect_underlines(&layout, &[range(0, length)], k, (0.0, 0.0))
                .expect("集められる");
            assert_eq!(recorded.len(), 1, "{name} k={k}: 区間 1 つに線 1 本");
            let raw = recorded[0].raw;
            assert_eq!(raw.reading, ReadingAxis::LeftToRight, "{name}");

            let snapped = (baseline * k + 0.5).floor() / k;
            let rect = stroke_rect(&raw);
            assert!(
                (rect.top - snapped).abs() < EPS,
                "{name} {height} k={k}: 線の上端 {} が画素へ寄せたベースライン {snapped}（寄せる前 {baseline}）と一致",
                rect.top
            );
            assert!(
                (raw.thickness - thickness).abs() < EPS,
                "{name} {height} k={k}: 太さ {} が書体の値 {thickness} と一致",
                raw.thickness
            );
            assert!(raw.width > 0.0, "{name}: 幅は正");
            assert!(
                recorded[0].brush.is_none(),
                "{name}: 描画効果なし＝既定の文字色"
            );
        }
    }
}

/// 右から左の行の線は、DirectWrite が字を置いた範囲（`HitTestTextRange`）と左右の端が一致する。
#[test]
fn right_to_left_stroke_spans_the_hit_test_range_of_the_text() {
    let factory = factory();
    let text = "\u{633}\u{644}\u{627}\u{645}";
    let (_format, layout) = layout(&factory, "Segoe UI", 16, text);
    // SAFETY: Windows API 境界。生きている行の属性を変えるだけ。
    unsafe { layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT) }
        .ok()
        .expect("向き");
    let length = text.encode_utf16().count() as u32;
    let mut hit = [DWRITE_HIT_TEST_METRICS::default(); 4];
    let mut count = 0;
    // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の変数で、配列なら長さはその要素の数。
    unsafe {
        layout.HitTestTextRange(
            0,
            length,
            0.0,
            0.0,
            Some(hit.as_mut_ptr()),
            hit.len() as u32,
            &mut count,
        )
    }
    .ok()
    .expect("HitTestTextRange");
    assert_eq!(count, 1, "1 つの範囲");
    let (left, right) = (hit[0].left, hit[0].left + hit[0].width);

    let recorded =
        collect_underlines(&layout, &[range(0, length)], 1.0, (0.0, 0.0)).expect("集められる");
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].raw.reading, ReadingAxis::RightToLeft);
    let rect = stroke_rect(&recorded[0].raw);
    assert!(
        (rect.left - left).abs() < 0.5 && (rect.right - right).abs() < 0.5,
        "線 {}..{} が字の範囲 {left}..{right} と一致",
        rect.left,
        rect.right
    );
}

// ────────────────────────── §2 集めた後に区間の下線が戻る

/// 区間に下線を立てて集めた後、各位置の下線は立てる前の状態（もともと立っていた位置は真・
/// ほかは偽）へ戻る。離れた 2 区間はそれぞれ 1 本ずつ集まる。
#[test]
fn collecting_restores_the_underline_state_of_each_range() {
    let factory = factory();
    let (_format, layout) = layout(&factory, "ＭＳ ゴシック", 12, "あいうえお");
    // SAFETY: Windows API 境界。生きている行の属性を変えるだけ。
    unsafe { layout.SetUnderline(true, range(1, 1)) }
        .ok()
        .expect("元からの下線");
    let before: Vec<bool> = (0..5).map(|p| underline_at(&layout, p)).collect();
    assert_eq!(before, [false, true, false, false, false]);

    let recorded = collect_underlines(&layout, &[range(0, 2), range(3, 2)], 1.0, (0.0, 0.0))
        .expect("集められる");
    assert_eq!(recorded.len(), 2, "離れた 2 区間で 2 本");

    let after: Vec<bool> = (0..5).map(|p| underline_at(&layout, p)).collect();
    assert_eq!(after, before, "集めた後は立てる前と同じ");
}

// ────────────────────────── §3 失敗しても戻す・error!＋Err

/// 記録の途中で失敗しても区間の下線は戻り、`error!` を残して `Err` を返す。
#[test]
fn a_failed_collection_still_restores_and_logs_an_error() {
    let factory = factory();
    let (_format, layout) = layout(&factory, "ＭＳ ゴシック", 12, "あいう");
    FAIL_RECORDING.set(true);
    let (result, counts) = log_capture_kit::count_levels(|| {
        collect_underlines(&layout, &[range(0, 3)], 1.0, (0.0, 0.0))
    });
    FAIL_RECORDING.set(false);
    assert!(
        matches!(result, Err(TextLayerError::Device { .. })),
        "失敗は Device の Err"
    );
    assert_eq!(counts.error, 1, "error! が 1 行残る");
    assert!(
        (0..3).all(|p| !underline_at(&layout, p)),
        "失敗しても区間の下線は戻る"
    );
}

// ────────────────────────── §4 描画効果 → ブラシ・写せなければ既定の文字色

/// ブラシの描画効果はそのブラシとして持ち、効果の無い区間と、ブラシでない効果の区間は
/// 既定の文字色の印（`None`）になる。
#[test]
fn drawing_effect_becomes_a_brush_or_the_default_color_marker() {
    let mut rig = Rig::new();
    let dc = rig
        .core()
        .d2d_device()
        .expect("D2D デバイス")
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("D2D DC");
    let red = ColorF {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let brush = dc
        .create_solid_color_brush(&red)
        .expect("ブラシ")
        .as_interface::<ID2D1SolidColorBrush>()
        .clone();

    let factory = factory();
    let (format, layout) = layout(&factory, "ＭＳ ゴシック", 12, "あいう");
    let not_a_brush: IUnknown = format.cast().expect("IUnknown");
    unsafe {
        layout
            .SetDrawingEffect(&brush, range(0, 1))
            .ok()
            .expect("ブラシの効果");
        layout
            .SetDrawingEffect(&not_a_brush, range(2, 1))
            .ok()
            .expect("ブラシでない効果");
    }

    let recorded =
        collect_underlines(&layout, &[range(0, 3)], 1.0, (0.0, 0.0)).expect("集められる");
    assert_eq!(recorded.len(), 3, "効果の切れ目ごとに 1 本");
    let expected: ID2D1Brush = brush.cast().expect("ID2D1Brush");
    assert_eq!(
        recorded[0].brush.as_ref().map(Interface::as_raw),
        Some(expected.as_raw()),
        "ブラシの効果はそのブラシ"
    );
    assert!(recorded[1].brush.is_none(), "効果なし＝既定の文字色");
    assert!(recorded[2].brush.is_none(), "写せない効果＝既定の文字色");
}

// ────────────────────────── §5 描く段: 集めるのに失敗したフレームは見送り、次のフレームで再試行

/// 下線の行を描くフレームで集めるのに失敗すると、`error!` を残して `Err` を返し、そのフレームは
/// 行の節を足さない（区画は前のまま）。次のフレームで再試行して塗る。変化の無いフレームは集めない
/// （失敗を仕込んでも `Ok(false)`）。
///
/// 失敗が当たるのは、最初に集める所＝行の生成のとき（行の保持庫・可謬・記録より前）の集めで
/// ある（失敗した行は保持庫に入らないので、次のフレームで行の生成からやり直す）。記録で行ごとに呼ぶ
/// `collect_underlines(...)?` で戻すのに失敗した行の扱いは
/// `a_failed_restore_forgets_the_line_and_the_next_frame_rebuilds_it` が確かめる。
#[test]
fn a_failed_collection_skips_the_frame_and_the_next_frame_retries() {
    use super::super::ViewboxExecutor;
    use super::super::test_support::{build, geo_model, glyph_items, opaque_count};
    use crate::look::{StyleTable, TextLook};
    use crate::region::{ScaleContract, TextRegion};

    let mut rig = Rig::new();
    let image = (60u32, 30u32);
    let mut surface = rig.attach(image, 1.0);
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(12)));
    let region = TextRegion::resolve(&geo_model(Some(12)), image, mode);
    let contract = ScaleContract::new(1.0, None);
    let default = &font.looks.default;
    let mut styles = StyleTable::default();
    let under = styles.intern(
        &TextLook {
            underline: true,
            ..default.clone()
        },
        default,
    );
    let (mut canvas, window) = build(&glyph_items("あい"), &region, mode, 12.0);
    if let crate::canvas::ResidentContent::GlyphRun(run) = &mut canvas.residents[0].content {
        for glyph in std::sync::Arc::make_mut(&mut run.glyphs) {
            glyph.style = under;
        }
    }
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    let mut render = |surface: &mut crate::surface::TextSurface, world: &mut World| {
        exec.render_styled(
            &canvas, &window, &font, mode, &contract, surface, world, &styles,
        )
    };

    FAIL_RECORDING.set(true);
    let (failed, counts) = log_capture_kit::count_levels(|| render(&mut surface, rig.tree_world()));
    FAIL_RECORDING.set(false);
    assert!(
        matches!(failed, Err(TextLayerError::Device { .. })),
        "集めるのに失敗したフレームは Err"
    );
    assert!(counts.error >= 1, "error! が残る");
    let scroll = surface.scroll_node();
    assert!(
        rig.tree_world().get::<Children>(scroll).is_none(),
        "失敗したフレームは行の節を足さない（区画は前のまま）"
    );

    assert!(
        render(&mut surface, rig.tree_world()).expect("次のフレームは再試行して描く"),
        "描いた"
    );
    let painted = rig.read(&surface);
    assert!(opaque_count(&painted) > 0, "字と線が描かれた");

    FAIL_RECORDING.set(true);
    let unchanged = render(&mut surface, rig.tree_world());
    FAIL_RECORDING.set(false);
    assert!(
        matches!(unchanged, Ok(false)),
        "変化の無いフレームは集めない（失敗を仕込んでも Ok(false)）: {unchanged:?}"
    );
    assert_eq!(rig.read(&surface), painted, "面は変わらない");
}

/// Phase 1 で保持庫の行に下線を立てて集めた後、戻すのに失敗したフレームは、その行を
/// 保持庫から外す（下線が立ったままの行を次のフレームで引き当てて DirectWrite の下線と areka の
/// 線を二重に描かない）。次のフレームは行を作り直す。見るのは外したことと作り直した回数——絵の
/// 比較は、DirectWrite の下線と areka の線が同じ所に重なり二重に描いても変わらないので檻にならない。
#[test]
fn a_failed_restore_forgets_the_line_and_the_next_frame_rebuilds_it() {
    use super::super::ViewboxExecutor;
    use super::super::test_support::{build, geo_model, glyph_items};
    use crate::look::{StyleTable, TextLook};
    use crate::region::{ScaleContract, TextRegion};

    let mut rig = Rig::new();
    let image = (60u32, 30u32);
    let mode = WritingMode::HorizontalTb;
    let font = ResolvedFont::resolve(&geo_model(Some(12)));
    let region = TextRegion::resolve(&geo_model(Some(12)), image, mode);
    let contract = ScaleContract::new(1.0, None);
    let default = &font.looks.default;
    let mut styles = StyleTable::default();
    let under = styles.intern(
        &TextLook {
            underline: true,
            ..default.clone()
        },
        default,
    );
    let (mut canvas, window) = build(&glyph_items("あい"), &region, mode, 12.0);
    if let crate::canvas::ResidentContent::GlyphRun(run) = &mut canvas.residents[0].content {
        for glyph in std::sync::Arc::make_mut(&mut run.glyphs) {
            glyph.style = under;
        }
    }
    let render = |exec: &mut ViewboxExecutor,
                  surface: &mut crate::surface::TextSurface,
                  world: &mut World| {
        exec.render_styled(
            &canvas, &window, &font, mode, &contract, surface, world, &styles,
        )
    };
    let mut surface = rig.attach(image, 1.0);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    render(&mut exec, &mut surface, rig.tree_world()).expect("1 フレーム目");
    assert!(
        exec.line_store.overhang(0).is_some(),
        "前提: 行は保持庫にある"
    );

    // 覚えた行の鍵を忘れさせて、保持庫の行を記録で引き当てるフレームにする。
    exec.forget_lines = true;
    FAIL_RESTORE.set(true);
    let failed = render(&mut exec, &mut surface, rig.tree_world());
    FAIL_RESTORE.set(false);
    assert!(failed.is_err(), "戻せなかったフレームは Err");
    assert!(
        exec.line_store.overhang(0).is_none(),
        "戻せなかった行は保持庫から外す"
    );

    let creations = exec.stats().line_layout_creations;
    assert!(render(&mut exec, &mut surface, rig.tree_world()).expect("次のフレーム"));
    assert_eq!(
        exec.stats().line_layout_creations - creations,
        1,
        "外した行を作り直す"
    );
}

// ────────────────────────── §6 縦書きの写し方は D2D 自身の下線と一致する（実 GPU）

/// 合格の幅: 各画素の各成分の差の上限（実装の前に決めた値・広げない）。
const D2D_MATCH_TOLERANCE: u8 = 4;

/// 1 枚を実 GPU で描いて読み戻す（拡大率 `k` の変換の下・的は `image`×k の物理寸の D2D の的）。
/// 描き方は記録と同じ: 透明に消し、k の変換を掛けて描く。
fn shoot_d2d(
    rig: &mut Rig,
    image: (u32, u32),
    k: f32,
    draw: impl FnOnce(&ID2D1DeviceContext, &ID2D1SolidColorBrush),
) -> Vec<u8> {
    use windows_numerics::Matrix3x2;

    let (w, h) = crate::actor::test_support::physical(image, k);
    let context = rig
        .core()
        .d2d_device()
        .expect("D2D デバイス")
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("D2D DC");
    let black = ColorF {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let brush = context.create_solid_color_brush(&black).expect("ブラシ");
    let dc = context.as_interface::<ID2D1DeviceContext>();
    draw_offscreen(dc, (w, h), || {
        context.set_transform(&Matrix3x2 {
            m11: k,
            m12: 0.0,
            m21: 0.0,
            m22: k,
            m31: 0.0,
            m32: 0.0,
        });
        draw(dc, brush.as_interface::<ID2D1SolidColorBrush>());
    })
}

/// 縦書きの行の TextLayout（本番の行の保持庫と同じ寸＝行送りの軸は字の大きさ・行内の軸は果てなし）。
fn vertical_layout(
    factory: &IDWriteFactory2,
    name: &str,
    height: u32,
    text: &str,
    mode: WritingMode,
) -> IDWriteTextLayout {
    let font = ResolvedFont::resolve(&live_diff_model_font(Some(name), Some(height)));
    let format = create_text_format(factory, &font, mode).expect("TextFormat が作れる");
    let text = HSTRING::from(text);
    // SAFETY: Windows API 境界。`text` は呼び出しの間生きている UTF-16 の列で、長さはその要素の数。
    unsafe {
        factory.CreateTextLayout(
            text.as_ptr(),
            text.len() as u32,
            format.as_interface::<IDWriteTextFormat>(),
            height as f32,
            crate::draw::PROBE_MAX_EXTENT,
        )
    }
    .expect("行の TextLayout が作れる")
}

/// 端でない列の縦書きの下線は、areka の塗り方（`collect_underlines` → `stroke_rect` →
/// 字の後に `FillRectangle`＝`render_styled` と同じ道）と、D2D 自身が描いた下線（区間に
/// `SetUnderline(true)` を焼いて `DrawTextLayout`）とで、覆う画素の範囲（α が 0 でない画素の
/// 集まり）が同じで、各画素の各成分の差が [`D2D_MATCH_TOLERANCE`] 以下。
/// 2 方向・3 書体・拡大率 1.0／1.25／1.5・整数でない原点で確かめる。写し方（時計回りの回し方・
/// offset の側）を取り違えると線が列の反対側か字の中に出て、覆う範囲が違って赤になる。
#[test]
fn vertical_strokes_match_d2d_own_underline_drawing() {
    use crate::bindings::D2D_RECT_F;
    use windows_numerics::Vector2;

    let factory = factory();
    let mut rig = Rig::new();
    let image = (120u32, 260u32);
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        for &(name, height, text) in FONTS {
            let length = text.encode_utf16().count() as u32;
            for k in [1.0f32, 1.25, 1.5] {
                for origin in [(40.0f32, 10.0f32), (40.3, 10.7)] {
                    let what = format!("{mode:?} {name} {height} k={k} 原点 {origin:?}");
                    let reference = shoot_d2d(&mut rig, image, k, |dc, brush| {
                        let layout = vertical_layout(&factory, name, height, text, mode);
                        unsafe { layout.SetUnderline(true, range(0, length)) }
                            .ok()
                            .expect("SetUnderline");
                        draw_text(
                            dc,
                            Vector2 {
                                x: origin.0,
                                y: origin.1,
                            },
                            &layout,
                            brush,
                        );
                    });
                    let painted = shoot_d2d(&mut rig, image, k, |dc, brush| {
                        let layout = vertical_layout(&factory, name, height, text, mode);
                        let recorded = collect_underlines(&layout, &[range(0, length)], k, origin)
                            .expect("集められる");
                        assert!(!recorded.is_empty(), "{what}: 線が集まる");
                        draw_text(
                            dc,
                            Vector2 {
                                x: origin.0,
                                y: origin.1,
                            },
                            &layout,
                            brush,
                        );
                        for r in &recorded {
                            assert_eq!(r.raw.reading, ReadingAxis::TopToBottom, "{what}");
                            let s = stroke_rect(&r.raw);
                            let rect = D2D_RECT_F {
                                left: s.left,
                                top: s.top,
                                right: s.right,
                                bottom: s.bottom,
                            };
                            // SAFETY: 描いている最中の DC へ、生きている筆で塗る。
                            unsafe { dc.FillRectangle(&rect, brush) };
                        }
                    });
                    // 較正: D2D の下線は字だけの面にインクを足している（比べる線がある）。
                    let glyphs_only = shoot_d2d(&mut rig, image, k, |dc, brush| {
                        let layout = vertical_layout(&factory, name, height, text, mode);
                        draw_text(
                            dc,
                            Vector2 {
                                x: origin.0,
                                y: origin.1,
                            },
                            &layout,
                            brush,
                        );
                    });
                    assert_ne!(reference, glyphs_only, "{what}: D2D が下線を描いた（前提）");

                    let covered = |bytes: &[u8]| -> Vec<bool> {
                        bytes.as_chunks::<4>().0.iter().map(|p| p[3] != 0).collect()
                    };
                    let (cov_ref, cov_ours) = (covered(&reference), covered(&painted));
                    let mismatched = cov_ref
                        .iter()
                        .zip(&cov_ours)
                        .filter(|(a, b)| a != b)
                        .count();
                    let worst = reference
                        .iter()
                        .zip(&painted)
                        .map(|(a, b)| a.abs_diff(*b))
                        .max()
                        .unwrap_or(0);
                    assert!(
                        mismatched == 0 && worst <= D2D_MATCH_TOLERANCE,
                        "{what}: D2D 自身の下線と一致しない（覆う範囲の食い違い {mismatched} 画素・\
                         成分の差の最大 {worst}/255・合格は 0 画素かつ {D2D_MATCH_TOLERANCE}/255 以下）"
                    );
                }
            }
        }
    }
}

/// §7: `font.underline,1` のバルーンでは飾りの無い字にも下線が出る。比べる相手は
/// 既定のままのバルーンで全部の字に下線を積んだ行（同じ線の塗り方）と、線の無い行。
#[test]
fn a_default_underline_is_drawn_on_plain_glyphs() {
    let [by_default, by_decoration, without] =
        default_and_decorated_strokes(|look| look.underline = true);
    assert_ne!(
        by_decoration, without,
        "前提: 積んだ下線は線の無い行と違う絵になる（非退化）"
    );
    assert!(
        by_default == by_decoration,
        "既定の下線は飾りの無い字にも、積んだ下線と同じ線で出る"
    );
}

// ────────────────────────── §8 寄せた最下行の後の送り（実 GPU）

/// §8: 既定の見た目が下線つきの大きな字（Yu Gothic UI 48）で、2 行目（最下行）の線が
/// 面の下に落ちて内側へ寄せられた面に 3 行目を足して 1 行送る。送ったフレームの面は、同じ中身を
/// 新しい実行部で 1 フレームに描いた面とバイトで一致する（寄せた線が送られて残らない）。
#[test]
fn a_scroll_after_a_pulled_bottom_row_matches_one_frame_drawing() {
    use super::super::ViewboxExecutor;
    use super::super::test_support::{build, opaque_count};
    use crate::look::StyleTable;
    use crate::region::{ScaleContract, TextRegion};
    use crate::state::TextItem;

    let mut rig = Rig::new();
    // 行送り 50（48＋2）。2 行の em の箱は 0〜48・50〜98 で面（高さ 99）に収まり、2 行目の
    // ベースライン（50＋約 51）の線は面の下に落ちて寄せられる。
    let image = (200u32, 99u32);
    let mode = WritingMode::HorizontalTb;
    let model = live_diff_model_font(Some("Yu Gothic UI"), Some(48));
    let mut font = ResolvedFont::resolve(&model);
    font.looks.default.underline = true;
    let region = TextRegion::resolve(&model, image, mode);
    let contract = ScaleContract::new(1.0, None);
    let styles = StyleTable::default();
    let rows = |n: usize| {
        let mut items: Vec<TextItem> = Vec::new();
        for (i, text) in ["あい", "うえ", "おか"].iter().take(n).enumerate() {
            if i > 0 {
                items.push(TextItem::LineBreak { ratio: 1.0 });
            }
            items.extend(super::super::test_support::glyph_items(text));
        }
        build(&items, &region, mode, 48.0)
    };
    let (two, two_window) = rows(2);
    let (three, three_window) = rows(3);
    assert!(
        three_window.block_offset != two_window.block_offset,
        "前提: 3 行目で送りが起きる"
    );
    // 前提: 2 行目（原点 y＝50）の寄せる前の線は面（高さ 99）の下へはみ出す＝寄せられる。
    let (_, row2) = layout(&factory(), "Yu Gothic UI", 48, "うえ");
    let raw = collect_underlines(&row2, &[range(0, 2)], 1.0, (0.0, 50.0)).expect("集められる");
    assert!(
        raw.iter()
            .any(|r| stroke_rect(&r.raw).bottom > image.1 as f32),
        "前提: 2 行目の線が面の下に落ちる"
    );

    let mut surface = rig.attach(image, 1.0);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    exec.render_styled(
        &two,
        &two_window,
        &font,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
        &styles,
    )
    .expect("2 行のフレーム");
    rig.read(&surface);
    exec.render_styled(
        &three,
        &three_window,
        &font,
        mode,
        &contract,
        &mut surface,
        rig.tree_world(),
        &styles,
    )
    .expect("送ったフレーム");
    let scrolled = rig.read(&surface);

    let mut fresh_surface = rig.attach(image, 1.0);
    let mut fresh = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    fresh
        .render_styled(
            &three,
            &three_window,
            &font,
            mode,
            &contract,
            &mut fresh_surface,
            rig.tree_world(),
            &styles,
        )
        .expect("1 フレームで全部描く");
    let one_frame = rig.read(&fresh_surface);

    assert!(opaque_count(&one_frame) > 0, "前提: 字と線が描かれた");
    let rows_differ =
        super::super::test_support::diff_rows(&scrolled, &one_frame, image.0, image.1);
    assert!(
        rows_differ.is_empty(),
        "送ったフレームは 1 フレームで全部描いた面と一致する（食い違う行の y: {rows_differ:?}）"
    );
}

// ────────────────────────── §9 右から左の横書きは D2D 自身の下線と一致する（実 GPU）

/// 横書きの行の TextLayout（行内の軸は `width`・段落の向きは `rtl` で選ぶ）。
fn bidi_layout(
    factory: &IDWriteFactory2,
    name: &str,
    height: u32,
    text: &str,
    width: f32,
    rtl: bool,
) -> IDWriteTextLayout {
    let (_format, layout) = layout(factory, name, height, text);
    unsafe {
        layout.SetMaxWidth(width).ok().expect("SetMaxWidth");
        if rtl {
            layout
                .SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)
                .ok()
                .expect("向き");
        }
    }
    layout
}

/// 行を本番と同じ描き方の指定で DC へ描く。
fn draw_text(
    dc: &ID2D1DeviceContext,
    at: windows_numerics::Vector2,
    layout: &IDWriteTextLayout,
    brush: &ID2D1SolidColorBrush,
) {
    // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。
    unsafe { dc.DrawTextLayout(at, layout, brush, crate::draw::TEXT_DRAW_OPTIONS) };
}

/// 線のインクの外接の範囲（x 範囲, y 範囲・装置画素）。
type InkBounds = ((u32, u32), (u32, u32));

/// 覆う画素（α が 0 でない画素）のうち、`base` で覆われていない画素の外接の範囲（x 範囲, y 範囲）。
fn ink_bounds(bytes: &[u8], base: &[u8], width: u32) -> Option<InkBounds> {
    let covered = |b: &[u8], i: usize| b[i * 4 + 3] != 0;
    (0..bytes.len() / 4)
        .filter(|&i| covered(bytes, i) && !covered(base, i))
        .map(|i| (i as u32 % width, i as u32 / width))
        .fold(None, |acc, (x, y)| {
            let ((x0, x1), (y0, y1)) = acc.unwrap_or(((x, x), (y, y)));
            Some(((x0.min(x), x1.max(x)), (y0.min(y), y1.max(y))))
        })
}

/// 区間 `under` に下線を引いた行を、D2D 自身の下線と areka の塗り方（集める → `stroke_rect` →
/// 行送りの軸で `offset` だけ下げて `FillRectangle`）とで描き比べる。areka は線の上端を
/// ベースラインに置くので、`offset` だけ下げた位置が D2D の線の位置になる。返すのは集めた線の向き。
fn rtl_strokes_match_d2d(
    rig: &mut Rig,
    text: &str,
    under: DWRITE_TEXT_RANGE,
    rtl: bool,
) -> Vec<ReadingAxis> {
    use crate::bindings::D2D_RECT_F;
    use windows_numerics::Vector2;

    let factory = factory();
    let image = (240u32, 60u32);
    let mut readings = Vec::new();
    for (name, height) in [("Segoe UI", 16u32), ("Arial", 20)] {
        for k in [1.0f32, 1.25, 1.5] {
            for origin in [(10.0f32, 10.0f32), (10.3, 10.7)] {
                let what = format!("{name} {height} k={k} 原点 {origin:?} 右から左の段落 {rtl}");
                let at = Vector2 {
                    x: origin.0,
                    y: origin.1,
                };
                let make = || bidi_layout(&factory, name, height, text, 200.0, rtl);
                let reference = shoot_d2d(rig, image, k, |dc, brush| {
                    let layout = make();
                    // SAFETY: Windows API 境界。生きている行の属性を変えるだけ。
                    unsafe { layout.SetUnderline(true, under) }
                        .ok()
                        .expect("SetUnderline");
                    draw_text(dc, at, &layout, brush);
                });
                let painted = shoot_d2d(rig, image, k, |dc, brush| {
                    let layout = make();
                    let recorded =
                        collect_underlines(&layout, &[under], k, origin).expect("集められる");
                    assert!(!recorded.is_empty(), "{what}: 線が集まる");
                    draw_text(dc, at, &layout, brush);
                    for r in &recorded {
                        readings.push(r.raw.reading);
                        let s = stroke_rect(&r.raw);
                        let rect = D2D_RECT_F {
                            left: s.left,
                            top: s.top + r.raw.offset,
                            right: s.right,
                            bottom: s.bottom + r.raw.offset,
                        };
                        // SAFETY: 描いている最中の DC へ、生きている筆で塗る。
                        unsafe { dc.FillRectangle(&rect, brush) };
                    }
                });
                let glyphs_only = shoot_d2d(rig, image, k, |dc, brush| {
                    draw_text(dc, at, &make(), brush);
                });
                assert_ne!(reference, glyphs_only, "{what}: D2D が下線を描いた（前提）");

                let covered = |bytes: &[u8]| -> Vec<bool> {
                    bytes.as_chunks::<4>().0.iter().map(|p| p[3] != 0).collect()
                };
                let mismatched = covered(&reference)
                    .iter()
                    .zip(&covered(&painted))
                    .filter(|(a, b)| a != b)
                    .count();
                let worst = reference
                    .iter()
                    .zip(&painted)
                    .map(|(a, b)| a.abs_diff(*b))
                    .max()
                    .unwrap_or(0);
                if mismatched != 0 || worst > D2D_MATCH_TOLERANCE {
                    let w = crate::actor::test_support::physical(image, k).0;
                    let d2d = ink_bounds(&reference, &glyphs_only, w);
                    let ours = ink_bounds(&painted, &glyphs_only, w);
                    let axis = |pick: fn(InkBounds) -> (u32, u32)| {
                        d2d.zip(ours).map(|(a, b)| {
                            let (a, b) = (pick(a), pick(b));
                            (b.0 as i64 - a.0 as i64, b.1 as i64 - a.1 as i64)
                        })
                    };
                    panic!(
                        "{what}: D2D 自身の下線と一致しない（覆う範囲の食い違い {mismatched} 画素・\
                         成分の差の最大 {worst}/255・合格は 0 画素かつ {D2D_MATCH_TOLERANCE}/255 以下）。\
                         線のインクの装置画素のずれ（areka − D2D・始まり, 終わり）: 行内の軸 {:?}・行送りの軸 {:?}\
                         （D2D {d2d:?}・areka {ours:?}）",
                        axis(|b| b.0),
                        axis(|b| b.1),
                    );
                }
            }
        }
    }
    readings
}

/// 右から左の段落のアラビア文字の下線は、`offset` だけ下げると D2D 自身の下線と一致する。
#[test]
fn right_to_left_paragraph_strokes_match_d2d_own_underline_drawing() {
    let text = "\u{633}\u{644}\u{627}\u{645} \u{639}\u{644}\u{64a}\u{643}\u{645}";
    let length = text.encode_utf16().count() as u32;
    let readings = rtl_strokes_match_d2d(&mut Rig::new(), text, range(0, length), true);
    assert!(
        readings.iter().all(|&r| r == ReadingAxis::RightToLeft),
        "右から左の段落の線は右から左: {readings:?}"
    );
}

/// 左から右の段落の中のアラビア文字の区間の下線は、`offset` だけ下げると D2D 自身の下線と一致する。
/// 区間の向き（右から左）は段落が左から右でも `DrawUnderline` に届く。
#[test]
fn right_to_left_span_in_a_left_to_right_paragraph_matches_d2d_own_underline_drawing() {
    let text = "ab \u{633}\u{644}\u{627}\u{645} cd";
    let readings = rtl_strokes_match_d2d(&mut Rig::new(), text, range(3, 4), false);
    assert!(
        readings.iter().all(|&r| r == ReadingAxis::RightToLeft),
        "左から右の段落の中の右から左の区間の線の向き: {readings:?}"
    );
}

// ────────────────────────── §10 受け手の境界と、錠を取れないときの失敗

#[test]
fn the_receiver_is_send_sync_static() {
    fn assert_bounds<T: Send + Sync + 'static>() {}
    assert_bounds::<UnderlineRecorder>();
}

fn recorder() -> UnderlineRecorder {
    UnderlineRecorder {
        scale: 1.0,
        recorded: Default::default(),
        failure: Default::default(),
        bitmap_faces: Default::default(),
        probe: None,
    }
}

fn poison<T>(lock: &std::sync::Mutex<T>) {
    let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = lock.lock();
        panic!("錠を毒にする");
    }));
    assert!(poisoned.is_err() && lock.is_poisoned());
}

/// 下線を立てた行を `recorder` で集め、結果と `error!` の件数を返す。
fn draw_underlined(recorder: UnderlineRecorder) -> (Result<usize, TextLayerError>, usize) {
    let factory = factory();
    let (_format, layout) = layout(&factory, "ＭＳ ゴシック", 12, "あいう");
    // SAFETY: Windows API 境界。生きている行の属性を変えるだけ。
    unsafe { layout.SetUnderline(true, range(0, 3)) }
        .ok()
        .expect("下線を立てる");
    let (result, counts) = log_capture_kit::count_levels(|| {
        draw_recording(&layout, recorder, (0.0, 0.0)).map(|lines| lines.len())
    });
    (result, counts.error)
}

#[test]
fn a_poisoned_record_lock_fails_in_the_receiver_and_the_caller() {
    let recorder = recorder();
    poison(&recorder.recorded);
    let (result, errors) = draw_underlined(recorder);
    assert!(
        matches!(result, Err(TextLayerError::Device { .. })),
        "{result:?}"
    );
    assert_eq!(errors, 2, "受け手と呼び手が 1 行ずつ");
}

#[test]
fn a_record_lock_held_by_the_caller_fails_in_the_receiver_and_the_caller() {
    let recorder = recorder();
    let recorded = std::sync::Arc::clone(&recorder.recorded);
    let _held = recorded.try_lock().expect("錠を持つ");
    let (result, errors) = draw_underlined(recorder);
    assert!(
        matches!(result, Err(TextLayerError::Device { .. })),
        "{result:?}"
    );
    assert_eq!(errors, 2, "受け手と呼び手が 1 行ずつ");
}

#[test]
fn a_poisoned_failure_lock_fails_in_the_caller() {
    let recorder = recorder();
    poison(&recorder.failure);
    let (result, errors) = draw_underlined(recorder);
    assert!(
        matches!(result, Err(TextLayerError::Device { .. })),
        "{result:?}"
    );
    assert_eq!(errors, 1, "呼び手が 1 行");
}

#[test]
fn a_healthy_receiver_records_one_line() {
    let (result, errors) = draw_underlined(recorder());
    assert_eq!(result.expect("集められる"), 1);
    assert_eq!(errors, 0);
}
