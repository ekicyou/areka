//! `parse`/`parse_str` 公開 facade の単体テスト（2 層マージ＋KV→型写像）。
//!
//! 検証対象は公開エントリ `areka_parsers::balloon::{parse, parse_str}`:
//! - 2 層マージの優先度（画像別優先／画像別欠落時 descript 継承／descript のみ）。
//! - 負値保持（`validrect.bottom,-56` → `Some(-56)`、`wordwrappoint.x,-34` → `Some(-34)`）。
//! - 非負保持。ピクセル解決は行わない。
//! - 寛容（未知キー無視／非数値 → `None`／空入力 → 全 `None`）。
//! - 接頭辞付きの distractor キー（`anchor.font.color.r` 等）が正規キーへ漏れないこと。
//! - RGB 部分欠落が個別 `None`（`font.color.r` のみ存在）。
//! - `writing_mode` の生文字列転記 4 パターン（単層／画像別上書き後勝ち／未指定＝`None`／
//!   未知値素通し・解釈しない）。
//! - SSP 正典キー `vertical` の生文字列転記 4 形（単層／面別上書き層の後勝ち／未指定＝`None`
//!   かつ宣言された `0` と区別／語彙外値素通し）。

use super::model::{BalloonCursor, CursorColor};
use super::parse::{parse, parse_str};
use std::collections::BTreeMap;

/// テスト用: `&[(k, v)]` からフラット KV `BTreeMap` を組む小ヘルパ。
pub(super) fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// 空 descript ＋画像別層 None → 全スカラ `None`（空入力）。
#[test]
fn empty_descript_yields_all_none() {
    let got = parse(&BTreeMap::new(), None);

    assert_eq!(got.windowposition().x(), None);
    assert_eq!(got.windowposition().y(), None);
    assert_eq!(got.origin().x(), None);
    assert_eq!(got.origin().y(), None);
    assert_eq!(got.wordwrappoint().x(), None);
    assert_eq!(got.wordwrappoint().y(), None);
    assert_eq!(got.validrect().top(), None);
    assert_eq!(got.validrect().bottom(), None);
    assert_eq!(got.validrect().left(), None);
    assert_eq!(got.validrect().right(), None);
    assert_eq!(got.font().name(), None);
    assert_eq!(got.font().height(), None);
    assert_eq!(got.font().color().r(), None);
    assert_eq!(got.font().color().g(), None);
    assert_eq!(got.font().color().b(), None);
}

/// descript のみ（画像別層 None）→ descript 値を反映し画像別由来値は付かない。
#[test]
fn descript_only_reflects_descript_values() {
    let descript = map(&[
        ("origin.x", "0"),
        ("origin.y", "0"),
        ("wordwrappoint.x", "-34"),
        ("font.name", "Yu Gothic UI"),
        ("font.height", "28"),
        ("font.color.r", "0"),
        ("font.color.g", "0"),
        ("font.color.b", "0"),
    ]);

    let got = parse(&descript, None);

    assert_eq!(got.origin().x(), Some(0));
    assert_eq!(got.origin().y(), Some(0));
    assert_eq!(got.wordwrappoint().x(), Some(-34));
    assert_eq!(got.font().name(), Some("Yu Gothic UI"));
    assert_eq!(got.font().height(), Some(28));
    assert_eq!(got.font().color().r(), Some(0));
    // descript に無いキー由来のスカラは None。
    assert_eq!(got.windowposition().x(), None);
    assert_eq!(got.windowposition().y(), None);
    assert_eq!(got.validrect().top(), None);
}

/// 画像別層が同一キーを上書き（後勝ち・画像別優先）。
#[test]
fn image_layer_overrides_same_key() {
    let descript = map(&[("windowposition.x", "10"), ("windowposition.y", "20")]);
    let image = map(&[("windowposition.x", "266"), ("windowposition.y", "-129")]);

    let got = parse(&descript, Some(&image));

    // 同一キーは画像別層が勝つ。
    assert_eq!(got.windowposition().x(), Some(266));
    assert_eq!(got.windowposition().y(), Some(-129));
}

/// 画像別層に無いキーは descript を継承。
#[test]
fn image_missing_key_inherits_descript() {
    let descript = map(&[("wordwrappoint.x", "-34"), ("font.height", "28")]);
    // 画像別層は windowposition のみ持ち、wordwrappoint/font は持たない。
    let image = map(&[("windowposition.x", "266")]);

    let got = parse(&descript, Some(&image));

    // 画像別上書き。
    assert_eq!(got.windowposition().x(), Some(266));
    // 画像別に無いキーは descript 継承。
    assert_eq!(got.wordwrappoint().x(), Some(-34));
    assert_eq!(got.font().height(), Some(28));
}

/// 負値は符号付きのまま保持しピクセル解決しない。
#[test]
fn negative_values_preserved_signed() {
    let descript = map(&[
        ("validrect.bottom", "-56"),
        ("wordwrappoint.x", "-34"),
        ("windowposition.y", "-129"),
    ]);

    let got = parse(&descript, None);

    assert_eq!(got.validrect().bottom(), Some(-56));
    assert_eq!(got.wordwrappoint().x(), Some(-34));
    assert_eq!(got.windowposition().y(), Some(-129));
}

/// 非負値はそのまま保持。
#[test]
fn non_negative_values_preserved() {
    let descript = map(&[
        ("validrect.top", "46"),
        ("validrect.left", "36"),
        ("font.height", "28"),
        ("font.color.g", "128"),
    ]);

    let got = parse(&descript, None);

    assert_eq!(got.validrect().top(), Some(46));
    assert_eq!(got.validrect().left(), Some(36));
    assert_eq!(got.font().height(), Some(28));
    assert_eq!(got.font().color().g(), Some(128));
}

/// 非数値値・範囲外は当該スカラを `None` へ降格し継続。
#[test]
fn non_numeric_and_out_of_range_demote_to_none() {
    let descript = map(&[
        ("validrect.top", "abc"), // 非数値 → None
        ("font.height", "-5"),    // u32 に負値 → parse Err → None
        ("font.color.r", "300"),  // u8 範囲外 → parse Err → None
        ("origin.x", "12"),       // 正常キーは継続して反映
    ]);

    let got = parse(&descript, None);

    assert_eq!(got.validrect().top(), None);
    assert_eq!(got.font().height(), None);
    assert_eq!(got.font().color().r(), None);
    // 不能キーがあっても他キーは反映される（局所降格・全域継続）。
    assert_eq!(got.origin().x(), Some(12));
}

/// 未知キー・接頭辞付きの distractor キーは正規キーへ漏れず無視される。
/// `anchor.font.color.r`・`number.font.height`・`sstpmessage.font.height`・`cursor.font.color.r`
/// は正規の `font.color.r`／`font.height` を汚染しない（完全一致キー引きゆえ）。
#[test]
fn distractor_keys_do_not_leak_into_modeled_scalars() {
    let descript = map(&[
        ("anchor.font.color.r", "180"),
        ("number.font.height", "24"),
        ("sstpmessage.font.height", "22"),
        ("cursor.font.color.r", "99"),
        ("arrow.x", "5"),
        ("onlinemarker.file", "online.png"),
        ("unknown.key.here", "42"),
    ]);

    let got = parse(&descript, None);

    // どの distractor も正規スカラへ漏れない。
    assert_eq!(got.font().color().r(), None);
    assert_eq!(got.font().height(), None);
}

/// RGB 部分欠落は個別 `None`（`font.color.r` のみ存在 → r=Some, g/b=None）。
#[test]
fn rgb_partial_absence_is_independently_none() {
    let descript = map(&[("font.color.r", "12")]);

    let got = parse(&descript, None);

    assert_eq!(got.font().color().r(), Some(12));
    assert_eq!(got.font().color().g(), None);
    assert_eq!(got.font().color().b(), None);
}

/// `parse_str` はデコード済み文字列 2 層を内部で KV 化して `parse` へ委譲する。
/// 画像別層文字列は同一キーを上書きする。
#[test]
fn parse_str_decodes_and_merges_two_layers() {
    let descript = "windowposition.x,10\nwordwrappoint.x,-34\nfont.height,28";
    let image = "windowposition.x,266";

    let got = parse_str(descript, Some(image));

    // 画像別文字列層が上書き。
    assert_eq!(got.windowposition().x(), Some(266));
    // 画像別に無いキーは descript 継承。
    assert_eq!(got.wordwrappoint().x(), Some(-34));
    assert_eq!(got.font().height(), Some(28));
}

/// `parse_str` の画像別層 None は descript 文字列のみを写像する。
#[test]
fn parse_str_descript_only() {
    let got = parse_str("validrect.bottom,-56", None);

    assert_eq!(got.validrect().bottom(), Some(-56));
    assert_eq!(got.windowposition().x(), None);
}

/// `windowposition.x`/`.limit` の生値転記: 2 層マージ後に勝った値が取れる。
///
/// 画像別層が同一キーを後勝ちで上書きし、その勝った生文字列がそのまま取れる。
/// 併せて既存の数値アクセサが無改変であること（`center` は `i32` パース不能ゆえ従来どおり
/// `None` へ降格）も固定する。
#[test]
fn windowposition_raw_two_layer_merge_takes_winner() {
    let descript = map(&[("windowposition.x", "10"), ("windowposition.limit", "1")]);
    let image = map(&[
        ("windowposition.x", "center"),
        ("windowposition.limit", "0"),
    ]);

    let got = parse(&descript, Some(&image));

    // 生値は画像別層が勝つ（後勝ち）。
    assert_eq!(got.windowposition_raw().x_raw(), Some("center"));
    assert_eq!(got.windowposition_raw().limit_raw(), Some("0"));
    // 既存の数値アクセサは無改変: `center` は非数値ゆえ従来どおり None。
    assert_eq!(got.windowposition().x(), None);
    assert_eq!(got.windowposition().y(), None);
}

/// 画像別層に無い `windowposition.*` は descript 基層を継承する。
#[test]
fn windowposition_raw_image_missing_key_inherits_descript() {
    let descript = map(&[
        ("windowposition.x", "bottom"),
        ("windowposition.limit", "0"),
    ]);
    // 画像別層は windowposition.* を持たない。
    let image = map(&[("font.height", "28")]);

    let got = parse(&descript, Some(&image));

    assert_eq!(got.windowposition_raw().x_raw(), Some("bottom"));
    assert_eq!(got.windowposition_raw().limit_raw(), Some("0"));
}

/// `windowposition.x`/`.limit` 未指定 → いずれも「値なし」（`None`）。
#[test]
fn windowposition_raw_unspecified_is_none() {
    let descript = map(&[("origin.x", "12")]);

    let got = parse(&descript, None);

    assert_eq!(got.windowposition_raw().x_raw(), None);
    assert_eq!(got.windowposition_raw().limit_raw(), None);
}

/// 数値指定も生文字列としてそのまま転記され、既存の数値アクセサと併存する。
#[test]
fn windowposition_raw_transcribes_numeric_verbatim() {
    let descript = map(&[
        ("windowposition.x", "266"),
        ("windowposition.y", "-129"),
        ("windowposition.limit", "1"),
    ]);

    let got = parse(&descript, None);

    // 生値は解釈せず文字列のまま。
    assert_eq!(got.windowposition_raw().x_raw(), Some("266"));
    assert_eq!(got.windowposition_raw().limit_raw(), Some("1"));
    // 既存の数値経路は無改変。
    assert_eq!(got.windowposition().x(), Some(266));
    assert_eq!(got.windowposition().y(), Some(-129));
}

/// 語彙外の値も解釈せず・警告せず素通しで転記される（転記層契約）。
///
/// 0/1 検証・キーワード判別・警告縮退は下流（placement 側の分類純関数）の責務であり、
/// parser はここで判断しない。
#[test]
fn windowposition_raw_out_of_vocabulary_values_pass_through() {
    let descript = map(&[
        ("windowposition.x", "diagonal"),
        ("windowposition.limit", "2"),
    ]);

    let got = parse(&descript, None);

    assert_eq!(got.windowposition_raw().x_raw(), Some("diagonal"));
    assert_eq!(got.windowposition_raw().limit_raw(), Some("2"));
    // 非数値 x は既存どおり数値スカラでは None。
    assert_eq!(got.windowposition().x(), None);
}

/// 前後空白は kv 層の trim で既に除かれており、転記層は追加の整形をしない。
#[test]
fn windowposition_raw_relies_on_kv_layer_trim() {
    let got = parse_str(
        "windowposition.limit,  0  \nwindowposition.x,  center  ",
        None,
    );

    assert_eq!(got.windowposition_raw().limit_raw(), Some("0"));
    assert_eq!(got.windowposition_raw().x_raw(), Some("center"));
}

/// `writing_mode` 単層指定（descript のみ）→ 生文字列がそのまま転記される。
#[test]
fn writing_mode_descript_single_layer_transcribed() {
    let descript = map(&[("writing_mode", "vertical_rl")]);

    let got = parse(&descript, None);

    assert_eq!(got.writing_mode(), Some("vertical_rl"));
}

/// `writing_mode` 画像別上書き（後勝ち）→ 画像別層の値が descript 基層を上書きする。
#[test]
fn writing_mode_image_layer_overrides_descript() {
    let descript = map(&[("writing_mode", "horizontal_tb")]);
    let image = map(&[("writing_mode", "vertical_rl")]);

    let got = parse(&descript, Some(&image));

    assert_eq!(got.writing_mode(), Some("vertical_rl"));
}

/// `writing_mode` 未指定 → `None`（転記フィールドの不在表現）。
#[test]
fn writing_mode_unspecified_is_none() {
    let descript = map(&[("origin.x", "12")]);

    let got = parse(&descript, None);

    assert_eq!(got.writing_mode(), None);
}

/// `writing_mode` 未知値も素通しで転記される（値の検証・語彙判定・fallback は下流責務・
/// parser は転記に徹する）。
#[test]
fn writing_mode_unknown_value_passes_through_raw() {
    let descript = map(&[("writing_mode", "diagonal_bt")]);

    let got = parse(&descript, None);

    // 未知語彙でも解釈せず生文字列のまま転記する。
    assert_eq!(got.writing_mode(), Some("diagonal_bt"));
}

/// `vertical` 単層指定（descript のみ）→ 生文字列がそのまま転記される。
#[test]
fn vertical_descript_single_layer_transcribed() {
    let descript = map(&[("vertical", "1")]);

    let got = parse(&descript, None);

    assert_eq!(got.vertical_raw(), Some("1"));
}

/// `vertical` 面別上書き層の後勝ち → 画像別層の値が descript 基層を上書きする。
///
/// 2 層マージはキー非依存なので、`vertical` も追加のマージ処理なしで後勝ちになる。
#[test]
fn vertical_image_layer_overrides_descript() {
    let descript = map(&[("vertical", "0")]);
    let image = map(&[("vertical", "1")]);

    let got = parse(&descript, Some(&image));

    assert_eq!(got.vertical_raw(), Some("1"));
}

/// `vertical` 未指定 → `None`。宣言された `0` とは区別して保持する。
///
/// 「未宣言」と「`0` の宣言」を潰さないことが共存規則（下流の書字方向の解決）の前提であり、
/// 両者を同一のモデル上で対比して固定する。
#[test]
fn vertical_unspecified_is_none_and_distinct_from_declared_zero() {
    let unspecified = parse(&map(&[("origin.x", "12")]), None);
    let declared_zero = parse(&map(&[("vertical", "0")]), None);

    assert_eq!(unspecified.vertical_raw(), None);
    // 宣言された `0` は `None` へ潰れない（未宣言との区別が保たれる）。
    assert_eq!(declared_zero.vertical_raw(), Some("0"));
}

/// `vertical` の語彙外値も解釈せず・警告せず素通しで転記される（転記層の無警告契約）。
///
/// `0`/`1` の検証・語彙外値の警告付き縮退は下流（書字方向の解決層）の責務であり、
/// parser はここで判断しない。
#[test]
fn vertical_out_of_vocabulary_value_passes_through_raw() {
    let got_numeric = parse(&map(&[("vertical", "2")]), None);
    let got_word = parse(&map(&[("vertical", "true")]), None);

    assert_eq!(got_numeric.vertical_raw(), Some("2"));
    assert_eq!(got_word.vertical_raw(), Some("true"));
}

/// 書体の飾り 5 本はそれぞれ宣言値がそのまま読める。
///
/// キーごとに互いに異なる値を入れ、取り違え（別キーへの写像）も赤にする。
#[test]
fn font_decoration_raw_five_keys_transcribed_verbatim() {
    let got = parse_str(
        "font.bold,1\nfont.italic,0\nfont.outline,11\nfont.strike,12\nfont.underline,13",
        None,
    );

    let d = got.font_decoration_raw();
    assert_eq!(d.bold(), Some("1"));
    assert_eq!(d.italic(), Some("0"));
    assert_eq!(d.outline(), Some("11"));
    assert_eq!(d.strike(), Some("12"));
    assert_eq!(d.underline(), Some("13"));
}

/// 影色 3 成分＋形態はそれぞれ宣言値がそのまま読める。
#[test]
fn font_shadow_raw_four_keys_transcribed_verbatim() {
    let descript = map(&[
        ("font.shadowcolor.r", "10"),
        ("font.shadowcolor.g", "20"),
        ("font.shadowcolor.b", "30"),
        ("font.shadowstyle", "offset"),
    ]);

    let got = parse(&descript, None);

    let s = got.font_shadow_raw();
    assert_eq!(s.color_r(), Some("10"));
    assert_eq!(s.color_g(), Some("20"));
    assert_eq!(s.color_b(), Some("30"));
    assert_eq!(s.style(), Some("offset"));
}

/// 未指定は 9 本すべて `None`。宣言された `0` は `Some("0")` で未指定と区別される
/// （既定値を代入しない）。
#[test]
fn font_base_keys_unspecified_are_none_and_distinct_from_declared_zero() {
    let unspecified = parse(&map(&[("origin.x", "12")]), None);

    let d = unspecified.font_decoration_raw();
    assert_eq!(d.bold(), None);
    assert_eq!(d.italic(), None);
    assert_eq!(d.outline(), None);
    assert_eq!(d.strike(), None);
    assert_eq!(d.underline(), None);
    let s = unspecified.font_shadow_raw();
    assert_eq!(s.color_r(), None);
    assert_eq!(s.color_g(), None);
    assert_eq!(s.color_b(), None);
    assert_eq!(s.style(), None);

    let declared_zero = parse(
        &map(&[("font.bold", "0"), ("font.shadowcolor.r", "0")]),
        None,
    );
    assert_eq!(declared_zero.font_decoration_raw().bold(), Some("0"));
    assert_eq!(declared_zero.font_shadow_raw().color_r(), Some("0"));
}

/// 正典の語彙に無い値も落とさず解釈せず素通しする。
///
/// `font.shadowcolor.r,300` は `u8` 範囲外だが、既存の `font.color.r` と違い `None` へ降格しない。
#[test]
fn font_base_keys_out_of_vocabulary_values_pass_through() {
    let got_numeric = parse(
        &map(&[
            ("font.bold", "2"),
            ("font.shadowstyle", "blur"),
            ("font.shadowcolor.r", "300"),
        ]),
        None,
    );
    let got_word = parse(&map(&[("font.bold", "yes")]), None);

    assert_eq!(got_numeric.font_decoration_raw().bold(), Some("2"));
    assert_eq!(got_numeric.font_shadow_raw().style(), Some("blur"));
    assert_eq!(got_numeric.font_shadow_raw().color_r(), Some("300"));
    assert_eq!(got_word.font_decoration_raw().bold(), Some("yes"));
}

/// 影色の「無効化の語 `none`」「数値」「未指定」は互いに異なる 3 状態として保たれる。
#[test]
fn font_shadowcolor_none_numeric_unspecified_are_three_distinct_states() {
    let none_word = parse(&map(&[("font.shadowcolor.r", "none")]), None);
    let numeric = parse(&map(&[("font.shadowcolor.r", "64")]), None);
    let unspecified = parse(&map(&[("origin.x", "12")]), None);

    let a = none_word.font_shadow_raw().color_r();
    let b = numeric.font_shadow_raw().color_r();
    let c = unspecified.font_shadow_raw().color_r();
    assert_eq!(a, Some("none"));
    assert_eq!(b, Some("64"));
    assert_eq!(c, None);
    assert_ne!(a, b);
    assert_ne!(a, c);
    assert_ne!(b, c);
}

/// 影色 3 成分の部分欠落は個別に `None`（`g` だけ宣言 → g=Some, r/b=None）。
#[test]
fn font_shadowcolor_partial_absence_is_independently_none() {
    let got = parse(&map(&[("font.shadowcolor.g", "77")]), None);

    let s = got.font_shadow_raw();
    assert_eq!(s.color_r(), None);
    assert_eq!(s.color_g(), Some("77"));
    assert_eq!(s.color_b(), None);
}

/// 書体の飾り 5 本＋影 4 本（基底 9 本）を宣言順に並べて読む。
fn base_nine(m: &super::BalloonModel) -> [Option<&str>; 9] {
    let d = m.font_decoration_raw();
    let s = m.font_shadow_raw();
    [
        d.bold(),
        d.italic(),
        d.outline(),
        d.strike(),
        d.underline(),
        s.color_r(),
        s.color_g(),
        s.color_b(),
        s.style(),
    ]
}

/// 基底 9 本のキー名（`base_nine` と同じ順）。
const BASE_NINE_KEYS: [&str; 9] = [
    "font.bold",
    "font.italic",
    "font.outline",
    "font.strike",
    "font.underline",
    "font.shadowcolor.r",
    "font.shadowcolor.g",
    "font.shadowcolor.b",
    "font.shadowstyle",
];

/// 9 本を両層に別の値で書くと、画像別の上書き層の値が勝つ。
#[test]
fn font_base_keys_image_layer_overrides_descript() {
    let descript: String = BASE_NINE_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{k},d{i}\n"))
        .collect();
    let image: String = BASE_NINE_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{k},i{i}\n"))
        .collect();

    let got = parse_str(&descript, Some(&image));

    assert_eq!(
        base_nine(&got),
        [
            Some("i0"),
            Some("i1"),
            Some("i2"),
            Some("i3"),
            Some("i4"),
            Some("i5"),
            Some("i6"),
            Some("i7"),
            Some("i8"),
        ]
    );
}

/// 画像別層が 9 本を持たないとき、既定層の値を引き継ぐ。
#[test]
fn font_base_keys_image_missing_key_inherits_descript() {
    let descript: String = BASE_NINE_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{k},d{i}\n"))
        .collect();

    let got = parse_str(&descript, Some("origin.x,3\nfont.height,20"));

    assert_eq!(
        base_nine(&got),
        [
            Some("d0"),
            Some("d1"),
            Some("d2"),
            Some("d3"),
            Some("d4"),
            Some("d5"),
            Some("d6"),
            Some("d7"),
            Some("d8"),
        ]
    );
    // 画像別層の別キーはちゃんと重なっている（層が読まれていないことによる偶然の緑を防ぐ）。
    assert_eq!(got.font().height(), Some(20));
}

/// 画像別層そのものが無いとき、既定層だけが写る。
#[test]
fn font_base_keys_descript_only_when_image_layer_absent() {
    let descript = map(&[
        ("font.bold", "1"),
        ("font.italic", "0"),
        ("font.outline", "1"),
        ("font.strike", "0"),
        ("font.underline", "1"),
        ("font.shadowcolor.r", "10"),
        ("font.shadowcolor.g", "none"),
        ("font.shadowcolor.b", "30"),
        ("font.shadowstyle", "outline"),
    ]);

    let got = parse(&descript, None);

    assert_eq!(
        base_nine(&got),
        [
            Some("1"),
            Some("0"),
            Some("1"),
            Some("0"),
            Some("1"),
            Some("10"),
            Some("none"),
            Some("30"),
            Some("outline"),
        ]
    );
}

/// 接頭辞付きのキー（影を含む・`disable.` を含む）を書いても、基底 14 本はすべて未指定のまま。
/// 既存の `distractor_keys_do_not_leak_into_modeled_scalars` は別に残す。
#[test]
fn prefixed_font_keys_do_not_leak_into_base_font_keys() {
    let descript = map(&[
        ("anchor.font.shadowcolor.r", "11"),
        ("anchor.font.shadowstyle", "offset"),
        ("anchor.notselect.font.shadowcolor.r", "12"),
        ("anchor.visited.font.shadowstyle", "outline"),
        ("cursor.font.shadowcolor.g", "13"),
        ("cursor.font.shadowstyle", "offset"),
        ("cursor.notselect.font.shadowcolor.b", "14"),
        ("number.font.height", "24"),
        ("sstpmessage.font.name", "MS Gothic"),
        ("communicatebox.font.color.r", "15"),
        ("disable.font.bold", "1"),
        ("anchor.font.bold", "1"),
        ("cursor.font.underline", "1"),
    ]);

    let got = parse(&descript, None);

    assert_eq!(got.font().name(), None);
    assert_eq!(got.font().height(), None);
    assert_eq!(got.font().color().r(), None);
    assert_eq!(got.font().color().g(), None);
    assert_eq!(got.font().color().b(), None);
    assert_eq!(base_nine(&got), [None; 9]);
}

/// 無効表示の 14 本のうち生文字列の 9 本（飾り 5＋影 4）を `base_nine` と同じ順に読む。
fn disable_nine(m: &super::BalloonModel) -> [Option<&str>; 9] {
    let d = m.disable_font().decoration_raw();
    let s = m.disable_font().shadow_raw();
    [
        d.bold(),
        d.italic(),
        d.outline(),
        d.strike(),
        d.underline(),
        s.color_r(),
        s.color_g(),
        s.color_b(),
        s.style(),
    ]
}

/// `disable.font.*` 14 本は基底と同じ形で `disable_font()` の各口から読める。
/// 大きさの非数値は基底と同じく未指定へ落ちる。
#[test]
fn disable_font_keys_are_transcribed_in_the_same_shape_as_base() {
    let got = parse_str(
        "disable.font.name,A,B\n\
         disable.font.height,20\n\
         disable.font.color.r,31\n\
         disable.font.color.g,32\n\
         disable.font.color.b,33\n\
         disable.font.bold,41\n\
         disable.font.italic,42\n\
         disable.font.outline,43\n\
         disable.font.strike,44\n\
         disable.font.underline,45\n\
         disable.font.shadowcolor.r,51\n\
         disable.font.shadowcolor.g,none\n\
         disable.font.shadowcolor.b,53\n\
         disable.font.shadowstyle,offset",
        None,
    );

    let f = got.disable_font().font();
    assert_eq!(f.name(), Some("A,B"));
    assert_eq!(f.height(), Some(20));
    assert_eq!(f.color().r(), Some(31));
    assert_eq!(f.color().g(), Some(32));
    assert_eq!(f.color().b(), Some(33));
    assert_eq!(
        disable_nine(&got),
        [
            Some("41"),
            Some("42"),
            Some("43"),
            Some("44"),
            Some("45"),
            Some("51"),
            Some("none"),
            Some("53"),
            Some("offset"),
        ]
    );

    // 大きさの非数値は基底と同じく未指定へ落ちる（基底側も並べて同じ形であることを見る）。
    let non_numeric = parse(
        &map(&[("disable.font.height", "abc"), ("font.height", "abc")]),
        None,
    );
    assert_eq!(non_numeric.disable_font().font().height(), None);
    assert_eq!(non_numeric.font().height(), None);
}

/// 基底と無効表示は互いに漏れない。無効表示が 0 本なら束は既定（全未指定）。
#[test]
fn base_and_disable_font_layers_do_not_leak_into_each_other() {
    let base_only = parse(&map(&[("font.bold", "1")]), None);
    assert_eq!(base_only.font_decoration_raw().bold(), Some("1"));
    assert_eq!(base_only.disable_font().decoration_raw().bold(), None);
    assert_eq!(base_only.disable_font(), &super::DisableFont::default());

    let disable_only = parse(&map(&[("disable.font.bold", "1")]), None);
    assert_eq!(
        disable_only.disable_font().decoration_raw().bold(),
        Some("1")
    );
    assert_eq!(disable_only.font_decoration_raw().bold(), None);

    let no_disable_keys = parse_str(
        "font.name,Yu Gothic UI\nfont.height,28\nfont.color.r,1\nfont.italic,1\nfont.shadowstyle,offset",
        None,
    );
    assert_eq!(
        no_disable_keys.disable_font(),
        &super::DisableFont::default()
    );
}

/// 無効表示の 14 本も 2 層の優先順位 3 形に従う。
#[test]
fn disable_font_keys_follow_the_two_layer_precedence() {
    let both = parse_str("disable.font.bold,d\n", Some("disable.font.bold,i\n"));
    assert_eq!(both.disable_font().decoration_raw().bold(), Some("i"));

    let image_missing = parse_str("disable.font.bold,d\n", Some("disable.font.italic,i\n"));
    assert_eq!(
        image_missing.disable_font().decoration_raw().bold(),
        Some("d")
    );
    // 画像別層が読まれていることを別キーで確かめる（層を読まないことによる偶然の緑を防ぐ）。
    assert_eq!(
        image_missing.disable_font().decoration_raw().italic(),
        Some("i")
    );

    let image_absent = parse_str("disable.font.bold,d\n", None);
    assert_eq!(
        image_absent.disable_font().decoration_raw().bold(),
        Some("d")
    );
}

/// `disable.font.` の前後に何か付いたキーは無効表示へ漏れない。
#[test]
fn disable_font_prefixed_variants_do_not_leak() {
    let got = parse(
        &map(&[
            ("anchor.disable.font.bold", "1"),
            ("disabled.font.bold", "1"),
        ]),
        None,
    );

    assert_eq!(got.disable_font(), &super::DisableFont::default());
    assert_eq!(disable_nine(&got), [None; 9]);
}

/// 写像対象の接頭辞なし `font.*` キー（実装側の表・カタログとは突き合わせない）。
const FONT_BASE_KEYS: [&str; 14] = [
    "font.name",
    "font.height",
    "font.color.r",
    "font.color.g",
    "font.color.b",
    "font.bold",
    "font.italic",
    "font.outline",
    "font.strike",
    "font.underline",
    "font.shadowcolor.r",
    "font.shadowcolor.g",
    "font.shadowcolor.b",
    "font.shadowstyle",
];

/// キー名 → 取り出し口。表に無いキー名は panic（表の綴り誤りを赤にする）。
fn read_font_key(
    f: &super::Font,
    d: &super::FontDecorationRaw,
    s: &super::FontShadowRaw,
    key: &str,
) -> Option<String> {
    let num = |v: Option<u32>| v.map(|n| n.to_string());
    match key {
        "font.name" => f.name().map(str::to_owned),
        "font.height" => num(f.height()),
        "font.color.r" => num(f.color().r().map(u32::from)),
        "font.color.g" => num(f.color().g().map(u32::from)),
        "font.color.b" => num(f.color().b().map(u32::from)),
        "font.bold" => d.bold().map(str::to_owned),
        "font.italic" => d.italic().map(str::to_owned),
        "font.outline" => d.outline().map(str::to_owned),
        "font.strike" => d.strike().map(str::to_owned),
        "font.underline" => d.underline().map(str::to_owned),
        "font.shadowcolor.r" => s.color_r().map(str::to_owned),
        "font.shadowcolor.g" => s.color_g().map(str::to_owned),
        "font.shadowcolor.b" => s.color_b().map(str::to_owned),
        "font.shadowstyle" => s.style().map(str::to_owned),
        other => panic!("FONT_BASE_KEYS に取り出し口の無いキー: {other}"),
    }
}

/// 対象キー集合は 14 本で、14 本すべて（と `disable.` 前置の 14 本）が写像から読み戻せる。
/// 値は互いに異なる数値（基底 100+i・無効表示 200+i）で、取り違えも赤にする。
#[test]
fn font_base_key_table_has_fourteen_entries_and_each_is_read_back_by_the_mapping() {
    assert_eq!(FONT_BASE_KEYS.len(), 14);
    let text: String = FONT_BASE_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{k},{}\ndisable.{k},{}\n", 100 + i, 200 + i))
        .collect();

    let got = parse_str(&text, None);

    let (df, dd, ds) = (
        got.disable_font().font(),
        got.disable_font().decoration_raw(),
        got.disable_font().shadow_raw(),
    );
    for (i, k) in FONT_BASE_KEYS.iter().enumerate() {
        let base = read_font_key(
            got.font(),
            got.font_decoration_raw(),
            got.font_shadow_raw(),
            k,
        );
        assert_eq!(base, Some((100 + i).to_string()), "基底 {k}");
        let disable = read_font_key(df, dd, ds, k);
        assert_eq!(disable, Some((200 + i).to_string()), "disable.{k}");
    }
}

/// 14 本と `disable.font.*` を書き足しても、既存 5 キーの読み出しと `font.*` 以外の解析結果は
/// 5 本だけの宣言と同じ。範囲外の色の未指定への降格も従来どおり。
#[test]
fn existing_five_font_keys_unchanged_when_new_keys_are_present() {
    let old = "font.name,MS Gothic\nfont.height,12\nfont.color.r,10\nfont.color.g,20\n\
               font.color.b,300\norigin.x,4\nwordwrappoint.x,-34\nvertical,1\n\
               validrect.bottom,-56\nwindowposition.x,7\ncursor.style,square_and_underline\n";
    let new = format!(
        "{old}font.bold,1\nfont.italic,0\nfont.outline,1\nfont.strike,1\nfont.underline,1\n\
         font.shadowcolor.r,none\nfont.shadowcolor.g,2\nfont.shadowcolor.b,3\n\
         font.shadowstyle,outline\ndisable.font.name,Arial\ndisable.font.height,99\n\
         disable.font.color.r,1\ndisable.font.bold,1\n"
    );
    let (before, after) = (parse_str(old, None), parse_str(&new, None));

    for got in [&before, &after] {
        assert_eq!(got.font().name(), Some("MS Gothic"));
        assert_eq!(got.font().height(), Some(12));
        assert_eq!(got.font().color().r(), Some(10));
        assert_eq!(got.font().color().g(), Some(20));
        assert_eq!(
            got.font().color().b(),
            None,
            "300 は u8 に入らず未指定へ降格"
        );
    }
    assert_ne!(after.font_decoration_raw(), before.font_decoration_raw());
    // 新しい 3 つの層を既定へ戻せば、残りのフィールドはすべて 5 本だけの解析と一致する。
    let stripped = after
        .with_font_decoration_raw(Default::default())
        .with_font_shadow_raw(Default::default())
        .with_disable_font(Default::default());
    assert_eq!(stripped, before);
}

/// 非選択中の印の 10 キーは `cursor_notselect()` で読め、面別の層が後勝ちする。
#[test]
fn cursor_notselect_keys_are_read_and_overridden_by_the_image_layer() {
    let descript = map(&[
        ("cursor.notselect.style", "square"),
        ("cursor.notselect.brush.color.r", "1"),
        ("cursor.notselect.brush.color.g", "2"),
        ("cursor.notselect.brush.color.b", "3"),
        ("cursor.notselect.pen.color.r", "4"),
        ("cursor.notselect.pen.color.g", "5"),
        ("cursor.notselect.pen.color.b", "6"),
        ("cursor.notselect.font.color.r", "7"),
        ("cursor.notselect.font.color.g", "8"),
        ("cursor.notselect.font.color.b", "9"),
    ]);
    let rgb = |r, g, b| CursorColor::new(Some(r), Some(g), Some(b));
    let expected = |style: &str, brush_r| {
        BalloonCursor::new(
            Some(style.to_owned()),
            rgb(brush_r, 2, 3),
            rgb(4, 5, 6),
            rgb(7, 8, 9),
            None,
        )
    };

    let base = parse(&descript, None);
    assert_eq!(base.cursor_notselect(), &expected("square", 1));
    assert_eq!(base.cursor(), &BalloonCursor::default());

    let image = map(&[
        ("cursor.notselect.style", "underline"),
        ("cursor.notselect.brush.color.r", "10"),
    ]);
    let overridden = parse(&descript, Some(&image));
    assert_eq!(overridden.cursor_notselect(), &expected("underline", 10));

    let absent = parse_str("cursor.style,square\ncursor.brush.color.r,1\n", None);
    assert_eq!(absent.cursor_notselect(), &BalloonCursor::default());
}
