//! [`LineLayoutStore`] の装飾込み再利用判定。
//!
//! 行レイアウトの保持庫は「内容文字列」と「装飾番号の列」の**両方**が同じときだけ
//! 作り直さない。装飾を焼く処理（[`LineLayoutStore::line_layout_decorated`] の
//! `decorate`）は**生成時に 1 度だけ**呼ばれ、再利用のときは呼ばれない。
//!
//! | § | 内容 |
//! |---|---|
//! | §1 | 同じ文字列でも番号列が違えば作り直す／同じなら再利用する |
//! | §2 | 焼く処理は生成時に 1 度だけ呼ばれる |
//! | §3 | 装飾なしの入口は空の番号列で委譲し、生成物が生成口の直呼びと同一 |
//! | §4 | 較正（番号列を鍵から外す誤り・焼く処理の回数の誤り） |
//! | §5 | 列のレシピ（L1 縦書きだけ行間と機能の組・L4 合成の絵文字が崩れない） |
//! | §6 | 計測と行は同じ生成口（L2・L3） |
//!
//! §4 の較正は実装を実際に摂動して赤になることを確かめてある。

use std::{cell::Cell, sync::Mutex};

use crate::bindings::E_INVALIDARG;
use crate::bindings::{
    DWRITE_FONT_FEATURE, DWRITE_GLYPH_ORIENTATION_ANGLE, DWRITE_GLYPH_RUN,
    DWRITE_GLYPH_RUN_DESCRIPTION, DWRITE_LINE_SPACING_METHOD, DWRITE_LINE_SPACING_METHOD_DEFAULT,
    DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_MATRIX, DWRITE_MEASURING_MODE,
    DWRITE_OVERHANG_METRICS, DWRITE_STRIKETHROUGH, DWRITE_TEXT_RANGE, DWRITE_UNDERLINE,
    IDWriteFactory2, IDWriteInlineObject, IDWritePixelSnapping_Impl, IDWriteTextFormat,
    IDWriteTextLayout, IDWriteTextRenderer_Impl, IDWriteTextRenderer1, IDWriteTextRenderer1_Impl,
};
use crate::draw::test_support::shared_factory;
use windows_core::HSTRING;
use windows_core::{AsImpl, BOOL, IUnknown, Ref, implement};

use super::super::test_support::{empty_font, model_with_font};
use super::super::{
    PROBE_MAX_EXTENT, ResolvedFont, VERTICAL_FEATURES, cluster_metrics, create_line_layout,
    create_text_format,
};
use super::LineLayoutStore;
use crate::look::StyleId;
use crate::writing::WritingMode;

/// 判定に使う行の内容（既定フォントで確実に組める短い日本語）。
const LINE: &str = "あいう";
/// 行送り軸の箱寸（既定フォント高さ）。
const BLOCK_EXTENT: f32 = 12.0;

/// 既定フォント（ＭＳ ゴシック 12）の factory ＋ format を組む。
fn factory_and_format() -> (IDWriteFactory2, IDWriteTextFormat) {
    factory_and_format_for(WritingMode::HorizontalTb)
}

/// 既定フォント（ＭＳ ゴシック 12）の factory ＋ 書字方向 `mode` の format を組む。
fn factory_and_format_for(mode: WritingMode) -> (IDWriteFactory2, IDWriteTextFormat) {
    let factory = shared_factory().expect("DWrite factory が作れる");
    let resolved = ResolvedFont::resolve(&model_with_font(empty_font()));
    let format =
        create_text_format(&factory, &resolved, mode).expect("既定フォントの TextFormat が作れる");
    let format = format.as_interface::<IDWriteTextFormat>().clone();
    (factory, format)
}

/// 行のクラスタ送り幅の列（生成物の同一性を字義で突き合わせるための観測量）。
fn advances(layout: &crate::bindings::IDWriteTextLayout) -> Vec<f32> {
    cluster_metrics(layout)
        .expect("cluster metrics が取れる")
        .iter()
        .map(|c| c.width)
        .collect()
}

// ────────────────────────── §1 再利用の鍵は「文字列」と「番号列」の両方

/// 同じ文字列でも装飾番号の列が違えば作り直す（古い見た目のまま再利用しない）。
#[test]
fn the_same_text_with_a_different_style_id_list_is_rebuilt() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);

    store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &[StyleId::DEFAULT, StyleId::DEFAULT, StyleId::DEFAULT],
            |_| Ok(()),
        )
        .expect("1 度目の生成が成立する");
    assert_eq!(store.creations(), 1, "1 度目は生成される");

    store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &[StyleId::DEFAULT, StyleId(1), StyleId::DEFAULT],
            |_| Ok(()),
        )
        .expect("番号列違いの生成が成立する");
    assert_eq!(
        store.creations(),
        2,
        "文字列が同じでも番号列が違えば作り直す（R11.4）"
    );
}

/// 文字列も番号列も同じなら再利用する（生成回数が増えない）。
#[test]
fn the_same_text_and_the_same_style_id_list_is_reused() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);
    let ids = [StyleId::DEFAULT, StyleId(1), StyleId(2)];

    for _ in 0..3 {
        store
            .line_layout_decorated(
                0,
                LINE,
                &format,
                BLOCK_EXTENT,
                WritingMode::HorizontalTb,
                &ids,
                |_| Ok(()),
            )
            .expect("生成／再利用が成立する");
    }
    assert_eq!(
        store.creations(),
        1,
        "同じ文字列・同じ番号列は 1 度だけ生成される"
    );
}

/// 番号列が同じでも文字列が変われば作り直す（文字列の鍵の側が生きている）。
#[test]
fn a_changed_text_with_the_same_style_id_list_is_rebuilt() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);
    let ids = [StyleId(1)];

    store
        .line_layout_decorated(
            0,
            "あ",
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &ids,
            |_| Ok(()),
        )
        .expect("1 度目の生成が成立する");
    store
        .line_layout_decorated(
            0,
            "あい",
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &ids,
            |_| Ok(()),
        )
        .expect("文字列違いの生成が成立する");
    assert_eq!(store.creations(), 2, "文字列が変われば作り直す");
}

// ────────────────────────── §2 焼く処理は生成時に 1 度だけ

/// 焼く処理は生成の度に 1 度だけ呼ばれ、再利用のときは呼ばれない。
#[test]
fn the_decorate_step_runs_exactly_once_per_generation() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);
    let calls = Cell::new(0u32);
    let ids = [StyleId(1)];

    let mut draw = |ids: &[StyleId]| {
        store
            .line_layout_decorated(
                0,
                LINE,
                &format,
                BLOCK_EXTENT,
                WritingMode::HorizontalTb,
                ids,
                |_| {
                    calls.set(calls.get() + 1);
                    Ok(())
                },
            )
            .expect("生成／再利用が成立する");
    };

    draw(&ids);
    assert_eq!(calls.get(), 1, "生成時に 1 度だけ焼く");
    draw(&ids);
    draw(&ids);
    assert_eq!(calls.get(), 1, "再利用では焼かない");
    draw(&[StyleId(2)]);
    assert_eq!(calls.get(), 2, "作り直しでもう 1 度だけ焼く");
    assert_eq!(store.creations(), 2, "焼いた回数＝生成回数");
}

/// 焼く処理の失敗はそのまま呼び手へ返り、失敗した行は保持庫に残らない
/// （次の呼出しで作り直される＝古い見た目を掴まない）。
#[test]
fn a_failing_decorate_step_is_propagated_and_leaves_nothing_cached() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);
    let ids = [StyleId(1)];

    let failed = store.line_layout_decorated(
        0,
        LINE,
        &format,
        BLOCK_EXTENT,
        WritingMode::HorizontalTb,
        &ids,
        |_| {
            Err(crate::TextLayerError::Device {
                hresult: -1,
                context: "テスト用の失敗",
            })
        },
    );
    assert!(failed.is_err(), "焼く処理の失敗は呼び手へ返る");
    assert_eq!(store.overhang(0), None, "失敗した行は保持庫に残らない");

    store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &ids,
            |_| Ok(()),
        )
        .expect("次の呼出しで作り直される");
    assert_eq!(store.creations(), 2, "失敗ぶんも生成回数には数える");
}

// ────────────────────────── §3 装飾なしの入口は空の番号列で委譲

/// `line_layout` は空の番号列で保持庫へ入る——だから空の番号列の
/// `line_layout_decorated` はそれを再利用し、番号列が付けば作り直す。
#[test]
fn line_layout_stores_the_line_under_an_empty_style_id_list() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);

    store
        .line_layout(0, LINE, &format, BLOCK_EXTENT, WritingMode::HorizontalTb)
        .expect("装飾なしの生成が成立する");
    assert_eq!(store.creations(), 1);

    store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &[],
            |_| Ok(()),
        )
        .expect("空の番号列で再利用される");
    assert_eq!(
        store.creations(),
        1,
        "装飾なしの入口が置いた鍵の番号列は空（空同士は再利用）"
    );

    store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &[StyleId(1)],
            |_| Ok(()),
        )
        .expect("番号列が付けば作り直す");
    assert_eq!(store.creations(), 2, "空でない番号列は別の鍵");
}

/// 装飾なしの入口の生成物は TextLayout の唯一の生成口（[`create_line_layout`]）で直に組んだ行と
/// 同一——クラスタ送り幅もはみ出しも一致し、箱寸は `(PROBE_MAX_EXTENT, font_height)`。
///
/// 突き合わせ先は保持庫を通らない生成口の直呼び（保持庫の再利用・焼く処理・はみ出しの合わせが
/// 生成物へ触っていないことを見る）。箱寸は字義で別に判定する（生成口の場合分けの取り違えを見る）。
#[test]
fn line_layout_produces_the_same_line_as_a_bare_factory_call() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);

    let reference = create_line_layout(
        &factory,
        LINE,
        &format,
        BLOCK_EXTENT,
        WritingMode::HorizontalTb,
    )
    .expect("生成口の直呼びで行が組める");
    let expected_advances = advances(&reference);
    let expected_overhang = super::measure_line_overhang(&reference, WritingMode::HorizontalTb)
        .expect("はみ出しが測れる");

    let produced = store
        .line_layout(0, LINE, &format, BLOCK_EXTENT, WritingMode::HorizontalTb)
        .expect("装飾なしの生成が成立する");

    assert_eq!(
        advances(&produced),
        expected_advances,
        "装飾なしの入口の生成物は生成口の直呼びと同じ送り幅"
    );
    assert_eq!(expected_advances.len(), 3, "3 文字ぶんのクラスタが在る");
    assert_eq!(
        store.overhang(0),
        Some(expected_overhang),
        "はみ出しも直呼びと同じ（焼く処理が生成物へ触っていない）"
    );
    // 箱寸そのものを字義で判定する（送り幅とはみ出しだけでは行送り軸の箱寸の取り違えを
    // 見逃す——実測で `font_height * 2.0` の摂動が両者を素通りした・2026-09-12）。
    assert_eq!(
        (unsafe { produced.GetMaxWidth() }, unsafe {
            produced.GetMaxHeight()
        }),
        (PROBE_MAX_EXTENT, BLOCK_EXTENT),
        "横書きの箱寸は（折返し無効寸, font_height）"
    );
}

/// 装飾なしの入口の縦書きの箱寸——横書きと軸が入れ替わる。
#[test]
fn line_layout_keeps_the_vertical_box_extents() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);

    let produced = store
        .line_layout(0, LINE, &format, BLOCK_EXTENT, WritingMode::VerticalRl)
        .expect("装飾なしの生成が成立する");

    assert_eq!(
        (unsafe { produced.GetMaxWidth() }, unsafe {
            produced.GetMaxHeight()
        }),
        (BLOCK_EXTENT, PROBE_MAX_EXTENT),
        "縦書きの箱寸は（font_height, 折返し無効寸）"
    );
}

// ────────────────────────── §4 較正

/// 較正の対照: 番号列だけが違う 2 本は**別の行**として生成されるので、
/// 生成回数は呼出回数と同数になる（鍵から番号列を外すと 1 になり赤）。
#[test]
fn every_distinct_style_id_list_costs_one_generation() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);

    for id in 0..4u32 {
        store
            .line_layout_decorated(
                0,
                LINE,
                &format,
                BLOCK_EXTENT,
                WritingMode::HorizontalTb,
                &[StyleId(id)],
                |_| Ok(()),
            )
            .expect("生成が成立する");
    }
    assert_eq!(
        store.creations(),
        4,
        "番号列が 4 通りなら生成も 4 回（文字列だけで再利用すると 1 になる）"
    );
}

/// 較正の対照: 番号列の**長さだけ**が違う場合も別の鍵（前方一致で済ませる誤りを赤にする）。
#[test]
fn a_longer_style_id_list_with_the_same_prefix_is_a_different_key() {
    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);

    store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &[StyleId(1)],
            |_| Ok(()),
        )
        .expect("生成が成立する");
    store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            BLOCK_EXTENT,
            WritingMode::HorizontalTb,
            &[StyleId(1), StyleId(1)],
            |_| Ok(()),
        )
        .expect("生成が成立する");
    assert_eq!(store.creations(), 2, "長さが違えば別の鍵");
}

// ────────────────────────── §5 列のレシピ（L1・L4）

/// 装飾のある行の箱の幅（行内最大 em）——既定の高さ 12 と別の値にして、行間が呼び手の
/// `block_extent` から来ることを見分ける。
const DECORATED_EXTENT: f32 = 20.0;

/// 機能の組の期待値（名前から組む＝定数の中身の取り違えも赤にする）。
const EXPECTED_FEATURES: [&[u8; 4]; 10] = [
    b"ccmp", b"locl", b"mark", b"mkmk", b"rlig", b"calt", b"clig", b"liga", b"kern", b"rclt",
];

/// 装飾のある行の番号列（2 字目だけ装飾）。
const DECORATED_IDS: [StyleId; 3] = [StyleId::DEFAULT, StyleId(1), StyleId::DEFAULT];

/// 行の行間の指定（方式・行の幅・基線）。
fn line_spacing(layout: &IDWriteTextLayout) -> (DWRITE_LINE_SPACING_METHOD, f32, f32) {
    let (mut method, mut spacing, mut baseline) = (DWRITE_LINE_SPACING_METHOD_DEFAULT, 0.0, 0.0);
    unsafe { layout.GetLineSpacing(&mut method, &mut spacing, &mut baseline) }
        .ok()
        .expect("行間が読める");
    (method, spacing, baseline)
}

/// 先頭の字に当たる typography の機能の組（札・値）。typography 無しは `None`。
fn features_at_start(layout: &IDWriteTextLayout) -> Option<Vec<(u32, u32)>> {
    let mut typography = None;
    // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の変数で、配列なら長さはその要素の数。
    unsafe { layout.GetTypography(0, &mut typography, None) }
        .ok()
        .expect("typography が読める");
    typography.map(|t| {
        (0..unsafe { t.GetFontFeatureCount() })
            .map(|i| {
                let mut f = DWRITE_FONT_FEATURE::default();
                // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の変数で、配列なら長さはその要素の数。
                unsafe { t.GetFontFeature(i, &mut f) }
                    .ok()
                    .expect("機能が読める");
                (f.nameTag as u32, f.parameter)
            })
            .collect()
    })
}

/// 装飾のある行を作る（2 字目の大きさを行内最大 em へ焼く＝生成の後の範囲指定）。
fn decorated_line(
    store: &mut LineLayoutStore,
    format: &IDWriteTextFormat,
    mode: WritingMode,
) -> IDWriteTextLayout {
    store
        .line_layout_decorated(
            1,
            LINE,
            format,
            DECORATED_EXTENT,
            mode,
            &DECORATED_IDS,
            |layout| {
                let range = DWRITE_TEXT_RANGE {
                    startPosition: 1,
                    length: 1,
                };
                unsafe { layout.SetFontSize(DECORATED_EXTENT, range) }
                    .ok()
                    .map_err(super::super::device_err("SetFontSize(test)"))
            },
        )
        .expect("装飾のある行が組める")
}

/// L1: 縦書き 2 方向の行（装飾なし・装飾あり）は行間が（UNIFORM・箱の幅・その半分）で、先頭の字に
/// 10 個の機能（値 1・`vpal`・`vert`・`vkrn` を含まない）を持つ。横書きの行は typography 無し・行間は既定。
#[test]
fn only_vertical_lines_carry_the_column_recipe() {
    let expected: Vec<(u32, u32)> = EXPECTED_FEATURES
        .iter()
        .map(|name| (u32::from_le_bytes(**name), 1))
        .collect();
    let excluded = [b"vpal", b"vert", b"vkrn"].map(|name| u32::from_le_bytes(*name));
    assert!(
        VERTICAL_FEATURES
            .iter()
            .all(|tag| !excluded.contains(&(*tag as u32))),
        "機能の組は vpal・vert・vkrn を含まない"
    );

    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let (factory, format) = factory_and_format_for(mode);
        let mut store = LineLayoutStore::new(&factory);
        let plain = store
            .line_layout(0, LINE, &format, BLOCK_EXTENT, mode)
            .expect("縦書きの行が組める");
        let decorated = decorated_line(&mut store, &format, mode);

        for (layout, extent, what) in [
            (&plain, BLOCK_EXTENT, "装飾なし"),
            (&decorated, DECORATED_EXTENT, "装飾あり"),
        ] {
            assert_eq!(
                line_spacing(layout),
                (DWRITE_LINE_SPACING_METHOD_UNIFORM, extent, extent / 2.0),
                "{mode:?} {what}: 行間は UNIFORM・行の箱の幅・その半分"
            );
            assert_eq!(
                features_at_start(layout).as_deref(),
                Some(expected.as_slice()),
                "{mode:?} {what}: 先頭の字に 10 個の機能が値 1 で当たる"
            );
        }
    }

    let (factory, format) = factory_and_format();
    let mut store = LineLayoutStore::new(&factory);
    let plain = store
        .line_layout(0, LINE, &format, BLOCK_EXTENT, WritingMode::HorizontalTb)
        .expect("横書きの行が組める");
    let decorated = decorated_line(&mut store, &format, WritingMode::HorizontalTb);
    for (layout, what) in [(&plain, "装飾なし"), (&decorated, "装飾あり")] {
        assert_eq!(
            features_at_start(layout),
            None,
            "横書き {what}: typography 無し"
        );
        assert_eq!(
            line_spacing(layout).0,
            DWRITE_LINE_SPACING_METHOD_DEFAULT,
            "横書き {what}: 行間は既定"
        );
    }
}

/// 行の字形の並び（字形番号の列・送り幅の列）を 1 並びずつ集める受け手（L4 の観測用）。
///
/// 縦書きの行は `IDWriteTextRenderer1` を持たない受け手を断るので 2 つの口を持ち、どちらも同じ記録へ流す。
#[implement(IDWriteTextRenderer1)]
struct GlyphRecorder {
    runs: Mutex<Vec<(Vec<u16>, Vec<f32>)>>,
}

impl GlyphRecorder {
    fn record(&self, run: *const DWRITE_GLYPH_RUN) {
        // SAFETY: DirectWrite が描く間だけ有効な並び（null でない・個数は glyphCount）。
        let run = unsafe { &*run };
        let n = run.glyphCount as usize;
        let indices = unsafe { std::slice::from_raw_parts(run.glyphIndices, n) }.to_vec();
        let advances = unsafe { std::slice::from_raw_parts(run.glyphAdvances, n) }.to_vec();
        self.runs.lock().unwrap().push((indices, advances));
    }
}

impl IDWritePixelSnapping_Impl for GlyphRecorder_Impl {
    fn IsPixelSnappingDisabled(
        &self,
        _c: *const core::ffi::c_void,
        disabled: *mut BOOL,
    ) -> windows_core::HRESULT {
        if disabled.is_null() {
            return E_INVALIDARG;
        }
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe { disabled.write(BOOL(1)) };
        windows_core::HRESULT(0)
    }

    fn GetCurrentTransform(
        &self,
        _c: *const core::ffi::c_void,
        transform: *mut DWRITE_MATRIX,
    ) -> windows_core::HRESULT {
        if transform.is_null() {
            return E_INVALIDARG;
        }
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe {
            transform.write(DWRITE_MATRIX {
                m11: 1.0,
                m22: 1.0,
                ..Default::default()
            })
        };
        windows_core::HRESULT(0)
    }

    fn GetPixelsPerDip(
        &self,
        _c: *const core::ffi::c_void,
        dip: *mut f32,
    ) -> windows_core::HRESULT {
        if dip.is_null() {
            return E_INVALIDARG;
        }
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe { dip.write(1.0) };
        windows_core::HRESULT(0)
    }
}

impl IDWriteTextRenderer_Impl for GlyphRecorder_Impl {
    fn DrawGlyphRun(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _d: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        self.record(run);
        windows_core::HRESULT(0)
    }

    fn DrawUnderline(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _u: *const DWRITE_UNDERLINE,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        windows_core::HRESULT(0)
    }

    fn DrawStrikethrough(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _s: *const DWRITE_STRIKETHROUGH,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        windows_core::HRESULT(0)
    }

    fn DrawInlineObject(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _o: Ref<IDWriteInlineObject>,
        _sideways: BOOL,
        _rtl: BOOL,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        windows_core::HRESULT(0)
    }
}

impl IDWriteTextRenderer1_Impl for GlyphRecorder_Impl {
    fn DrawGlyphRun(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _d: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        self.record(run);
        windows_core::HRESULT(0)
    }

    fn DrawUnderline(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _u: *const DWRITE_UNDERLINE,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        windows_core::HRESULT(0)
    }

    fn DrawStrikethrough(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _s: *const DWRITE_STRIKETHROUGH,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        windows_core::HRESULT(0)
    }

    fn DrawInlineObject(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _o: Ref<IDWriteInlineObject>,
        _sideways: BOOL,
        _rtl: BOOL,
        _e: Ref<IUnknown>,
    ) -> windows_core::HRESULT {
        windows_core::HRESULT(0)
    }
}

/// 行を描いて字形の並びを集める。
fn glyph_runs(layout: &IDWriteTextLayout) -> Vec<(Vec<u16>, Vec<f32>)> {
    let recorder: IDWriteTextRenderer1 = GlyphRecorder {
        runs: Mutex::new(Vec::new()),
    }
    .into();
    // SAFETY: Windows API 境界。行と描き手は呼び出しの間生きている。
    unsafe { layout.Draw(None, &recorder, 0.0, 0.0) }
        .ok()
        .expect("行が描ける");
    // SAFETY: 上で作った受け手そのもの（GlyphRecorder の実装）。
    let recorded: &GlyphRecorder = unsafe { recorder.as_impl() };
    recorded.runs.lock().unwrap().clone()
}

/// L4: 縦書きで、絵文字の ZWJ 列と国旗の字形番号と送り幅が、typography 無しの既定（生成口を通らない
/// factory の直呼び）と列のレシピで一致する（明示した 10 個の機能で合成の絵文字が崩れない）。
#[test]
fn the_column_recipe_keeps_composed_emoji_glyphs() {
    const EMOJI: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{1F1EF}\u{1F1F5}";
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let (factory, format) = factory_and_format_for(mode);
        let recipe = create_line_layout(&factory, EMOJI, &format, BLOCK_EXTENT, mode)
            .expect("列のレシピの行が組める");
        assert!(
            features_at_start(&recipe).is_some(),
            "{mode:?}: 比べる側に列のレシピが当たっている（恒真の突き合わせにしない）"
        );
        let emoji = HSTRING::from(EMOJI);
        // SAFETY: Windows API 境界。`emoji` は呼び出しの間生きている UTF-16 の列で、長さはその要素の数。
        let bare = unsafe {
            factory.CreateTextLayout(
                emoji.as_ptr(),
                emoji.len() as u32,
                &format,
                BLOCK_EXTENT,
                PROBE_MAX_EXTENT,
            )
        }
        .expect("typography 無しの行が組める");
        let expected = glyph_runs(&bare);
        // 合成の度合い（字形の数）は OS の代替フォント次第なので固定せず、既定と同じことだけを見る
        // （実測 2026-10-29: 縦横とも 3＋2 字形）。
        assert!(
            expected.iter().any(|(g, _)| !g.is_empty()),
            "{mode:?}: 既定の行に字形が在る（観測の前提）"
        );
        assert_eq!(
            glyph_runs(&recipe),
            expected,
            "{mode:?}: 字形番号と送り幅が typography 無しと一致"
        );
    }
}

// ────────────────────────── §6 計測と行は同じ生成口（L2・L3）

/// L2: crate の `src` の本番のファイル全部（`_tests.rs` を除く）で、TextLayout の生成
/// （`create_text_layout(`／`CreateTextLayout(`）を呼ぶのは `draw.rs` の [`create_line_layout`] の
/// 本体の中だけ。
///
/// 較正: 1 字の計測か em の箱の測りを `create_text_layout` の直呼びへ戻すと `draw_metrics.rs` の行で赤。
#[test]
fn only_create_line_layout_creates_text_layouts() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stray = Vec::new();
    let mut inside = 0;
    for entry in std::fs::read_dir(&src).expect("src が読める") {
        let path = entry.expect("src の項目が読める").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") {
            continue;
        }
        let body = std::fs::read_to_string(&path).expect("ソースが読める");
        let (outside, count) = text_layout_calls(&name, &body);
        stray.extend(outside);
        inside += count;
        if name == "draw.rs" {
            // 較正: 作業木の改行が CRLF（core.autocrlf）でも同じ判定になる。
            let crlf = body.replace("\r\n", "\n").replace('\n', "\r\n");
            assert_eq!(
                text_layout_calls(&name, &crlf),
                (Vec::new(), count),
                "draw.rs を CRLF にすると判定が変わる"
            );
        }
    }
    assert!(
        stray.is_empty(),
        "生成口の外で TextLayout を作っている: {stray:?}"
    );
    assert!(
        inside > 0,
        "生成口の本体に生成の呼び出しが見つからない（走査の較正）"
    );
}

/// ファイル 1 つの TextLayout の生成の呼び出しを、生成口の本体の外（`ファイル名:行`）と中（数）に分ける。
fn text_layout_calls(name: &str, body: &str) -> (Vec<String>, usize) {
    // 作業木の改行は CRLF のこともある（core.autocrlf）——本体の終わりの目印を LF で探すため揃える。
    let body = body.replace("\r\n", "\n");
    // create_line_layout の本体（宣言の行から最初の行頭の `}` まで）。
    let span = (name == "draw.rs")
        .then(|| {
            let start = body.find("pub(crate) fn create_line_layout(")?;
            let end = start + body[start..].find("\n}\n")?;
            Some(start..end)
        })
        .flatten();
    let (mut outside, mut inside) = (Vec::new(), 0);
    for needle in ["create_text_layout(", "CreateTextLayout("] {
        for (at, _) in body.match_indices(needle) {
            if span.as_ref().is_some_and(|s| s.contains(&at)) {
                inside += 1;
            } else {
                outside.push(format!("{name}:{}", body[..at].lines().count()));
            }
        }
    }
    (outside, inside)
}

/// L3: 游ゴシック 20px の縦書き（2 方向）で、「…「繋がってる」」の 1 字ずつの計測
/// （`DWriteMetrics::advance`）と、同じ書式で生成口が組んだ行の cluster の幅が全部一致する。
///
/// 較正の記録: 列のレシピの有無はこの文字列の送り幅を変えない（1 字の計測を生成口へ寄せる前も緑）。
/// 本試験は「計測と行が食い違わない」の見張りで、生成口が 1 つであることは L2 が固定する。
#[test]
fn per_character_measurements_match_the_vertical_line_clusters() {
    use areka_parsers::balloon::{Font, FontColor};

    use super::super::DWriteMetrics;
    use crate::layout::GlyphMetrics;
    use crate::state::TextLayerConfig;

    const TEXT: &str = "…「繋がってる」";
    const EM: f32 = 20.0;
    let factory = shared_factory().expect("DWrite factory が作れる");
    let resolved = ResolvedFont::resolve(&model_with_font(Font::new(
        Some("游ゴシック".to_owned()),
        Some(EM as u32),
        FontColor::new(None, None, None),
    )));
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let metrics = DWriteMetrics::new(&factory, &resolved, mode, &TextLayerConfig::default())
            .expect("DWriteMetrics が作れる");
        assert!(
            metrics
                .fonts()
                .family_for(&["游ゴシック".to_owned()])
                .is_some(),
            "実フォント 游ゴシック がこの機械に無い（代替フォントで緑にしない）"
        );
        let format = create_text_format(&factory, &resolved, mode).expect("TextFormat が作れる");
        let format = format.as_interface::<IDWriteTextFormat>();
        let line = create_line_layout(&factory, TEXT, format, EM, mode).expect("行が組める");
        let measured: Vec<f32> = TEXT
            .chars()
            .map(|c| metrics.advance(c.encode_utf8(&mut [0; 4]), EM))
            .collect();
        assert_eq!(
            advances(&line),
            measured,
            "{mode:?}: 1 字ずつの計測と行の cluster の幅が食い違う"
        );
    }
}

// ────────────────────────── §7 行の終わりの側のはみ出し

/// 行の終わりの字を斜体にすると、墨が字の送りの外（横書き＝右・縦書き＝下）へ出る。その量が
/// 行の長さの箱から測られ、行の範囲に入る。
#[test]
fn ink_past_the_end_of_the_row_is_measured_and_inside_the_row_range() {
    use crate::bindings::DWRITE_FONT_STYLE_ITALIC;
    use crate::canvas::{GlyphRunContent, RegionTransform, Resident, ResidentContent, TextEffects};
    use crate::layout::PositionedGlyph;
    use crate::viewbox::line_range;

    const TEXT: &str = "あf";
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        let (factory, format) = factory_and_format_for(mode);
        let mut store = LineLayoutStore::new(&factory);
        let italic = |layout: &IDWriteTextLayout| {
            let range = DWRITE_TEXT_RANGE {
                startPosition: 1,
                length: 1,
            };
            // SAFETY: 作ったばかりの行の 1 字の範囲へ書体の形を付けるだけ。
            unsafe { layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, range) }
                .ok()
                .map_err(super::super::device_err("SetFontStyle(test)"))
        };
        let layout = store
            .line_layout_decorated(
                0,
                TEXT,
                &format,
                BLOCK_EXTENT,
                mode,
                &[StyleId(0), StyleId(1)],
                italic,
            )
            .expect("斜体の行が組める");
        let overhang = store.overhang(0).expect("測ってある");
        let end = match mode {
            WritingMode::HorizontalTb => overhang.right,
            _ => overhang.bottom,
        };
        assert!(end > 0.0, "{mode:?}: 行の終わりのはみ出し {overhang:?}");

        let len: f32 = advances(&layout).iter().sum();
        // 比べる答え: 箱の行の向きの寸を行の長さにした行で測った終わりの側。
        let reference = create_line_layout(&factory, TEXT, &format, BLOCK_EXTENT, mode).unwrap();
        italic(&reference).unwrap();
        // SAFETY: 作ったばかりの行の箱の寸を変えるだけ。
        let o = unsafe {
            match mode {
                WritingMode::HorizontalTb => reference.SetMaxWidth(len),
                _ => reference.SetMaxHeight(len),
            }
            .ok()
            .unwrap();
            let mut o = DWRITE_OVERHANG_METRICS::default();
            reference.GetOverhangMetrics(&mut o).ok().unwrap();
            o
        };
        let ink_end = len
            + match mode {
                WritingMode::HorizontalTb => o.right,
                _ => o.bottom,
            };
        let glyphs = vec![PositionedGlyph {
            text: TEXT.into(),
            inline_pos: 0.0,
            advance: len,
            style: StyleId::DEFAULT,
        }];
        let size = match mode {
            WritingMode::HorizontalTb => (len, BLOCK_EXTENT),
            _ => (BLOCK_EXTENT, len),
        };
        let resident = Resident {
            content: ResidentContent::GlyphRun(GlyphRunContent {
                glyphs: glyphs.into(),
                size,
            }),
            transform: RegionTransform::translation(0.0, 0.0),
            effects: TextEffects::default(),
        };
        for k in [1.0, 1.25, 1.5, 2.0] {
            let range = line_range(&resident, k, overhang).unwrap();
            let range_end = match mode {
                WritingMode::HorizontalTb => range.right,
                _ => range.bottom,
            };
            assert!(
                range_end as f32 >= ink_end * k,
                "{mode:?} k={k}: 範囲の端 {range_end} < 墨の端 {}",
                ink_end * k
            );
        }
    }
}
