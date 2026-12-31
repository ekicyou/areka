//! 「色指定」の解析（[`super::parse_color`]）と無効表示の混色（[`super::mix_disabled`]）の
//! 決定論テスト。
//!
//! ## 章立て
//!
//! | § | 内容 |
//! |---|---|
//! | §1 | 10 進 3 成分（境界・範囲外・非数・符号・書式の混在・成分数） |
//! | §2 | 百分率 3 成分（0〜255 への写像・境界・範囲外） |
//! | §3 | 16 進 3 桁と 6 桁（各桁 2 倍・両者の一致・桁数違い） |
//! | §4 | 色名表（母数・整列・全行の引き当て・実値の抜き取り・大文字は失敗） |
//! | §5 | 戻し先を表す語彙 8 語（既定／素の既定／無効表示／選択肢／アンカー 3 種） |
//! | §6 | 無効表示の混色（黒文字 × 白背景＝中間の灰・成分ごとの独立・端点） |
//! | §7 | 較正——過去の壊れ方を再現すると赤になる述語 |
//! | §8 | 選択肢マーカーの値（形状・描画方法 17 個・上書きと消去・値の誤り・描く結果） |
//!
//! **期待値は正典の式から書く**——実装が返した値を書き写さない。百分率は
//! `round(v * 255 / 100)`、16 進 3 桁は各桁を 2 倍（`#f0a` → `#ff00aa`）が正典の定め
//! （ukadoc「色指定（※）」）。
//!
//! 色名表を回すテストは、先に [`CSS_COLOR_NAMES`] の母数を固定してから回す——表が空の
//! ままだとループが恒真で緑になるため（§4）。また表を引き当てるだけのループは表の値が
//! 総崩れでも自己整合で緑になるので、正典の既知値を抜き取りで別に固定する（§4）。

use super::*;

/// 解析が成功して RGB になることを述べる補助（失敗は理由込みで落とす）。
fn rgb(args: &[&str]) -> (u8, u8, u8) {
    match parse_color(args) {
        Ok(ColorSpec::Rgb(r, g, b)) => (r, g, b),
        other => panic!("{args:?} が RGB に解析されない: {other:?}"),
    }
}

/// 解析が失敗することを述べ、その理由を返す補助。
fn reason(args: &[&str]) -> &'static str {
    match parse_color(args) {
        Err(e) => e.reason,
        Ok(spec) => panic!("{args:?} は解析失敗のはずだが {spec:?} になった"),
    }
}

// ---------------------------------------------------------------- §1 10 進 3 成分

/// 10 進 3 成分は 0〜255 をそのまま色にする（正典の記述例 `\f[color,100,150,200]`）。
#[test]
fn decimal_triple_is_taken_as_is() {
    assert_eq!(rgb(&["100", "150", "200"]), (100, 150, 200));
    assert_eq!(rgb(&["0", "0", "0"]), (0, 0, 0));
    assert_eq!(rgb(&["255", "255", "255"]), (255, 255, 255));
    // 成分ごとに独立（取り違え・使い回しを赤にする）。
    assert_eq!(rgb(&["1", "2", "3"]), (1, 2, 3));
}

/// 256 以上は範囲外として失敗し、色を決めない。
#[test]
fn decimal_out_of_range_is_rejected() {
    assert_eq!(reason(&["256", "0", "0"]), REASON_OUT_OF_RANGE);
    assert_eq!(reason(&["0", "256", "0"]), REASON_OUT_OF_RANGE);
    assert_eq!(reason(&["0", "0", "256"]), REASON_OUT_OF_RANGE);
    assert_eq!(reason(&["1000", "1000", "1000"]), REASON_OUT_OF_RANGE);
}

/// 非数（負値・小数・空・字）は失敗する。
#[test]
fn decimal_non_numeric_is_rejected() {
    assert_eq!(reason(&["-1", "0", "0"]), REASON_NOT_A_NUMBER);
    assert_eq!(reason(&["1.5", "0", "0"]), REASON_NOT_A_NUMBER);
    assert_eq!(reason(&["", "0", "0"]), REASON_NOT_A_NUMBER);
    assert_eq!(reason(&["0", "x", "0"]), REASON_NOT_A_NUMBER);
}

/// 符号付きの数は 10 進でも百分率でも受けない（正典は符号を許していない）。
///
/// `-1` だけを見ると「負だから範囲外で落ちた」に見えるが、`+1` を隣に置くと符号そのものを
/// 受けないことが字面で分かる。ukadoc は `\f[height,+3]` で先頭の `+` に
/// 「相対指定」という別の意味を与えているので、色指定が黙って吸収してはならない。
#[test]
fn decimal_leading_plus_is_rejected() {
    assert_eq!(reason(&["+1", "0", "0"]), REASON_NOT_A_NUMBER);
    assert_eq!(reason(&["0", "+1", "0"]), REASON_NOT_A_NUMBER);
    assert_eq!(reason(&["0", "0", "+255"]), REASON_NOT_A_NUMBER);
    assert_eq!(reason(&["+50%", "0%", "0%"]), REASON_NOT_A_NUMBER);
}

/// 先頭ゼロは 10 進数値として自然に読む（符号と違って別の意味を持たない）。
#[test]
fn decimal_leading_zero_is_accepted() {
    assert_eq!(rgb(&["0255", "007", "0"]), (255, 7, 0));
}

/// 3 成分は 10 進か百分率のどちらかに揃っていなければならない（正典のどの書式でもない形は失敗に落ちる）。
/// どちら向きの混ざり方も受けない。
#[test]
fn mixed_decimal_and_percent_is_rejected() {
    assert_eq!(reason(&["100", "50%", "200"]), REASON_MIXED_NOTATION);
    assert_eq!(reason(&["50%", "100", "20%"]), REASON_MIXED_NOTATION);
    assert_eq!(reason(&["100", "150", "200%"]), REASON_MIXED_NOTATION);
    assert_eq!(reason(&["50%", "90%", "20"]), REASON_MIXED_NOTATION);
}

/// 成分数が 1 でも 3 でもないときは失敗する。
#[test]
fn wrong_component_count_is_rejected() {
    assert_eq!(reason(&[]), REASON_COMPONENT_COUNT);
    assert_eq!(reason(&["0", "0"]), REASON_COMPONENT_COUNT);
    assert_eq!(reason(&["0", "0", "0", "0"]), REASON_COMPONENT_COUNT);
}

// ---------------------------------------------------------------- §2 百分率 3 成分

/// 百分率は 0〜100 を 0〜255 へ写す（`round(v * 255 / 100)`）。
#[test]
fn percent_triple_maps_to_0_255() {
    assert_eq!(rgb(&["0%", "0%", "0%"]), (0, 0, 0));
    assert_eq!(rgb(&["100%", "100%", "100%"]), (255, 255, 255));
    // round(50 * 255 / 100) = round(127.5) = 128
    assert_eq!(rgb(&["50%", "50%", "50%"]), (128, 128, 128));
    // 正典の記述例（`\f[anchor.font.color,50%,90%,20%]`）と同じ形。
    // round(90 * 255 / 100) = round(229.5) = 230 / round(20 * 255 / 100) = 51
    assert_eq!(rgb(&["50%", "90%", "20%"]), (128, 230, 51));
}

/// 100% を超える百分率は範囲外として失敗する。
#[test]
fn percent_out_of_range_is_rejected() {
    assert_eq!(reason(&["101%", "0%", "0%"]), REASON_OUT_OF_RANGE);
    assert_eq!(reason(&["0%", "255%", "0%"]), REASON_OUT_OF_RANGE);
}

/// 百分率の記号だけ・非数の百分率は失敗する。
#[test]
fn percent_non_numeric_is_rejected() {
    assert_eq!(reason(&["%", "0%", "0%"]), REASON_NOT_A_NUMBER);
    assert_eq!(reason(&["1.5%", "0%", "0%"]), REASON_NOT_A_NUMBER);
}

// ---------------------------------------------------------------- §3 16 進

/// 6 桁の 16 進は 2 桁ずつ 1 成分。大文字小文字は問わない。
#[test]
fn hex6_is_two_digits_per_component() {
    assert_eq!(rgb(&["#ff00aa"]), (0xff, 0x00, 0xaa));
    assert_eq!(rgb(&["#000000"]), (0, 0, 0));
    assert_eq!(rgb(&["#FFFFFF"]), (255, 255, 255));
    assert_eq!(rgb(&["#010203"]), (1, 2, 3));
}

/// 3 桁の 16 進は各桁を 2 倍にする。6 桁の対応形と一致する。
#[test]
fn hex3_doubles_each_digit_and_matches_hex6() {
    assert_eq!(rgb(&["#f0a"]), (0xff, 0x00, 0xaa));
    assert_eq!(rgb(&["#f0a"]), rgb(&["#ff00aa"]));
    assert_eq!(rgb(&["#000"]), rgb(&["#000000"]));
    assert_eq!(rgb(&["#fff"]), rgb(&["#ffffff"]));
    assert_eq!(rgb(&["#123"]), (0x11, 0x22, 0x33));
}

/// 3 桁 6 桁以外の桁数・16 進でない字は失敗する。
#[test]
fn hex_with_other_length_or_bad_digit_is_rejected() {
    assert_eq!(reason(&["#"]), REASON_BAD_HEX);
    assert_eq!(reason(&["#ff"]), REASON_BAD_HEX);
    assert_eq!(reason(&["#ffff"]), REASON_BAD_HEX);
    assert_eq!(reason(&["#fffffff"]), REASON_BAD_HEX);
    assert_eq!(reason(&["#gggggg"]), REASON_BAD_HEX);
    assert_eq!(reason(&["#gg0"]), REASON_BAD_HEX);
    assert_eq!(reason(&["#ａａ"]), REASON_BAD_HEX);
    assert_eq!(reason(&["#ａａａ"]), REASON_BAD_HEX);
}

/// 記録の理由の文は実際と合う——`#gggggg` は 6 字なので「桁数が違う」とは言わず、
/// u32 を越える 10 進（`4294967296`）は「数でない」でなく「範囲外」と言う。定数でなく字面で固定する。
#[test]
fn reason_text_matches_what_actually_failed() {
    assert_eq!(reason(&["#gggggg"]), "色指定が 3 桁か 6 桁の 16 進でない");
    assert_eq!(reason(&["4294967296", "0", "0"]), "色指定の成分が範囲外");
    assert_eq!(reason(&["4294967296%", "0%", "0%"]), "色指定の成分が範囲外");
}

/// 16 進は 1 成分の書式なので、3 成分に並べても受けない。
#[test]
fn hex_in_triple_form_is_rejected() {
    assert_eq!(
        reason(&["#ff0000", "#00ff00", "#0000ff"]),
        REASON_NOT_A_NUMBER
    );
}

// ---------------------------------------------------------------- §4 色名表

/// 表の母数を先に固定する（表が空だと §4 のループが恒真で緑になるため）。
/// 147 語＝HTML/CSS（SVG 1.1／CSS Color 3）の拡張色名キーワード全体。
#[test]
fn color_name_table_has_147_entries() {
    assert_eq!(CSS_COLOR_NAMES.len(), 147);
}

/// 表は名前で厳密昇順（＝整列済みかつ重複なし）。二分探索の前提を守る。
#[test]
fn color_name_table_is_strictly_sorted() {
    for pair in CSS_COLOR_NAMES.windows(2) {
        assert!(
            pair[0].0 < pair[1].0,
            "色名表が昇順でない、または重複がある: {:?} → {:?}",
            pair[0].0,
            pair[1].0
        );
    }
}

/// 表のすべての名前が引き当てられ、表の値と一致する。
#[test]
fn every_table_name_resolves_to_its_entry() {
    for (name, (r, g, b)) in CSS_COLOR_NAMES {
        assert_eq!(
            rgb(&[name]),
            (*r, *g, *b),
            "色名 {name} の引き当てが表と不一致"
        );
    }
}

/// 表の値そのものを正典の既知値で抜き取り固定する
/// （前のテストは表と実装の自己整合しか見ないので、表が総崩れでも緑になりうる）。
#[test]
fn well_known_color_names_have_canonical_values() {
    // 正典の記述例に出る 3 語（`\f[color,red]`／「red、white、black というような色名」）。
    assert_eq!(rgb(&["red"]), (0xff, 0x00, 0x00));
    assert_eq!(rgb(&["white"]), (0xff, 0xff, 0xff));
    assert_eq!(rgb(&["black"]), (0x00, 0x00, 0x00));
    // 綴り違いの同義語が同値であること。
    assert_eq!(rgb(&["gray"]), (0x80, 0x80, 0x80));
    assert_eq!(rgb(&["grey"]), rgb(&["gray"]));
    assert_eq!(rgb(&["aqua"]), rgb(&["cyan"]));
    assert_eq!(rgb(&["fuchsia"]), rgb(&["magenta"]));
    // 名前の直感に反する既知値（表を機械生成せず手で書いたときの取り違えを捕まえる）。
    assert_eq!(rgb(&["darkgray"]), (0xa9, 0xa9, 0xa9));
    assert!(
        rgb(&["darkgray"]) > rgb(&["gray"]),
        "darkgray は gray より明るいのが CSS の既知値"
    );
    assert_eq!(rgb(&["green"]), (0x00, 0x80, 0x00));
    assert_eq!(rgb(&["lime"]), (0x00, 0xff, 0x00));
}

/// 色名は小文字の完全一致のみ——大文字混じりは失敗する
/// （正典は「色名を表すキーワード(全て小文字)で指定可能」）。
#[test]
fn uppercase_color_name_is_rejected() {
    assert_eq!(reason(&["Red"]), REASON_UNKNOWN_TOKEN);
    assert_eq!(reason(&["RED"]), REASON_UNKNOWN_TOKEN);
    assert_eq!(reason(&["White"]), REASON_UNKNOWN_TOKEN);
    assert_eq!(reason(&["DarkGray"]), REASON_UNKNOWN_TOKEN);
}

/// 表に無い語は失敗する。空の 1 成分も同じ。
#[test]
fn unknown_word_is_rejected() {
    assert_eq!(reason(&["notacolor"]), REASON_UNKNOWN_TOKEN);
    assert_eq!(reason(&[""]), REASON_UNKNOWN_TOKEN);
    // CSS Color 4 で足された語は本表に無い（母数 147 の内訳を明示的に述べる）。
    assert_eq!(reason(&["rebeccapurple"]), REASON_UNKNOWN_TOKEN);
}

// ---------------------------------------------------------------- §5 戻し先の語彙

/// 戻し先を表す 8 語は色でなく語彙として返る。解決は上位層の担当。
#[test]
fn restore_target_words_are_vocabulary_not_colors() {
    assert_eq!(parse_color(&["default"]), Ok(ColorSpec::Default));
    assert_eq!(parse_color(&["default.plain"]), Ok(ColorSpec::DefaultPlain));
    assert_eq!(parse_color(&["disable"]), Ok(ColorSpec::Disable));
    assert_eq!(
        parse_color(&["default.cursor"]),
        Ok(ColorSpec::DefaultCursor)
    );
    assert_eq!(
        parse_color(&["default.cursornotselect"]),
        Ok(ColorSpec::DefaultCursorNotSelect)
    );
    assert_eq!(
        parse_color(&["default.anchor"]),
        Ok(ColorSpec::DefaultAnchor)
    );
    assert_eq!(
        parse_color(&["default.anchornotselect"]),
        Ok(ColorSpec::DefaultAnchorNotSelect)
    );
    assert_eq!(
        parse_color(&["default.anchorvisited"]),
        Ok(ColorSpec::DefaultAnchorVisited)
    );
}

/// 語彙も小文字の完全一致のみ。
#[test]
fn restore_target_words_are_lowercase_only() {
    assert_eq!(reason(&["Default"]), REASON_UNKNOWN_TOKEN);
    assert_eq!(reason(&["DISABLE"]), REASON_UNKNOWN_TOKEN);
    assert_eq!(reason(&["default.Cursor"]), REASON_UNKNOWN_TOKEN);
    // 語彙に無い `default.*` も失敗（黙って `default` に落とさない）。
    assert_eq!(reason(&["default.nosuch"]), REASON_UNKNOWN_TOKEN);
}

// ---------------------------------------------------------------- §6 無効表示の混色

/// 黒文字 × 白背景の混色は中間の灰になる（`(255 + 0 * 2) / 3 = 85`）。
#[test]
fn mix_disabled_black_text_on_white_background_is_mid_gray() {
    assert_eq!(mix_disabled((0, 0, 0), (255, 255, 255)), (85, 85, 85));
}

/// 成分ごとに独立した 1 式（成分の取り違え・使い回しを赤にする）。
#[test]
fn mix_disabled_is_per_component() {
    // (0 + 30*2)/3 = 20 / (150 + 60*2)/3 = 90 / (255 + 90*2)/3 = 145
    assert_eq!(mix_disabled((30, 60, 90), (0, 150, 255)), (20, 90, 145));
}

/// 文字色と背景が同じなら色は変わらない（薄める先が無い端点）。
#[test]
fn mix_disabled_with_equal_colors_is_identity() {
    assert_eq!(mix_disabled((0, 0, 0), (0, 0, 0)), (0, 0, 0));
    assert_eq!(
        mix_disabled((255, 255, 255), (255, 255, 255)),
        (255, 255, 255)
    );
    assert_eq!(mix_disabled((12, 34, 56), (12, 34, 56)), (12, 34, 56));
}

/// 混色は文字色の側に 2 の重みが乗る（引数の順序を入れ替えた誤りを赤にする）。
#[test]
fn mix_disabled_weights_the_text_color_twice() {
    let text_heavy = mix_disabled((0, 0, 0), (255, 255, 255));
    let background_heavy = mix_disabled((255, 255, 255), (0, 0, 0));
    assert_eq!(text_heavy, (85, 85, 85));
    assert_eq!(background_heavy, (170, 170, 170));
    assert_ne!(text_heavy, background_heavy, "引数の順序が効いていない");
}

/// 整数除算で切り捨てる（浮動小数の丸めに変えた実装を赤にする）。
#[test]
fn mix_disabled_truncates_by_integer_division() {
    // (1 + 1*2)/3 = 1 ちょうど / (2 + 1*2)/3 = 4/3 → 1 / (0 + 1*2)/3 = 2/3 → 0
    assert_eq!(mix_disabled((1, 1, 1), (1, 2, 0)), (1, 1, 0));
}

// ---------------------------------------------------------------- §7 較正

/// 較正: 百分率を 0〜255 へ写さず素通しする誤り。
#[test]
fn calibration_percent_must_not_pass_through_raw() {
    assert_ne!(
        parse_color(&["50%", "0%", "100%"]),
        Ok(ColorSpec::Rgb(50, 0, 100)),
        "百分率を素通ししている（0〜255 への写像が無い）"
    );
    assert_eq!(
        parse_color(&["50%", "0%", "100%"]),
        Ok(ColorSpec::Rgb(128, 0, 255))
    );
}

/// 較正: 16 進 3 桁を 2 倍にしない誤り（各桁をそのまま下位 4 ビットとして読む）。
#[test]
fn calibration_hex3_must_not_be_read_as_low_nibbles() {
    assert_ne!(
        parse_color(&["#f0a"]),
        Ok(ColorSpec::Rgb(0x0f, 0x00, 0x0a)),
        "16 進 3 桁を 2 倍していない"
    );
    assert_eq!(parse_color(&["#f0a"]), Ok(ColorSpec::Rgb(0xff, 0x00, 0xaa)));
}

/// 較正: 大文字の色名を小文字化して受けてしまう誤り（正典は「全て小文字」）。
#[test]
fn calibration_uppercase_name_must_not_be_folded() {
    assert!(
        parse_color(&["Red"]).is_err(),
        "大文字の色名を小文字へ畳んで受けている"
    );
}

/// 較正: 3 成分を成分ごとに独立解釈し、10 進と百分率の混在を黙って受けてしまう誤り
/// （正典は「3 成分とも 10 進」か「3 成分とも百分率」しか定めていない）。
///
/// 成分ごとに独立して読む実装では `["100","50%","200"]` が `Rgb(100,128,200)` として通る。
#[test]
fn calibration_components_must_not_be_read_independently() {
    assert_ne!(
        parse_color(&["100", "50%", "200"]),
        Ok(ColorSpec::Rgb(100, 128, 200)),
        "3 成分を成分ごとに独立解釈して 10 進と百分率の混在を受けている"
    );
    assert_ne!(
        parse_color(&["50%", "100", "20%"]),
        Ok(ColorSpec::Rgb(128, 100, 51)),
        "3 成分を成分ごとに独立解釈して 10 進と百分率の混在を受けている（逆順）"
    );
    assert!(parse_color(&["100", "50%", "200"]).is_err());
    assert!(parse_color(&["50%", "100", "20%"]).is_err());
}

/// 較正: 先頭の `+` を数の一部として黙って吸収してしまう誤り（`u64` の解析は `+` を受ける）。
#[test]
fn calibration_leading_plus_must_not_be_absorbed() {
    assert_ne!(
        parse_color(&["+5", "0", "0"]),
        Ok(ColorSpec::Rgb(5, 0, 0)),
        "先頭の `+` を黙って吸収している（`-1` は落ちるのに `+1` は通る非対称）"
    );
    assert!(parse_color(&["+5", "0", "0"]).is_err());
}

/// 較正: 混色を「背景 + 文字色 × 2」でなく単純平均にした誤り。
#[test]
fn calibration_mix_must_not_be_a_plain_average() {
    assert_ne!(
        mix_disabled((0, 0, 0), (255, 255, 255)),
        (127, 127, 127),
        "混色が単純平均になっている（文字色の重み 2 が無い）"
    );
}

// ---------------------------------------------------------------- §8 選択肢マーカーの値

/// どの語がどの色を引いたかを区別できる一式。
const WORDS: ColorWords = ColorWords {
    default: (1, 1, 1),
    disable: (2, 2, 2),
    cursor: CursorText {
        selected: (3, 3, 3),
        not_selected: (4, 4, 4),
    },
};

/// 全項目が書かれた状態（誤りと消去が、狙った項目のほかを動かさないことを見るため）。
const FILLED: MarkerOverride = MarkerOverride {
    shape: Some(MarkerShape::Square),
    brush: Some((10, 0, 0)),
    font: Some((20, 0, 0)),
    pen: Some((30, 0, 0)),
    method: Some(MarkerMethod::Black),
};

/// 12 個のキーと、その項目が選択中の側か。
const MARKER_KEYS: [(&str, bool, MarkerItem); 12] = [
    ("cursorstyle", true, MarkerItem::Shape),
    ("cursorcolor", true, MarkerItem::Brush),
    ("cursorbrushcolor", true, MarkerItem::Brush),
    ("cursorfontcolor", true, MarkerItem::Font),
    ("cursorpencolor", true, MarkerItem::Pen),
    ("cursormethod", true, MarkerItem::Method),
    ("cursornotselectstyle", false, MarkerItem::Shape),
    ("cursornotselectcolor", false, MarkerItem::Brush),
    ("cursornotselectbrushcolor", false, MarkerItem::Brush),
    ("cursornotselectfontcolor", false, MarkerItem::Font),
    ("cursornotselectpencolor", false, MarkerItem::Pen),
    ("cursornotselectmethod", false, MarkerItem::Method),
];

/// `base` の 1 項目だけを、値（`underline`・`white`・色 9,9,9）か空へ替えた期待値。
fn with_item(mut base: MarkerOverride, item: MarkerItem, written: bool) -> MarkerOverride {
    let color = written.then_some((9, 9, 9));
    match item {
        MarkerItem::Shape => base.shape = written.then_some(MarkerShape::Underline),
        MarkerItem::Brush => base.brush = color,
        MarkerItem::Font => base.font = color,
        MarkerItem::Pen => base.pen = color,
        MarkerItem::Method => base.method = written.then_some(MarkerMethod::White),
    }
    base
}

/// 形状は 4 語だけを小文字の完全一致で読む。
#[test]
fn marker_shape_words() {
    for (word, shape, rect, underline) in [
        ("square", MarkerShape::Square, true, false),
        ("underline", MarkerShape::Underline, false, true),
        ("square+underline", MarkerShape::SquareUnderline, true, true),
        ("none", MarkerShape::None, false, false),
    ] {
        assert_eq!(MarkerShape::parse(word), Some(shape), "{word}");
        assert_eq!(shape.has_rect(), rect, "{word} の矩形");
        assert_eq!(shape.has_underline(), underline, "{word} の下線");
    }
    for word in ["", "Square", "underline+square", "default"] {
        assert_eq!(MarkerShape::parse(word), None, "{word:?}");
    }
}

/// 描画方法 17 個それぞれの塗る色と、縮退の記録の有無。
#[test]
fn marker_method_names() {
    let brush = (10, 100, 255);
    let same = Some(brush);
    for (name, fill, fallback) in [
        ("none", same, false),
        ("copypen", same, false),
        ("black", Some((0, 0, 0)), false),
        ("white", Some((255, 255, 255)), false),
        ("notcopypen", Some((245, 155, 0)), false),
        ("nop", None, false),
        ("notmergepen", same, true),
        ("masknotpen", same, true),
        ("maskpennot", same, true),
        ("not", same, true),
        ("xorpen", same, true),
        ("notmaskpen", same, true),
        ("maskpen", same, true),
        ("notxorpen", same, true),
        ("mergenotpen", same, true),
        ("mergepennot", same, true),
        ("mergepen", same, true),
    ] {
        let method = MarkerMethod::parse(name).unwrap_or_else(|| panic!("{name} が読めない"));
        assert_eq!(method.fill(brush), fill, "{name} の塗る色");
        let mut over = MarkerOverride::default();
        let set = if fallback {
            MarkerSet::MethodFallback
        } else {
            MarkerSet::Done
        };
        assert_eq!(
            over.set(MarkerItem::Method, &[name], &WORDS),
            Ok(set),
            "{name} の記録"
        );
        assert_eq!(over.method, Some(method), "{name}");
    }
    for name in ["", "Black", "COPYPEN", "default", "xor"] {
        assert_eq!(MarkerMethod::parse(name), None, "{name:?}");
    }
}

/// 12 個のキーは自分の状態の自分の項目だけを書き、`default` はそこだけを消す。
#[test]
fn marker_keys_write_and_clear_only_their_item() {
    let filled = ChoiceMarkerOverride {
        selected: FILLED,
        not_selected: FILLED,
    };
    for (key, selected, item) in MARKER_KEYS {
        let value: &[&str] = match item {
            MarkerItem::Shape => &["underline"],
            MarkerItem::Method => &["white"],
            _ => &["9", "9", "9"],
        };
        for (values, written) in [(value, true), (&["default"][..], false)] {
            let mut over = filled;
            assert_eq!(
                over.apply(key, values, &WORDS),
                Some(Ok(MarkerSet::Done)),
                "{key},{values:?}"
            );
            let changed = with_item(FILLED, item, written);
            let expected = if selected {
                ChoiceMarkerOverride {
                    selected: changed,
                    ..filled
                }
            } else {
                ChoiceMarkerOverride {
                    not_selected: changed,
                    ..filled
                }
            };
            assert_eq!(over, expected, "{key},{values:?}");
        }
    }
}

/// 塗りの色の 2 つのキーは同じ項目で、後に書いた方が残る。
#[test]
fn marker_brush_aliases_share_one_item() {
    for (first, second) in [
        ("cursorcolor", "cursorbrushcolor"),
        ("cursorbrushcolor", "cursorcolor"),
    ] {
        let mut over = ChoiceMarkerOverride::default();
        over.apply(first, &["red"], &WORDS);
        over.apply(second, &["blue"], &WORDS);
        assert_eq!(over.selected.brush, Some((0, 0, 255)), "{first}→{second}");
    }
}

/// 12 個のほかのキーは受けず、何も変えない。
#[test]
fn marker_rejects_other_keys() {
    for key in [
        "",
        "color",
        "cursor",
        "cursornotselect",
        "cursorshadowcolor",
        "Cursorstyle",
        "anchorstyle",
    ] {
        let mut over = ChoiceMarkerOverride::default();
        assert_eq!(over.apply(key, &["none"], &WORDS), None, "{key:?}");
        assert_eq!(over, ChoiceMarkerOverride::default(), "{key:?}");
    }
}

/// 色は `\f[color,…]` と同じ書き方で読み、語は読んだ時の色に決める。
#[test]
fn marker_colors_read_every_notation_and_resolve_words() {
    let anchor = MarkerSet::AnchorColorAsDefault;
    for item in [MarkerItem::Brush, MarkerItem::Font, MarkerItem::Pen] {
        let cases: &[(&[&str], Rgb, MarkerSet)] = &[
            (&["7", "8", "9"], (7, 8, 9), MarkerSet::Done),
            (&["100%", "0%", "50%"], (255, 0, 128), MarkerSet::Done),
            (&["#f0a"], (255, 0, 170), MarkerSet::Done),
            (&["red"], (255, 0, 0), MarkerSet::Done),
            (&["disable"], WORDS.disable, MarkerSet::Done),
            (&["default.anchor"], WORDS.default, anchor),
            (&["default.anchornotselect"], WORDS.default, anchor),
            (&["default.anchorvisited"], WORDS.default, anchor),
        ];
        for (values, color, set) in cases {
            let mut over = MarkerOverride::default();
            assert_eq!(
                over.set(item, values, &WORDS),
                Ok(*set),
                "{item:?} {values:?}"
            );
            let got = match item {
                MarkerItem::Brush => over.brush,
                MarkerItem::Font => over.font,
                _ => over.pen,
            };
            assert_eq!(got, Some(*color), "{item:?} {values:?}");
        }
    }
}

/// 選択肢の色の語は、文字の色では引け、塗りと線では拒む。
#[test]
fn marker_text_color_words_are_for_the_font_only() {
    for (word, color) in [
        ("default.plain", WORDS.default),
        ("default.cursor", WORDS.cursor.selected),
        ("default.cursornotselect", WORDS.cursor.not_selected),
    ] {
        let mut over = FILLED;
        assert_eq!(
            over.set(MarkerItem::Font, &[word], &WORDS),
            Ok(MarkerSet::Done),
            "{word}"
        );
        assert_eq!(over.font, Some(color), "{word}");
        for item in [MarkerItem::Brush, MarkerItem::Pen] {
            let mut over = FILLED;
            assert_eq!(
                over.set(item, &[word], &WORDS),
                Err(REASON_TEXT_COLOR_WORD),
                "{item:?} {word}"
            );
            assert_eq!(over, FILLED, "{item:?} {word}");
        }
    }
}

/// 値が無い・多い・読めないときは理由を返し、書いてあった値を保つ。
#[test]
fn marker_bad_values_change_nothing() {
    for (key, _, item) in MARKER_KEYS {
        let cases: &[(&[&str], &str)] = match item {
            MarkerItem::Shape => &[
                (&[], REASON_VALUE_COUNT),
                (&["square", "none"], REASON_VALUE_COUNT),
                (&["default", "default"], REASON_VALUE_COUNT),
                (&["Square"], REASON_UNKNOWN_SHAPE),
                (&["disable"], REASON_UNKNOWN_SHAPE),
            ],
            MarkerItem::Method => &[
                (&[], REASON_VALUE_COUNT),
                (&["nop", "nop"], REASON_VALUE_COUNT),
                (&["default", "default"], REASON_VALUE_COUNT),
                (&["Nop"], REASON_UNKNOWN_METHOD),
                (&["disable"], REASON_UNKNOWN_METHOD),
            ],
            _ => &[
                (&[], REASON_COMPONENT_COUNT),
                (&["1", "2"], REASON_COMPONENT_COUNT),
                (&["1", "2", "3", "4"], REASON_COMPONENT_COUNT),
                (&["256", "0", "0"], REASON_OUT_OF_RANGE),
                (&["Red"], REASON_UNKNOWN_TOKEN),
            ],
        };
        for (values, reason) in cases {
            let filled = ChoiceMarkerOverride {
                selected: FILLED,
                not_selected: FILLED,
            };
            let mut over = filled;
            assert_eq!(
                over.apply(key, values, &WORDS),
                Some(Err(*reason)),
                "{key},{values:?}"
            );
            assert_eq!(over, filled, "{key},{values:?}");
        }
    }
}

const RED: Rgb = (255, 0, 0);
const BLACK: Rgb = (0, 0, 0);
const BRUSH: Rgb = (10, 20, 30);
const FONT: Rgb = (40, 50, 60);
const PEN: Rgb = (70, 80, 90);
/// 選択中の塗りの色が書かれていないときの色。
const OLIVE: Rgb = (127, 127, 0);
/// 普通の文字の色と、その補色。
const PLAIN: Rgb = (1, 2, 3);
const COMPLEMENT: Rgb = (254, 253, 252);

/// 全項目が書かれた定義。
const WRITTEN: MarkerDef = MarkerDef {
    shape: MarkerShape::SquareUnderline,
    brush: BRUSH,
    font: MarkerFont::Fixed(FONT),
    pen: PEN,
    method: MarkerMethod::Plain,
};

/// 選択中の指定が 1 つも無い定義（反転の印）。
const INVERTING: MarkerDef = MarkerDef {
    shape: MarkerShape::Square,
    brush: PLAIN,
    font: MarkerFont::OnFill(COMPLEMENT),
    pen: PLAIN,
    method: MarkerMethod::Plain,
};

/// 選択中の `square` だけが書かれた定義。
const SQUARE_ONLY: MarkerDef = MarkerDef {
    shape: MarkerShape::Square,
    brush: OLIVE,
    font: MarkerFont::Original,
    pen: OLIVE,
    method: MarkerMethod::Plain,
};

/// 塗り・枠・下線・文字の順に並べた描く結果。
fn painted(colors: [Option<Rgb>; 4]) -> ChoicePaint {
    let [fill, frame, underline, text] = colors;
    ChoicePaint {
        fill,
        frame,
        underline: underline.map(MarkerPen::Fixed),
        text,
    }
}

/// 10 項目それぞれで、定義の有無のどちらでも、上書きがその項目を替え、`default` が定義へ戻す。
#[test]
fn marker_paint_overlays_each_item_and_default_reverts() {
    let (brush, font, pen, red) = (Some(BRUSH), Some(FONT), Some(PEN), Some(RED));
    let full = (WRITTEN, [brush, pen, pen, font]);
    let mut no_font = WRITTEN;
    no_font.font = MarkerFont::Original;
    let mut inverted = WRITTEN;
    inverted.method = MarkerMethod::Inverted;
    let inverted = (inverted, [Some((245, 235, 225)), pen, pen, font]);
    // 書かれていない形状・塗りの色・線の色は、状態ごとに違う。
    let square = (MarkerShape::Square, [brush, pen, None, font]);
    let nothing = (MarkerShape::None, [None, None, None, font]);
    for (prefix, (shape, bare), fill, line) in [
        ("cursor", square, OLIVE, FONT),
        ("cursornotselect", nothing, PLAIN, PLAIN),
    ] {
        let no_shape = MarkerDef { shape, ..WRITTEN };
        let mut no_brush = WRITTEN;
        no_brush.brush = fill;
        let mut no_pen = WRITTEN;
        no_pen.pen = line;
        let (fill, line) = (Some(fill), Some(line));
        // キーの残り・値・書かれた定義と結果・書かれていない定義と結果・上書きの後の結果。
        let rows = [
            (
                "style",
                "underline",
                full,
                (no_shape, bare),
                [None, None, pen, font],
            ),
            (
                "brushcolor",
                "red",
                full,
                (no_brush, [fill, pen, pen, font]),
                [red, pen, pen, font],
            ),
            (
                "fontcolor",
                "red",
                full,
                (no_font, [brush, pen, pen, None]),
                [brush, pen, pen, red],
            ),
            (
                "pencolor",
                "red",
                full,
                (no_pen, [brush, line, line, font]),
                [brush, red, red, font],
            ),
            (
                "method",
                "black",
                inverted,
                full,
                [Some(BLACK), pen, pen, font],
            ),
        ];
        for (suffix, value, written, unwritten, after) in rows {
            let key = format!("{prefix}{suffix}");
            for (def, before) in [written, unwritten] {
                let mut over = ChoiceMarkerOverride::default();
                assert_eq!(def.paint(&over.selected), painted(before), "{key} {def:?}");
                for (value, expected) in [(value, after), ("default", before)] {
                    let set = over.apply(&key, &[value], &WORDS);
                    assert_eq!(set, Some(Ok(MarkerSet::Done)), "{key},{value}");
                    let (own, other) = match prefix {
                        "cursor" => (over.selected, over.not_selected),
                        _ => (over.not_selected, over.selected),
                    };
                    assert_eq!(def.paint(&own), painted(expected), "{key},{value} {def:?}");
                    assert_eq!(def.paint(&other), painted(before), "{key},{value} 別の状態");
                }
            }
        }
    }
}

/// 項目どうしの関わり: 枠の有無・塗らない印の文字の色・上書きに引きずられない線の色。
#[test]
fn marker_paint_combines_items() {
    let (brush, font, pen, red) = (Some(BRUSH), Some(FONT), Some(PEN), Some(RED));
    let (olive, plain, flipped) = (Some(OLIVE), Some(PLAIN), Some(COMPLEMENT));
    let black = Some(BLACK);
    let with_shape = |shape| MarkerDef { shape, ..WRITTEN };
    let mut bare = SQUARE_ONLY;
    bare.shape = MarkerShape::None;
    let mut idle_square = SQUARE_ONLY;
    (idle_square.brush, idle_square.pen) = (PLAIN, PLAIN);
    // 線の色が書かれておらず、文字の色の値で埋めた定義。
    let mut pen_from_font = WRITTEN;
    pen_from_font.pen = FONT;
    type Case<'a> = (MarkerDef, &'a [&'a str], [Option<Rgb>; 4]);
    let cases: &[Case] = &[
        // 反転の印は、塗るときだけ文字に色が付く。
        (INVERTING, &[], [plain, None, None, flipped]),
        (INVERTING, &["style,underline"], [None, None, plain, None]),
        (INVERTING, &["style,none"], [None; 4]),
        (INVERTING, &["method,nop"], [None, plain, None, None]),
        (INVERTING, &["brushcolor,red"], [red, plain, None, flipped]),
        (
            INVERTING,
            &["style,none", "fontcolor,red"],
            [None, None, None, red],
        ),
        // 反転の印に notcopypen を重ねると塗りと文字が同じ色になり、文字の色の指定で見えるようになる。
        (
            INVERTING,
            &["method,notcopypen"],
            [flipped, plain, None, flipped],
        ),
        (
            INVERTING,
            &["method,notcopypen", "fontcolor,red"],
            [flipped, plain, None, red],
        ),
        // 書かれていない線の色は、上書きした塗りや文字の色に従わない。
        (SQUARE_ONLY, &[], [olive, None, None, None]),
        (SQUARE_ONLY, &["brushcolor,red"], [red, olive, None, None]),
        (SQUARE_ONLY, &["fontcolor,red"], [olive, None, None, red]),
        (pen_from_font, &["fontcolor,red"], [brush, font, font, red]),
        (idle_square, &[], [plain, None, None, None]),
        // 形状が無しでも文字の色は効く。
        (bare, &[], [None; 4]),
        (
            with_shape(MarkerShape::None),
            &["method,black"],
            [None, None, None, font],
        ),
        // 描画方法は矩形の中だけに効く。
        (
            with_shape(MarkerShape::Underline),
            &["method,black"],
            [None, None, pen, font],
        ),
        (WRITTEN, &["method,nop"], [None, pen, pen, font]),
        // 枠は、塗りの指定でなく、塗った色と比べて決める。
        (
            WRITTEN,
            &["pencolor,red", "brushcolor,red"],
            [red, None, red, font],
        ),
        (
            WRITTEN,
            &["method,black", "pencolor,black"],
            [black, None, black, font],
        ),
        (INVERTING, &["method,black"], [black, plain, None, flipped]),
    ];
    for (def, tags, expected) in cases {
        let mut over = ChoiceMarkerOverride::default();
        for (suffix, value) in tags.iter().filter_map(|tag| tag.split_once(',')) {
            let set = over.apply(&format!("cursor{suffix}"), &[value], &WORDS);
            assert_eq!(set, Some(Ok(MarkerSet::Done)), "{suffix},{value}");
        }
        assert_eq!(
            def.paint(&over.selected),
            painted(*expected),
            "{tags:?} {def:?}"
        );
    }
}

/// 定義の文字の色は、元の色のままの印でだけ普通の文字の色になる。
#[test]
fn marker_definition_text_color() {
    for (def, expected) in [
        (WRITTEN, FONT),
        (INVERTING, COMPLEMENT),
        (SQUARE_ONLY, PLAIN),
    ] {
        assert_eq!(def.text_or(PLAIN), expected, "{def:?}");
    }
}
