//! [`DWriteMetrics`] の見た目込み計測。
//!
//! 送り幅は「文字」だけでなく「その文字に効く見た目」（候補列・大きさ・太字・斜体＝
//! `FontKey`）で決まる。既定の見た目は装飾を入れる前と同じ値のまま——本ファイルは
//! **装飾を入れる前に実測した値を字義の期待値**として置き、委譲先が同じだから同じ、
//! という恒真の突き合わせにしない。
//!
//! | § | 内容 |
//! |---|---|
//! | §1 | 既定の見た目の計測値が装飾導入前と同一 |
//! | §2 | 大きさが計測値に効く（太字は §3 が鍵の違いを・§4 が送り量を見る） |
//! | §3 | 試験用書式は計測鍵ごとに 1 度だけ生成 |
//! | §4 | 計測値＝装飾入りで組んだ行の実際の文字送り量 |
//! | §5 | 共有の台帳の構築口（束縛書式が候補列の解決を通ることは §7 が太さで見る） |
//! | §6 | 縦書きの em の箱の置き場の実測 |
//! | §7 | 束縛書式の太さ・斜体（檻 F1） |
//! | §8 | 計測鍵の試験用書式の顔（檻 F2〜F4） |
//! | §9 | 横書きの字の箱の上端の実測 |
//! | §10 | 上限と測り直し |
//!
//! **較正**（実測 2026-09-12）——実装を次の
//! 4 通りに壊すと、それぞれ本ファイルの述語が赤になることを確かめてある。
//!
//! | 壊し方 | 赤になる述語 |
//! |---|---|
//! | 見た目を無視して常に束縛書式で測る | §2 §3 §4 §5（5 本） |
//! | 記憶の鍵を文字だけへ戻す | §2 §3 §5（3 本） |
//! | 鍵ごとの試験用書式を毎回作り直す | §3（1 本） |
//! | 家族名を候補列の解決でなく決め打ちにする | `draw_format_metrics_tests.rs` の家族名の檻 |
//!
//! 3 番目は**保持庫の要素数**では捕まらない（同じ鍵で作り直しても要素数は増えない）。
//! §3 が数えるのは実際の生成回数。

use areka_sakura::cluster::clusters;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_TEXT_RANGE, IDWriteTextLayout,
};
use windows::core::HSTRING;
use wintf::com::dwrite::{DWriteTextLayoutExt, dwrite_create_factory};

use std::rc::Rc;

use super::super::ProbeCache;
use super::super::test_support::{
    PASTA_FONT_NAMES, default_metrics, empty_font, face_of, model_with_font, require_yu_gothic,
    with_log_cage,
};
use super::super::{LineLayoutStore, ResolvedFont, create_text_format};
use super::DWriteMetrics;
use crate::layout::GlyphMetrics;
use crate::look::{StyleId, TextLook};
use crate::state::TextLayerConfig;
use crate::writing::WritingMode;

/// 装飾を入れる**前**（2026-09-12 実測）の既定の見た目——ＭＳ ゴシック 12——の送り幅。
/// 委譲の形が変わっても、この字義の値が動いたら退行。
const ADVANCE_FULLWIDTH_AT_12: f32 = 12.0;
/// 同上・半角（ASCII）。
const ADVANCE_ASCII_AT_12: f32 = 6.0;

const HORIZONTAL: WritingMode = WritingMode::HorizontalTb;
const VERTICAL: WritingMode = WritingMode::VerticalRl;

/// 既定の見た目（ＭＳ ゴシック 12・装飾なし）。
fn default_look() -> TextLook {
    ResolvedFont::resolve(&model_with_font(empty_font()))
        .looks
        .default
}

/// 既定の見た目から 1 項目だけ変えた見た目。
fn look_with(f: impl FnOnce(&mut TextLook)) -> TextLook {
    let mut look = default_look();
    f(&mut look);
    look
}

/// 既定フォントの計測器（本番と同じ生成口）。
fn metrics() -> DWriteMetrics {
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    default_metrics(&factory, WritingMode::HorizontalTb)
}

// ────────────────────────── §1 既定の見た目は装飾導入前と同一

/// 既定の見た目の計測値が、装飾を入れる前に実測した値と同一。
#[test]
fn the_default_look_measures_exactly_what_it_measured_before_decorations_existed() {
    let m = metrics();
    let look = default_look();
    assert_eq!(
        m.advance_styled("あ", &look),
        ADVANCE_FULLWIDTH_AT_12,
        "既定の見た目の全角の送り幅が装飾導入前の実測値から動いた"
    );
    assert_eq!(
        m.advance_styled("A", &look),
        ADVANCE_ASCII_AT_12,
        "既定の見た目の半角の送り幅が装飾導入前の実測値から動いた"
    );
    // 束縛書式の経路（`advance` の入口）とも同値——2 つの入口が割れていない。
    assert_eq!(m.advance_styled("あ", &look), m.advance("あ", look.height));
}

// ────────────────────────── §2 大きさが計測値に効く

/// 大きさを 2 倍にすると送り幅が増える。**既定を先に測ってから** styled を測る——
/// 記憶の鍵が文字だけへ戻ると、ここで既定の値が返ってきて赤くなる。
#[test]
fn doubling_the_size_widens_the_advance_even_after_the_default_was_measured_first() {
    let m = metrics();
    let base = m.advance_styled("あ", &default_look());
    assert_eq!(base, ADVANCE_FULLWIDTH_AT_12);

    let doubled = m.advance_styled(
        "あ",
        &look_with(|l| l.height = ADVANCE_FULLWIDTH_AT_12 * 2.0),
    );
    assert!(
        doubled > base,
        "大きさ 2 倍の送り幅 {doubled} が既定 {base} を超えていない（見た目が計測に効いていない）"
    );
    assert_eq!(
        doubled,
        ADVANCE_FULLWIDTH_AT_12 * 2.0,
        "等幅の全角は大きさに正比例する"
    );
}

// ────────────────────────── §3 試験用書式は鍵ごとに 1 度だけ

/// 同じ計測鍵で 2 度目を測っても試験用書式は**生成されない**。鍵が違えば生成される。
///
/// 数えるのは保持庫の要素数ではなく**実際の生成回数**——同じ鍵で作り直しても要素数は
/// 増えないので、要素数では「鍵ごとに 1 度だけ」を見張れない（実測 2026-09-12）。
#[test]
fn a_probe_format_is_created_once_per_measurement_key() {
    let m = metrics();
    let big = look_with(|l| l.height = 24.0);

    assert_eq!(
        m.probe_format_creations(),
        0,
        "既定の見た目しか測っていない間は試験用書式を作らない（束縛書式を使う）"
    );
    m.advance_styled("あ", &default_look());
    assert_eq!(m.probe_format_creations(), 0);

    m.advance_styled("あ", &big);
    assert_eq!(
        m.probe_format_creations(),
        1,
        "鍵 1 つ目で 1 度だけ生成する"
    );
    m.advance_styled("あ", &big);
    m.advance_styled("い", &big);
    assert_eq!(
        m.probe_format_creations(),
        1,
        "同じ鍵の 2 度目・別の文字では試験用書式を作り直さない"
    );

    m.advance_styled("あ", &look_with(|l| l.bold = true));
    assert_eq!(m.probe_format_creations(), 2, "鍵が違えばもう 1 度作る");
}

/// 記憶の鍵は「文字と計測鍵」——同じ文字でも鍵が違えば別の記憶になる。
#[test]
fn the_measurement_cache_is_keyed_by_character_and_measurement_key() {
    let m = metrics();
    let big = look_with(|l| l.height = 24.0);

    m.advance_styled("あ", &default_look());
    assert_eq!(m.cached_probe_count(), 1);
    m.advance_styled("あ", &big);
    assert_eq!(
        m.cached_probe_count(),
        2,
        "同じ文字でも鍵が違えば別の記憶（鍵が文字だけなら 1 のまま＝赤）"
    );
    m.advance_styled("あ", &big);
    assert_eq!(m.cached_probe_count(), 2, "同じ組は測り直さない");
}

/// 台帳の台詞の番号が進むと、既定の鍵以外の試験用書式と字幅を捨てて作り直す（作り直しの数が
/// 増え、測った値は同じ）。既定の鍵の字幅は残す（表の寿命は 1 つの台詞のあいだ）。
#[test]
fn a_new_talk_rebuilds_non_default_formats_and_keeps_default_advances() {
    let m = metrics();
    let big = look_with(|l| l.height = 24.0);
    m.advance_styled("あ", &default_look());
    let before = m.advance_styled("あ", &big);
    assert_eq!((m.probe_format_creations(), m.cached_probe_count()), (1, 2));

    m.fonts().forget_talk();
    assert_eq!(
        m.advance_styled("い", &default_look()),
        ADVANCE_FULLWIDTH_AT_12
    );
    assert_eq!(
        m.cached_probe_count(),
        2,
        "既定の鍵の「あ」は残り、既定でない鍵の「あ」は捨てた（残った 1＋新しい「い」1）"
    );
    assert_eq!(m.advance_styled("あ", &big), before, "測った値は同じ");
    assert_eq!(
        m.probe_format_creations(),
        2,
        "次の台詞では既定でない鍵の試験用書式を作り直す"
    );
}

/// 台詞の切れ目で残す既定の鍵の字幅は、1 つのスカラーの字だけ。結合文字や
/// ZWJ で繋いだ字（クラスタ）は組み合わせに頭打ちが無いので、台詞をまたいで覚えない。
#[test]
fn a_new_talk_keeps_only_single_scalar_default_advances() {
    let m = metrics();
    for text in ["あ", "か\u{3099}", "\u{1F44D}\u{1F3FD}"] {
        m.advance_styled(text, &default_look());
    }
    assert_eq!(m.cached_probe_count(), 3);

    m.fonts().forget_talk();
    m.advance_styled("い", &default_look());
    assert_eq!(
        m.cached_probe_count(),
        2,
        "「あ」と新しい「い」だけが残り、複数のスカラーの字は捨てた"
    );
}

/// 作れない鍵（高さ 0＝DirectWrite が断る）は失敗を覚え、2 回測っても `error!` は 1 件で縮退の
/// 字幅を返す。次の台詞の切れ目で 1 度だけ試し直す（記録は台詞ごとに高々 1 回）。
#[test]
fn an_unbuildable_key_logs_one_error_per_talk() {
    let m = metrics();
    let broken = look_with(|l| l.height = 0.0);
    let (advances, _, errors) = with_log_cage(|| {
        [
            m.advance_styled("あ", &broken),
            m.advance_styled("い", &broken),
        ]
    });
    assert_eq!(
        advances,
        [0.0, 0.0],
        "縮退の字幅（その見た目の大きさ 0）で続ける"
    );
    assert_eq!(errors, 1, "覚えた失敗は台詞のあいだ試し直さない");
    assert_eq!(m.cached_probe_count(), 0, "失敗は成功の数に数えない");

    m.fonts().forget_talk();
    let (_, _, errors) = with_log_cage(|| m.advance_styled("あ", &broken));
    assert_eq!(errors, 1, "次の台詞では試し直す");
}

// ────────────────────────── §4 計測値＝装飾入りで組んだ行の送り量

/// 後半 3 文字（UTF-16 で 1 文字 1 単位）へ焼く範囲。
const STYLED_RANGE: DWRITE_TEXT_RANGE = DWRITE_TEXT_RANGE {
    startPosition: 3,
    length: 3,
};

/// 行の前半は既定・後半は「2 倍＋太字＋斜体」で焼いた行を実際に組み、DirectWrite が
/// 返す文字ごとの送り量と、計測器の値が一致する（計算どうしの突き合わせにしない）。
#[test]
fn styled_measurements_match_the_cluster_advances_of_a_decorated_line() {
    const LINE: &str = "あいうかきく";

    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    let plain = default_look();
    let styled = look_with(|l| {
        l.height = 24.0;
        l.bold = true;
        l.italic = true;
    });
    let m = default_metrics(&factory, WritingMode::HorizontalTb);
    let resolved = ResolvedFont::resolve(&model_with_font(empty_font()));
    let format = create_text_format(&factory, &resolved, WritingMode::HorizontalTb)
        .expect("既定フォントの TextFormat");

    let mut store = LineLayoutStore::new(&factory);
    let ids = [
        StyleId::DEFAULT,
        StyleId::DEFAULT,
        StyleId::DEFAULT,
        StyleId(1),
        StyleId(1),
        StyleId(1),
    ];
    let layout: IDWriteTextLayout = store
        .line_layout_decorated(
            0,
            LINE,
            &format,
            styled.height,
            WritingMode::HorizontalTb,
            &ids,
            |layout| {
                unsafe {
                    layout
                        .SetFontFamilyName(&HSTRING::from(styled.name[0].as_str()), STYLED_RANGE)
                        .expect("SetFontFamilyName");
                    layout
                        .SetFontSize(styled.height, STYLED_RANGE)
                        .expect("SetFontSize");
                    layout
                        .SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, STYLED_RANGE)
                        .expect("SetFontWeight");
                    layout
                        .SetFontStyle(DWRITE_FONT_STYLE_ITALIC, STYLED_RANGE)
                        .expect("SetFontStyle");
                }
                Ok(())
            },
        )
        .expect("装飾入りの行が組める");

    let widths: Vec<f32> = layout
        .get_cluster_metrics()
        .expect("cluster metrics")
        .iter()
        .map(|c| c.width)
        .collect();
    assert_eq!(
        widths.len(),
        LINE.chars().count(),
        "検証テキストは 1 文字＝1 クラスタの前提"
    );

    for (i, (ch, width)) in clusters(LINE).zip(&widths).enumerate() {
        let look = if i < 3 { &plain } else { &styled };
        assert_eq!(
            m.advance_styled(ch, look),
            *width,
            "{ch:?}（{i} 文字目・{}）: 計測値と実際に組んだ行の送り量が食い違う",
            if i < 3 { "既定" } else { "装飾" }
        );
    }
    // 対照: 前半と後半の送り量が実際に違う（全部が既定で焼かれていたら組が壊れている）。
    assert!(
        widths[3] > widths[0],
        "装飾側の送り量 {} が既定側 {} を超えていない＝行に装飾が焼かれていない",
        widths[3],
        widths[0]
    );
}

// ────────────────────────── §5 較正の対照

/// 共有の台帳を受け取る構築口が、自前の台帳を作る構築口と同じ計測値を返す。
#[test]
fn the_shared_catalog_constructor_measures_the_same_as_the_owning_one() {
    use super::super::FontCatalog;

    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    let resolved = ResolvedFont::resolve(&model_with_font(empty_font()));
    let shared = Rc::new(FontCatalog::new(&factory).expect("FontCatalog::new"));
    let m = DWriteMetrics::new_shared(
        &factory,
        &resolved,
        WritingMode::HorizontalTb,
        &TextLayerConfig::default(),
        Rc::clone(&shared),
        Rc::new(super::super::ProbeCache::new()),
    )
    .expect("共有台帳で DWriteMetrics が作れる");

    assert_eq!(
        m.advance_styled("あ", &default_look()),
        ADVANCE_FULLWIDTH_AT_12
    );
    assert_eq!(
        m.advance_styled("あ", &look_with(|l| l.height = 24.0)),
        24.0
    );
    assert!(
        std::ptr::eq(m.fonts(), Rc::as_ptr(&shared)),
        "共有で渡した台帳がそのまま使われていない（警告の源が 2 つに割れる）"
    );
}

// ────────────────────────── §6 縦書きの em の箱の置き場の実測

/// M: `vertical_em_box_left` は、束縛した書体と向きの列の
/// 基線から測った値（式 A ＝ left ＋ baseline − em/2）を返す。列のレシピ（行間 UNIFORM・基線は
/// 箱の幅の半分）の下では Yu Gothic UI・ＭＳ ゴシック・ぱすたの候補列（本番の解決で「游ゴシック」に
/// 引ける）の 2 方向とも 0（±0.001×em・大きさ 20 と 28・測りが成功した 0 で、縮退の 0 ではない）。列のレシピの前の値（Yu Gothic UI ∓0.1650・
/// 游ゴシック −0.3013／＋0.3008）。束縛と違う縦書きの向きを問われても 0。
/// 横書きに束縛した物は測らず既定の実装（列の箱の真ん中）と同じ値。
///
/// 較正: em の箱の測りを列のレシピ無しの TextLayout へ戻すと、Yu Gothic UI と游ゴシックの組が
/// 前の値（20 で ∓3.30・−6.03）で赤。
#[test]
fn vertical_em_box_left_is_measured_from_the_column_baseline() {
    use areka_parsers::balloon::{Font, FontColor};

    use crate::layout::column_centred_em_box_left;

    const PASTA: &str = PASTA_FONT_NAMES;
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    let bound = |name: &str, size: u32, mode: WritingMode| {
        let font = ResolvedFont::resolve(&model_with_font(Font::new(
            Some(name.to_owned()),
            Some(size),
            FontColor::new(None, None, None),
        )));
        DWriteMetrics::new(&factory, &font, mode, &TextLayerConfig::default())
            .expect("DWriteMetrics 生成")
    };
    require_yu_gothic(bound(PASTA, 20, WritingMode::VerticalRl).fonts());
    for name in ["Yu Gothic UI", "ＭＳ ゴシック", PASTA] {
        for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
            for size in [20u32, 28] {
                let em = size as f32;
                let m = bound(name, size, mode);
                // 縮退の 0 でなく測った 0 であること（測りそのものが成功している）。
                let measured =
                    super::measure_vertical_em_box_left_ratio(&factory, &m.format, em, mode);
                assert!(
                    measured.is_ok(),
                    "{name} {size} {mode:?}: em の箱を測れない（{measured:?}）"
                );
                let left = m.vertical_em_box_left(em, mode);
                assert!(
                    left.abs() <= 0.001 * em,
                    "{name} {size} {mode:?}: 測った em の箱の左 {left} が 0 でない（列のレシピの外で測っている）"
                );
            }
        }
    }
    // 束縛と違う縦書きの向きを問われても 0（古い ±s/2 の既定の実装へ落とさない）。
    for (bound_mode, asked) in [
        (WritingMode::VerticalRl, WritingMode::VerticalLr),
        (WritingMode::VerticalLr, WritingMode::VerticalRl),
    ] {
        assert_eq!(
            bound(PASTA, 20, bound_mode).vertical_em_box_left(20.0, asked),
            0.0,
            "{bound_mode:?} に束縛した物へ {asked:?} を問うた"
        );
    }
    // 横書きに束縛した物は測らない（既定の実装と同じ値）。
    let horizontal = bound(PASTA, 20, WritingMode::HorizontalTb);
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        assert_eq!(
            horizontal.vertical_em_box_left(20.0, mode),
            column_centred_em_box_left(horizontal.line_box_height(20.0), 20.0, mode),
            "横書きに束縛した物の {mode:?}"
        );
    }
}

// ────────────────────────── §7 束縛書式の太さ・斜体

/// F1: ぱすたの候補列に束縛した計測器の束縛書式は中太（500）。バルーン定義に `font.bold,1` を
/// 足すと 700、`font.italic,1` を足すと斜体。
///
/// 較正: 書式の太さ・斜体を NORMAL 決め打ちに戻すと 500／700／ITALIC のすべてで赤。
#[test]
fn f1_bound_format_carries_the_resolved_weight_and_the_default_bold_italic() {
    use areka_parsers::balloon::parse_str;
    use windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STYLE_NORMAL;

    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    let bound = |extra: &str| {
        let font = ResolvedFont::resolve(&parse_str(
            &format!("font.name,{PASTA_FONT_NAMES}\r\n{extra}"),
            None,
        ));
        DWriteMetrics::new(
            &factory,
            &font,
            WritingMode::HorizontalTb,
            &TextLayerConfig::default(),
        )
        .expect("DWriteMetrics 生成")
    };
    let plain = bound("");
    require_yu_gothic(plain.fonts());
    let weight_style =
        |m: &DWriteMetrics| unsafe { (m.format.GetFontWeight().0, m.format.GetFontStyle()) };

    assert_eq!(
        weight_style(&plain),
        (500, DWRITE_FONT_STYLE_NORMAL),
        "ぱすたの候補列は中太"
    );
    assert_eq!(
        weight_style(&bound("font.bold,1\r\n")),
        (700, DWRITE_FONT_STYLE_NORMAL),
        "font.bold,1 で太字"
    );
    assert_eq!(
        weight_style(&bound("font.italic,1\r\n")),
        (500, DWRITE_FONT_STYLE_ITALIC),
        "font.italic,1 で斜体（太さは名前の中太のまま）"
    );
}

// ────────────────────────── §8 計測鍵の試験用書式の顔

/// F2: 候補列「Yu Gothic Medium」の計測鍵の試験用書式は 500、同じ鍵の太字は 700、
/// 斜体は ITALIC。
///
/// 較正: 試験用書式の太さを鍵の太字だけで決める（顔の太さを捨てる）と 500 で赤。
#[test]
fn f2_probe_format_carries_the_weight_of_the_gdi_named_face() {
    use windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STYLE_NORMAL;

    let m = metrics();
    require_yu_gothic(m.fonts());
    let medium = look_with(|l| l.name = vec!["Yu Gothic Medium".into()].into());
    let probe =
        |look: &TextLook| face_of(&m.probe_format_for(&look.font_key()).expect("試験用書式"));

    assert_eq!(
        probe(&medium),
        ("Yu Gothic".to_owned(), 500, DWRITE_FONT_STYLE_NORMAL),
        "GDI の名前の鍵は家族名と中太"
    );
    assert_eq!(
        probe(&TextLook {
            bold: true,
            ..medium.clone()
        })
        .1,
        700,
        "太字の鍵は 700"
    );
    assert_eq!(
        probe(&TextLook {
            italic: true,
            ..medium.clone()
        }),
        ("Yu Gothic".to_owned(), 500, DWRITE_FONT_STYLE_ITALIC),
        "斜体の鍵は斜体（太さは名前の中太のまま）"
    );
}

/// F4: 束縛が中太（偽の GDI の表）の計測器で、候補が全滅した計測鍵の試験用書式は
/// 束縛の家族名・500（太字の鍵は 700）——ＭＳ ゴシック 400 で測らない。
///
/// 後半（その区間を含む行の cluster の幅と 1 字の計測の一致）と F3 は、本番の範囲指定
/// `apply_font_ranges` を通すため `viewbox_draw_decoration_face_tests.rs` に置く。
#[test]
fn f4_all_failed_key_is_measured_with_the_bound_face() {
    use areka_parsers::balloon::parse_str;
    use windows::Win32::Graphics::DirectWrite::{
        DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_MEDIUM,
    };

    use super::super::{FontCatalog, FontFace};

    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    require_yu_gothic(metrics().fonts());
    let fonts = Rc::new(FontCatalog::with_faces(
        &[],
        &[(
            "Yu Gothic Medium",
            FontFace {
                weight: DWRITE_FONT_WEIGHT_MEDIUM,
                ..FontFace::regular("Yu Gothic")
            },
        )],
    ));
    let font = ResolvedFont::resolve(&parse_str("font.name,Yu Gothic Medium\r\n", None));
    let m = DWriteMetrics::new_shared(
        &factory,
        &font,
        WritingMode::HorizontalTb,
        &TextLayerConfig::default(),
        fonts,
        Rc::new(super::super::ProbeCache::new()),
    )
    .expect("DWriteMetrics 生成");
    let failed = TextLook {
        name: vec!["NoSuchFontXYZ".into()].into(),
        ..font.looks.default.clone()
    };
    let bold = TextLook {
        bold: true,
        ..failed.clone()
    };
    let probe =
        |look: &TextLook| face_of(&m.probe_format_for(&look.font_key()).expect("試験用書式"));
    assert_eq!(
        probe(&failed),
        ("Yu Gothic".to_owned(), 500, DWRITE_FONT_STYLE_NORMAL),
        "全滅の鍵は束縛の顔（家族名・中太）で測る"
    );
    assert_eq!(probe(&bold).1, 700, "全滅の太字の鍵は束縛の顔＋太字");
}

// ────────────────────────── §9 横書きの字の箱の上端の実測

/// 横書きに束縛した計測器の `horizontal_char_box_top` は、生成時に測った「あ」1 字の行の基線から
/// ascent を引いた量（游ゴシック 20 → 6.2988・28 → 8.8184、行間 0 の
/// Yu Gothic UI・ＭＳ ゴシックは 0）。縦書きに束縛した物は 0。
///
/// 較正: 比を測らず 0 のままにすると游ゴシックの組が赤。
#[test]
fn horizontal_char_box_top_is_measured_from_the_line_baseline() {
    use areka_parsers::balloon::{Font, FontColor};

    const PASTA: &str = PASTA_FONT_NAMES;
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    let bound = |name: &str, size: u32, mode: WritingMode| {
        let font = ResolvedFont::resolve(&model_with_font(Font::new(
            Some(name.to_owned()),
            Some(size),
            FontColor::new(None, None, None),
        )));
        DWriteMetrics::new(&factory, &font, mode, &TextLayerConfig::default())
            .expect("DWriteMetrics 生成")
    };
    require_yu_gothic(bound(PASTA, 20, WritingMode::HorizontalTb).fonts());
    for (name, size, expected) in [
        (PASTA, 20u32, 6.2988f32),
        (PASTA, 28, 8.8184),
        ("Yu Gothic UI", 20, 0.0),
        ("ＭＳ ゴシック", 28, 0.0),
    ] {
        let em = size as f32;
        let top = bound(name, size, WritingMode::HorizontalTb).horizontal_char_box_top(em);
        assert!(
            (top - expected).abs() <= 0.01,
            "{name} {size}: 字の箱の上端 {top} が {expected} でない"
        );
    }
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        assert_eq!(
            bound(PASTA, 20, mode).horizontal_char_box_top(20.0),
            0.0,
            "{mode:?} に束縛した物"
        );
    }
}

// ────────────────────────── §10 上限と測り直し

fn probe_value(advance: f32) -> super::super::probe_cache::GlyphProbe {
    super::super::probe_cache::GlyphProbe {
        advance,
        ink: crate::layout::GlyphInk {
            baseline: 0.0,
            ink_top: 0.0,
            ink_bottom: 0.0,
        },
    }
}

/// 重みの定数は、`HashMap` の 1 枠（件 ＋ 制御 1 バイト）の伸びた直後の詰まり 7/16 と、
/// ヒープの塊の頭書き 16 バイト・16 バイト刻みから出した下限を下回らない。型が太ると赤。
#[test]
fn probe_cache_weights_cover_the_worst_case_of_their_types() {
    use std::mem::size_of;
    use std::sync::Arc;

    use super::super::probe_cache::{
        CondId, CondSlot, GlyphProbe, KEPT_ENTRY_BYTES, ProbesByText, TALK_KEY_BYTES, cond_bytes,
        talk_entry_bytes,
    };
    use crate::look::FontKey;

    let worst_slot = |entry: usize| ((entry + 1) * 16).div_ceil(7);
    let block = |len: usize| 16 + len.next_multiple_of(16);
    let talk_entry = size_of::<(Arc<str>, Option<GlyphProbe>)>();

    assert!(KEPT_ENTRY_BYTES >= worst_slot(size_of::<((CondId, char), GlyphProbe)>()));
    for len in [1, 3, 4, 15, 16, 40] {
        assert!(
            talk_entry_bytes(len) >= worst_slot(talk_entry) + block(16 + len),
            "字の綴り {len} バイト"
        );
        assert!(
            cond_bytes(len) >= 2 * size_of::<CondSlot>() + block(len),
            "家族名 {len} バイト"
        );
    }
    let smallest_inner_table = 4 * (talk_entry + 1) + 16 + 16;
    assert!(
        TALK_KEY_BYTES >= worst_slot(size_of::<(FontKey, ProbesByText)>()) + smallest_inner_table
    );
}

/// 成功だけ手放すと、失敗の件は引けたまま残り、重みは成功の件の分だけ減る。
#[test]
fn dropping_successes_keeps_failures_and_frees_exactly_the_successes() {
    use super::super::probe_cache::{TalkProbes, talk_entry_bytes};

    let key = default_look().font_key();
    let mut talk = TalkProbes::default();
    for text in ["あ", "い", "う"] {
        talk.insert(true, &key, text, Some(probe_value(12.0)));
    }
    for text in ["x", "y"] {
        talk.insert(true, &key, text, None);
    }
    let before = talk.weight();

    let freed = talk.drop_successes();

    assert_eq!(freed, 3 * talk_entry_bytes("あ".len()));
    assert_eq!(talk.weight(), before - freed);
    for text in ["x", "y"] {
        assert!(
            matches!(talk.get(&key, text), Some(None)),
            "失敗 {text} は残る"
        );
    }
    for text in ["あ", "い", "う"] {
        assert!(talk.get(&key, text).is_none(), "成功 {text} は手放す");
    }
}

/// 小さい上限の控えに失敗だけを入れ続けると、古い台詞の段 → 残す段 → 自分の成功の順に空けても
/// 足りなくなったところで断られ、その見た目は測らない側へ回る。どの呼び出しの後も帳簿は上限以下で、
/// 表から数え直した重みと一致する（残す段を空けた直後に同じ条件の字を入れるときも）。
/// 上限に届いた info は 1 行だけ。
#[test]
fn a_small_cap_refuses_failures_by_suppressing_the_look_and_never_exceeds_the_cap() {
    use log_capture_kit::count_levels;

    use super::super::probe_cache::{
        KEPT_ENTRY_BYTES, ProbeCache, ProbeCond, TALK_KEY_BYTES, talk_entry_bytes,
    };
    use super::super::{FontCatalog, FontFace};

    let cond = ProbeCond::new(
        &FontFace::regular("Yu Gothic"),
        false,
        false,
        12.0,
        WritingMode::HorizontalTb,
    );
    let entry = talk_entry_bytes("x0".len());
    let cap = cond.bytes() + 4 * KEPT_ENTRY_BYTES + TALK_KEY_BYTES + 6 * entry;
    let cache = ProbeCache::with_cap(cap);
    let check = |cache: &ProbeCache| {
        assert!(
            cache.weight() <= cache.cap(),
            "帳簿 {} が上限を超えた",
            cache.weight()
        );
        assert_eq!(cache.weight(), cache.recount(), "帳簿が表と食い違う");
    };
    let key = default_look().font_key();
    let other = look_with(|l| l.bold = true).font_key();

    let tight = ProbeCache::with_cap(cond.bytes() + 2 * KEPT_ENTRY_BYTES);
    let tight_talk = tight.join_talk(Rc::new(FontCatalog::with_faces(&[], &[])));
    let tight_id = tight.enter(cond.clone());
    for ch in ['あ', 'い', 'う'] {
        tight.keep(tight_id, ch, probe_value(12.0), tight_talk);
        check(&tight);
    }
    assert!(
        tight.kept(tight_id, 'う').is_some(),
        "空けた後は条件の重みごと入れ直す"
    );

    let quiet_fonts = Rc::new(FontCatalog::with_faces(&[], &[]));
    let quiet = cache.join_talk(Rc::clone(&quiet_fonts));
    cache.talk_insert(quiet, &other, "q", Some(probe_value(1.0)));
    quiet_fonts.forget_talk();
    check(&cache);

    let own = cache.join_talk(Rc::new(FontCatalog::with_faces(&[], &[])));
    let id = cache.enter(cond);
    for ch in ['あ', 'い', 'う', 'え'] {
        cache.keep(id, ch, probe_value(12.0), own);
        check(&cache);
    }
    cache.talk_insert(own, &key, "成功", Some(probe_value(24.0)));
    check(&cache);

    let (stored, counts) = count_levels(|| {
        let mut stored = 0;
        while !cache.talk_suppressed(own, &key) {
            let text = format!("x{stored}");
            cache.talk_insert(own, &key, &text, None);
            check(&cache);
            if cache.talk_get(own, &key, &text).is_some() {
                stored += 1;
            }
        }
        stored
    });

    assert_eq!(counts.info, 1, "上限に届いた記録は控えの寿命で 1 行");
    assert!(stored > 0, "上限まで失敗は覚える");
    assert!(
        cache.talk_get(quiet, &other, "q").is_none(),
        "黙った場所の古い表を捨てた"
    );
    assert!(cache.kept(id, 'あ').is_none(), "残す段を捨てた");
    assert!(
        cache.talk_get(own, &key, "成功").is_none(),
        "自分の成功を捨てた"
    );
    for n in 0..stored {
        assert!(
            matches!(cache.talk_get(own, &key, &format!("x{n}")), Some(None)),
            "覚えた失敗 x{n} は残る"
        );
    }
    let refused = format!("x{stored}");
    assert!(
        cache.talk_get(own, &key, &refused).is_none(),
        "断られた失敗は覚えない"
    );
    cache.leave_talk(own);
    cache.leave_talk(quiet);
    cache.leave(id);
    check(&cache);
    assert_eq!(cache.weight(), 0);
}

/// 控えの累計は台詞の切れ目に debug で 1 行。測りが増えていない切れ目では出さない。
#[test]
fn talk_boundary_logs_the_cumulative_cache_once_per_new_probes() {
    use log_capture_kit::{ExpectField, capture};

    use super::super::FontCatalog;
    use super::super::probe_cache::ProbeCache;

    let msg = "字の幅の控えの累計";
    let cache = ProbeCache::with_cap(1024);
    let own = cache.join_talk(Rc::new(FontCatalog::with_faces(&[], &[])));
    let other = cache.join_talk(Rc::new(FontCatalog::with_faces(&[], &[])));
    let count = |events: &[log_capture_kit::CapturedEvent]| {
        events.iter().filter(|e| e.message() == msg).count()
    };

    let (_, events) = capture(|| cache.reset_talk(own));
    assert_eq!(count(&events), 0, "測っていなければ出さない");

    cache.note_probe();
    cache.note_probe();
    let (_, events) = capture(|| {
        cache.reset_talk(own);
        cache.reset_talk(other);
    });
    assert_eq!(count(&events), 1, "切れ目は場所の数によらず 1 行");
    let line = events.iter().find(|e| e.message() == msg).unwrap();
    assert_eq!(line.level, tracing::Level::DEBUG);
    assert_eq!(line.expect_field("probes"), "2");
    assert_eq!(line.expect_field("overflows"), "0");
    assert_eq!(line.expect_field("peak"), "0");
    assert_eq!(line.expect_field("cap"), "1024");

    let (_, events) = capture(|| cache.reset_talk(own));
    assert_eq!(count(&events), 0, "測りが増えていなければ出さない");
    cache.leave_talk(own);
    cache.leave_talk(other);
}

/// 控えを共有する計測器（ＭＳ ゴシック・大きさ `height`・台帳は場所ごと）と、その既定の見た目。
fn shared(cache: &Rc<ProbeCache>, height: u32, mode: WritingMode) -> (DWriteMetrics, TextLook) {
    use areka_parsers::balloon::{Font, FontColor};
    let factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite factory");
    let font = Font::new(None, Some(height), FontColor::new(None, None, None));
    let resolved = ResolvedFont::resolve(&model_with_font(font));
    let fonts = Rc::new(super::super::FontCatalog::new(&factory).expect("FontCatalog::new"));
    let config = TextLayerConfig::default();
    let m = DWriteMetrics::new_shared(&factory, &resolved, mode, &config, fonts, Rc::clone(cache));
    (m.expect("共有の控えで作れる"), resolved.looks.default)
}

fn bolded(look: &TextLook) -> TextLook {
    let mut look = look.clone();
    look.bold = true;
    look
}

fn kanji(n: usize) -> String {
    char::from_u32(0x4E00 + n as u32).unwrap().to_string()
}

/// 横 12・横 16・縦 12 の 3 つの場所が 16 KiB の控えを共有し、各 300 字を既定と太字で 2 巡測る。
/// 測るたびに帳簿は上限以下で表の数え直しと一致し、上限に届いた info は 1 行、測った回数は決定論。
#[test]
fn three_locations_sharing_a_small_cap_never_exceed_it_and_measure_deterministically() {
    let run = || {
        let cache = Rc::new(ProbeCache::with_cap(16 * 1024));
        let places = [(12, HORIZONTAL), (16, HORIZONTAL), (12, VERTICAL)]
            .map(|(h, mode)| shared(&cache, h, mode));
        let (_, events) = log_capture_kit::capture(|| {
            for _ in 0..2 {
                for (i, (m, look)) in places.iter().enumerate() {
                    for n in 0..300 {
                        for l in [look, &bolded(look)] {
                            m.advance_styled(&kanji(i * 300 + n), l);
                            assert!(cache.weight() <= cache.cap(), "帳簿が上限を超えた");
                            assert_eq!(cache.weight(), cache.recount(), "帳簿が表と食い違う");
                        }
                    }
                }
            }
        });
        let reached = events
            .iter()
            .filter(|e| e.message().contains("上限に届いた"));
        assert_eq!(reached.count(), 1, "上限の記録は 1 行");
        cache.probes()
    };
    let first = run();
    assert!(first > 3 * 300 * 2, "上限で捨てた字を 2 巡目で測り直す");
    assert_eq!(first, run(), "同じ順なら測った回数も同じ");
}

/// 上限で捨てさせた「あ」「𠮷」とクラスタを測り直すと、送り幅とインクの 4 つの値がビットで同じ。
#[test]
fn glyphs_evicted_at_the_cap_remeasure_to_bit_identical_values() {
    let cache = Rc::new(ProbeCache::with_cap(16 * 1024));
    let (m, look) = shared(&cache, 12, HORIZONTAL);
    let read = |t: &str| {
        let advance = m.advance_styled(t, &look);
        let ink = m.horizontal_ink_styled(t, &look);
        [advance, ink.baseline, ink.ink_top, ink.ink_bottom].map(f32::to_bits)
    };
    let texts = ["あ", "𠮷", "か\u{3099}"];
    let before = texts.map(read);
    (0..200).for_each(|n| _ = m.advance_styled(&kanji(n), &bolded(&look)));
    let probes = cache.probes();
    assert_eq!(texts.map(read), before);
    assert_eq!(cache.probes(), probes + 3, "3 字とも捨てられて測り直した");
}

/// 上限の前は測り直さない。台詞を進めると既定の 1 スカラーは測らずに引け、既定のクラスタと
/// 既定でない見た目は測り直す。
#[test]
fn a_new_talk_remeasures_everything_but_kept_default_scalars() {
    let m = metrics();
    let big = look_with(|l| l.height = 24.0);
    let texts = [
        ("あ", default_look()),
        ("か\u{3099}", default_look()),
        ("あ", big),
    ];
    for _ in 0..2 {
        texts.iter().for_each(|(t, l)| _ = m.advance_styled(t, l));
    }
    assert_eq!(m.probes.probes(), 3, "上限の前に同じ字を測り直さない");
    m.fonts().forget_talk();
    let probed = texts.map(|(t, l)| {
        let before = m.probes.probes();
        m.advance_styled(t, &l);
        m.probes.probes() - before
    });
    assert_eq!(probed, [0, 1, 1]);
}

/// 計測器を捨てると帳簿は台詞の段の分だけ減り、残す段は残る。同じ条件の計測器は残す段を引く。
#[test]
fn dropping_a_measurer_frees_its_talk_tier_but_keeps_the_kept_tier() {
    use super::super::probe_cache::{TALK_KEY_BYTES, talk_entry_bytes};
    let cache = Rc::new(ProbeCache::with_cap(16 * 1024));
    let (m, look) = shared(&cache, 12, HORIZONTAL);
    m.advance_styled("あ", &look);
    m.advance_styled("あ", &bolded(&look));
    let talk_tier = TALK_KEY_BYTES + talk_entry_bytes("あ".len());
    let weight = cache.weight();
    drop(m);
    assert_eq!(cache.weight(), weight - talk_tier);
    assert_eq!(cache.weight(), cache.recount());
    let (m, look) = shared(&cache, 12, HORIZONTAL);
    let probes = cache.probes();
    assert_eq!(m.advance_styled("あ", &look), ADVANCE_FULLWIDTH_AT_12);
    assert_eq!(cache.probes(), probes, "作り直した計測器は残す段の字を引く");
}

/// 黙った場所の古い台詞の段が上限で先に捨てられ、測り続ける場所の残す段は残り、その場所の
/// 失敗を 1 件入れても測らない側へ回らない。
#[test]
fn a_silent_locations_stale_talk_tier_is_evicted_first_at_the_cap() {
    let cache = Rc::new(ProbeCache::with_cap(4096));
    let (quiet, look) = shared(&cache, 12, HORIZONTAL);
    let key = bolded(&look).font_key();
    (0..24).for_each(|n| _ = quiet.advance_styled(&kanji(n), &bolded(&look)));
    quiet.fonts().forget_talk();
    let (active, _) = shared(&cache, 12, HORIZONTAL);
    let measure_kept = || (100..140).for_each(|n| _ = active.advance_styled(&kanji(n), &look));
    measure_kept();
    let stale = cache.talk_get(quiet.talk, &key, &kanji(0));
    assert!(stale.is_none(), "黙った場所の古い表を捨てた");
    let probes = cache.probes();
    measure_kept();
    assert_eq!(cache.probes(), probes, "測り続ける場所の残す段は捨てない");
    cache.talk_insert(active.talk, &key, "失", None);
    let suppressed = cache.talk_suppressed(active.talk, &key);
    assert!(!suppressed, "失敗は測らない側へ回さない");
    let failure = cache.talk_get(active.talk, &key, "失");
    assert!(matches!(failure, Some(None)), "失敗は覚える");
}
