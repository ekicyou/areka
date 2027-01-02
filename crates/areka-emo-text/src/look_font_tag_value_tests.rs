//! `\f` の値の状態機械（[`super::apply_font_tag`]）のうち、**値を持つ 3 キー**
//! （`height`・`color`・`name`）の決定論テスト。
//!
//! 真偽 5 キー・上下付き・一括の戻し・所有外キーは兄弟の `look_font_tag_tests.rs`、
//! 見た目の値・2 層・装飾の表は `look_tests.rs` にある。本ファイルを分けたのは
//! 1 ファイル 1,000 行の見張り（`crates/log-capture-kit/tests/file_length_guard_test.rs`）の
//! 射程に入らないようにするため。
//!
//! **狙った 1 項目だけが動くこと**を毎回見る——[`expect_only`] は「出発点に 1 項目だけ手を
//! 入れた見た目」と丸ごと比べるので、`\f[height,15]` が色まで動かせば赤になる。
//!
//! **母数を先に固定する**——書式の表・語彙の表・スタイルシートの語の表は、いずれも件数を
//! 断言してから回す（表が痩せても緑にならないようにする）。

use super::*;
use crate::color::{
    MarkerMethod, MarkerOverride, MarkerShape, REASON_COMPONENT_COUNT, REASON_MIXED_NOTATION,
    REASON_NOT_A_NUMBER, REASON_OUT_OF_RANGE, REASON_TEXT_COLOR_WORD, REASON_UNKNOWN_METHOD,
    REASON_UNKNOWN_SHAPE, REASON_UNKNOWN_TOKEN,
};

/// 大きさ・色・フォント名が既定層・無効表示層・選択肢とアンカーの文字色で**すべて違う** 2 層＋5 色。
///
/// [`LookLayers::from_balloon`] は無効表示層を既定層から複製する（色だけ混色）ので、
/// 「大きさとフォント名の `disable` が既定へ行ってしまう」取り違えを見られない。
/// ここでは引き先がすべて別の値になるよう直に組む。
fn value_layers() -> LookLayers {
    LookLayers {
        default: TextLook {
            name: vec!["Meiryo".to_owned(), "Arial".to_owned()].into(),
            height: 20.0,
            color: (10, 20, 30),
            ..TextLook::ukadoc_default()
        },
        disable: TextLook {
            name: vec!["Yu Gothic".to_owned()].into(),
            height: 14.0,
            color: (140, 145, 150),
            ..TextLook::ukadoc_default()
        },
        cursor_text: CursorText {
            selected: (7, 8, 9),
            not_selected: (9, 8, 7),
        },
        anchor_text: AnchorText {
            selected: (11, 12, 13),
            not_selected: (14, 15, 16),
            visited: (17, 18, 19),
        },
    }
}

/// 出発点——3 つの値のいずれも 2 層とは違い、装飾も一部が立っている見た目。
///
/// 装飾を立てておくのは「値のキーの腕が見た目を丸ごと置き換えていないか」を見るため。
fn styled() -> TextLook {
    TextLook {
        name: vec!["Consolas".to_owned()].into(),
        height: 33.0,
        color: (1, 2, 3),
        bold: true,
        italic: false,
        underline: true,
        strike: false,
        outline: true,
        script: Script::Sub,
        marker: MarkerOverrides::default(),
    }
}

/// [`styled`] を出発点に 1 件適用し、（適用後の見た目, 結果）を返す。
fn apply(args: &[&str]) -> (TextLook, Result<Option<Note>, FontTagIssue>) {
    let mut look = styled();
    let result = apply_font_tag(&mut look, &value_layers(), args);
    (look, result)
}

/// 受理され、かつ `patch` が触れた 1 項目**だけ**が動いたことを見る（印を返す）。
#[track_caller]
fn expect_only(args: &[&str], patch: impl FnOnce(&mut TextLook)) -> Option<Note> {
    let (look, result) = apply(args);
    let note = result.unwrap_or_else(|issue| panic!("{args:?} が拒まれた: {issue:?}"));
    let mut expected = styled();
    patch(&mut expected);
    assert_eq!(look, expected, "{args:?} が狙った 1 項目以外も変えている");
    note
}

/// 拒まれ、見た目が 1 項目も動かず、記録の材料（キー・値・理由）が揃っていることを見る。
#[track_caller]
fn expect_refused(args: &[&str], reason: &str) {
    let (look, result) = apply(args);
    let issue = result.expect_err(&format!("{args:?} は拒まれるべき"));
    assert_eq!(look, styled(), "{args:?} は拒まれたのに見た目を変えている");
    assert_eq!(issue.reason, reason, "{args:?} の理由");
    assert_eq!(issue.key, args[0], "{args:?} の記録のキー");
    assert_eq!(issue.value, args[1..].join(","), "{args:?} の記録の値");
}

// ---------------------------------------------------------------- 大きさ（height）

/// 値を持つ 3 キーは**受理される**（未実装の仮置きが残っていればここが最初に赤くなる）。
#[test]
fn the_three_keys_that_carry_a_value_are_interpreted() {
    for args in [
        vec!["height", "15"],
        vec!["color", "red"],
        vec!["name", "Meiryo"],
    ] {
        let (_, result) = apply(&args);
        assert!(result.is_ok(), "{args:?} が拒まれている: {result:?}");
    }
}

/// スタイルシートの大きさキーワードは CSS の絶対 7 語＋相対 2 語——母数を先に固定する。
/// 語が増減したらこのテストが先に赤くなる。
#[test]
fn the_stylesheet_size_keywords_are_the_nine_css_words() {
    assert_eq!(
        STYLESHEET_SIZES.map(|(word, _)| word).to_vec(),
        vec![
            "xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large", "larger",
            "smaller",
        ]
    );
}

/// `\f[height,N]` は em の大きさを `N` image px にする。
#[test]
fn an_absolute_height_sets_the_em_size_in_image_px() {
    let cases = [("15", 15.0_f32), ("8", 8.0), ("1", 1.0), ("12.5", 12.5)];
    assert_eq!(cases.len(), 4);
    for (value, want) in cases {
        let note = expect_only(&["height", value], |look| look.height = want);
        assert_eq!(note, None, "{value} は記録を要さない");
    }
}

/// `\f[height,+N]`／`-N` は**そのとき効いている大きさ**に加減し、重ねて効く。
///
/// 出発点 33 → `+3` → 36 → `+3` → 39 → `-9` → 30。道中を毎回断言する——最後だけを見ると
/// 「2 度目の `+3` を無視する」形まで緑で通る。
#[test]
fn a_signed_height_stacks_on_the_size_in_effect() {
    let layers = value_layers();
    let mut look = styled();
    let steps = [("+3", 36.0_f32), ("+3", 39.0), ("-9", 30.0)];
    assert_eq!(steps.len(), 3);
    for (value, want) in steps {
        apply_font_tag(&mut look, &layers, &["height", value])
            .unwrap_or_else(|issue| panic!("\\f[height,{value}] が拒まれた: {issue:?}"));
        assert_eq!(look.height, want, "\\f[height,{value}] の後の大きさ");
    }
}

/// `\f[height,N%]` は**既定の見た目の大きさ**（ここでは 20）を基準にする。
#[test]
fn a_percent_height_is_measured_against_the_default_size() {
    let cases = [("200%", 40.0_f32), ("50%", 10.0), ("100%", 20.0)];
    assert_eq!(cases.len(), 3);
    for (value, want) in cases {
        let note = expect_only(&["height", value], |look| look.height = want);
        assert_eq!(note, None, "{value} は記録を要さない");
    }
}

/// `\f[height,default]`／`disable` は大きさ**だけ**を当該層の値へ。
#[test]
fn height_default_and_disable_take_the_layer_size() {
    let layers = value_layers();
    assert_ne!(
        layers.default.height, layers.disable.height,
        "2 層の大きさが同じでは行き先の取り違えを見られない"
    );
    for (word, want) in [
        ("default", layers.default.height),
        ("disable", layers.disable.height),
    ] {
        let note = expect_only(&["height", word], |look| look.height = want);
        assert_eq!(note, None, "{word} は記録を要さない");
    }
}

/// 結果が 0 以下になる大きさは値を変えず理由を返す。
#[test]
fn a_zero_or_negative_height_leaves_the_size_alone() {
    for value in ["0", "0.0", "0%"] {
        expect_refused(&["height", value], REASON_HEIGHT_NOT_POSITIVE);
    }
}

/// 相対指定で 0 以下へ落ちる場合も値を変えず理由を返す。
/// 出発点は 33 なので、`-33` はちょうど 0、`-40` は負。
#[test]
fn a_relative_height_that_falls_to_zero_or_below_leaves_the_size_alone() {
    assert_eq!(styled().height, 33.0, "出発点が変わったら下の値も直すこと");
    for value in ["-33", "-40"] {
        expect_refused(&["height", value], REASON_HEIGHT_NOT_POSITIVE);
    }
}

/// 非有限（無限大・非数）の大きさも値を変えず理由を返す。
#[test]
fn a_non_finite_height_leaves_the_size_alone() {
    for value in ["inf", "-inf", "NaN", "1e40"] {
        expect_refused(&["height", value], REASON_HEIGHT_NOT_POSITIVE);
    }
}

/// 数値・相対・百分率・6 語・スタイルシートの語のいずれとしても読めない値は、
/// 値を変えず理由を返す。語は**小文字の完全一致のみ**なので
/// `Default`・`X-Large` は読めない値である。
#[test]
fn a_height_value_that_cannot_be_read_leaves_the_size_alone() {
    for value in [
        "abc",
        "15px",
        "1.2.3",
        "",
        "+",
        "%",
        "Default",
        "X-Large",
        "Large",
        "xxx-large",
        "12pt",
    ] {
        expect_refused(&["height", value], REASON_BAD_HEIGHT);
    }
}

/// 大きさの値はちょうど 1 つ——値なしと 2 つ以上はどちらも大きさを変えない。
#[test]
fn a_height_needs_exactly_one_value() {
    expect_refused(&["height"], REASON_VALUE_COUNT);
    expect_refused(&["height", "15", "20"], REASON_VALUE_COUNT);
}

/// スタイルシートの 9 語は大きさだけを変える（既定 20・今の大きさ 33）。
#[test]
fn a_stylesheet_size_keyword_changes_only_the_size() {
    let cases = [
        ("xx-small", 12.0_f32),
        ("x-small", 15.0),
        ("small", 17.777779),
        ("medium", 20.0),
        ("large", 24.0),
        ("x-large", 30.0),
        ("xx-large", 40.0),
        ("larger", 39.6),
        ("smaller", 27.5),
    ];
    assert_eq!(cases.len(), 9);
    for (value, want) in cases {
        let note = expect_only(&["height", value], |look| look.height = want);
        assert_eq!(note, None, "{value} は記録を要さない");
    }
}

/// `larger`／`smaller` は今の大きさに重ねて効き、絶対の 7 語は重ならない。
#[test]
fn relative_size_keywords_stack_and_absolute_ones_do_not() {
    let layers = value_layers();
    let mut look = styled();
    let steps = [
        ("20", 20.0_f32),
        ("larger", 24.0),
        ("larger", 28.8),
        ("smaller", 24.0),
        ("smaller", 20.0),
        ("x-large", 30.0),
        ("large", 24.0),
        ("10", 10.0),
        ("larger", 12.0),
        ("+10", 22.0),
        ("smaller", 18.333334),
        ("50%", 10.0),
        ("larger", 12.0),
        ("xx-large", 40.0),
        ("smaller", 33.333332),
    ];
    for (value, want) in steps {
        apply_font_tag(&mut look, &layers, &["height", value])
            .unwrap_or_else(|issue| panic!("\\f[height,{value}] が拒まれた: {issue:?}"));
        assert_eq!(look.height, want, "\\f[height,{value}] の後の大きさ");
    }
}

/// 絶対の 7 語は、`\f[disable]` の後でも既定の大きさが基準。
#[test]
fn absolute_size_keywords_are_measured_against_the_default_size_while_disabled() {
    let layers = value_layers();
    for (value, want) in [("large", 24.0_f32), ("medium", 20.0)] {
        let mut look = styled();
        apply_font_tag(&mut look, &layers, &["disable"]).expect("disable は受理される");
        assert_eq!(look.height, 14.0);
        apply_font_tag(&mut look, &layers, &["height", value]).expect("語は受理される");
        assert_eq!(look.height, want, "{value}");
    }
}

/// `larger` の結果が有限の値にならなければ大きさを変えない。
#[test]
fn larger_that_overflows_leaves_the_size_alone() {
    let mut look = styled();
    look.height = 3e38;
    let issue = apply_font_tag(&mut look, &value_layers(), &["height", "larger"])
        .expect_err("有限でない大きさは拒まれる");
    assert_eq!(issue.reason, REASON_HEIGHT_NOT_POSITIVE);
    assert_eq!(look.height, 3e38);
}

/// `large` は `120%` とビットまで同じ大きさになる。
#[test]
fn large_equals_120_percent_bit_for_bit() {
    let mut layers = value_layers();
    layers.default.height = 12.0;
    for value in ["large", "120%"] {
        let mut look = styled();
        apply_font_tag(&mut look, &layers, &["height", value]).expect("受理される");
        assert_eq!(look.height, 14.4, "{value}");
    }
}

// ------------------------------------------------------------------- 色（color）

/// 書式の解析は `color::parse_color` の担当だが、`\f[color]` の腕がそれを通していることは
/// ここで見る（各書式が実際の色になる）。
#[test]
fn a_color_resolves_each_written_format() {
    let cases: [(&[&str], (u8, u8, u8)); 5] = [
        (&["red"], (255, 0, 0)),
        (&["100", "150", "200"], (100, 150, 200)),
        (&["#f0a"], (255, 0, 170)),
        (&["#1e90ff"], (0x1e, 0x90, 0xff)),
        (&["0%", "50%", "100%"], (0, 128, 255)),
    ];
    assert_eq!(cases.len(), 5);
    for (values, want) in cases {
        let mut args = vec!["color"];
        args.extend_from_slice(values);
        let note = expect_only(&args, |look| look.color = want);
        assert_eq!(note, None, "{values:?} は記録を要さない");
    }
}

/// 戻し先の語彙は 2 層＋選択肢とアンカーの文字色のどれを引くかまで固定する。
#[test]
fn a_color_vocabulary_resolves_to_the_right_layer() {
    let layers = value_layers();
    let cases = [
        ("default", layers.default.color),
        ("default.plain", layers.default.color),
        ("disable", layers.disable.color),
        ("default.cursor", layers.cursor_text.selected),
        ("default.cursornotselect", layers.cursor_text.not_selected),
        ("default.anchor", layers.anchor_text.selected),
        ("default.anchornotselect", layers.anchor_text.not_selected),
        ("default.anchorvisited", layers.anchor_text.visited),
    ];
    assert_eq!(cases.len(), 8);
    for (word, want) in cases {
        let note = expect_only(&["color", word], |look| look.color = want);
        assert_eq!(note, None, "{word} は記録を要さない");
    }
}

/// 読めない色指定は色を変えず、`color::parse_color` の理由をそのまま記録に載せる。
/// 理由を潰して 1 つにまとめない——記録から何が悪かったかが分かる。
#[test]
fn a_color_that_cannot_be_read_leaves_the_color_alone() {
    let cases: [(&[&str], &str); 6] = [
        (&["zzz"], REASON_UNKNOWN_TOKEN),
        // 色名は小文字の完全一致のみ（`Red` は色名ではない）。
        (&["Red"], REASON_UNKNOWN_TOKEN),
        (&["300", "0", "0"], REASON_OUT_OF_RANGE),
        (&["100", "50%", "200"], REASON_MIXED_NOTATION),
        (&["a", "b", "c"], REASON_NOT_A_NUMBER),
        (&["1", "2"], REASON_COMPONENT_COUNT),
    ];
    assert_eq!(cases.len(), 6);
    for (values, reason) in cases {
        let mut args = vec!["color"];
        args.extend_from_slice(values);
        expect_refused(&args, reason);
    }
}

/// 値の無い `\f[color]` も色を変えない（成分数 0）。
#[test]
fn a_color_without_a_value_leaves_the_color_alone() {
    expect_refused(&["color"], REASON_COMPONENT_COUNT);
}

// ------------------------------------------------------------------ フォント名（name）

/// 候補列は**記述順のまま**保つ。実在の判定と読み飛ばしは描画層の担当なので、
/// フォントファイル名の候補もここでは落とさない（COM 層の `FontCatalog` が持つ）。
#[test]
fn a_name_keeps_the_candidate_list_in_written_order() {
    let cases: [(&[&str], &[&str]); 3] = [
        (&["Meiryo"], &["Meiryo"]),
        (&["Meiryo", "Arial"], &["Meiryo", "Arial"]),
        (
            &["Meiryo", "meiryo.ttf", "Arial"],
            &["Meiryo", "meiryo.ttf", "Arial"],
        ),
    ];
    assert_eq!(cases.len(), 3);
    for (values, want) in cases {
        let mut args = vec!["name"];
        args.extend_from_slice(values);
        let note = expect_only(&args, |look| {
            look.name = want
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
                .into();
        });
        assert_eq!(note, None, "{values:?} は記録を要さない");
    }
}

/// `\f[name,default]`／`disable` はフォント**だけ**を当該層の候補列へ。
#[test]
fn name_default_and_disable_take_the_layer_candidates() {
    let layers = value_layers();
    assert_ne!(
        layers.default.name, layers.disable.name,
        "2 層の候補列が同じでは行き先の取り違えを見られない"
    );
    for (word, want) in [
        ("default", layers.default.name.clone()),
        ("disable", layers.disable.name.clone()),
    ] {
        let note = expect_only(&["name", word], |look| look.name = want.clone());
        assert_eq!(note, None, "{word} は記録を要さない");
    }
}

/// 候補が 1 つも無ければフォントを変えず理由を返す（空文字列だけの候補列も候補が無い）。
#[test]
fn a_name_without_a_candidate_leaves_the_font_alone() {
    expect_refused(&["name"], REASON_NO_CANDIDATE);
    expect_refused(&["name", ""], REASON_NO_CANDIDATE);
    expect_refused(&["name", "", ""], REASON_NO_CANDIDATE);
}

// --------------------------------------------- 選択肢とアンカーの印（cursor…・anchor…）

/// 選択肢の 2 つとアンカーの 3 つの印の状態——キーの接頭辞と、その状態の上書きを指す場所。
type MarkerState = (
    &'static str,
    fn(&mut MarkerOverrides) -> &mut MarkerOverride,
);
const MARKER_STATES: [MarkerState; 5] = [
    ("cursor", |marker| &mut marker.choice.selected),
    ("cursornotselect", |marker| &mut marker.choice.not_selected),
    ("anchor", |marker| &mut marker.anchor.selected),
    ("anchornotselect", |marker| &mut marker.anchor.not_selected),
    ("anchorvisited", |marker| &mut marker.anchor.visited),
];

/// 状態ごとの 30 個のキーは、その状態のその項目だけを動かす。
#[test]
fn a_marker_key_moves_only_its_own_item_of_its_own_state() {
    type Row = (&'static str, &'static str, fn(&mut MarkerOverride));
    let rows: [Row; 6] = [
        ("style", "underline", |m| {
            m.shape = Some(MarkerShape::Underline)
        }),
        ("color", "red", |m| m.brush = Some((255, 0, 0))),
        ("brushcolor", "blue", |m| m.brush = Some((0, 0, 255))),
        ("pencolor", "lime", |m| m.pen = Some((0, 255, 0))),
        ("fontcolor", "white", |m| m.font = Some((255, 255, 255))),
        ("method", "notcopypen", |m| {
            m.method = Some(MarkerMethod::Inverted)
        }),
    ];
    for (state, slot) in MARKER_STATES {
        for (suffix, value, patch) in rows {
            let key = format!("{state}{suffix}");
            let note = expect_only(&[&key, value], |look| patch(slot(&mut look.marker)));
            assert_eq!(note, None, "{key} は記録を要さない");
        }
    }
}

/// 別名の 2 つのキーは同じ項目で、後に書いた方が残る。`default` はその項目だけを消す。
#[test]
fn marker_aliases_share_one_item_and_default_clears_only_it() {
    let layers = value_layers();
    for (state, slot) in MARKER_STATES {
        let mut look = styled();
        let mut run = |suffix: &str, value: &str| {
            let key = format!("{state}{suffix}");
            apply_font_tag(&mut look, &layers, &[&key, value]).expect("正しい指定");
            *slot(&mut look.marker)
        };
        assert_eq!(run("brushcolor", "red").brush, Some((255, 0, 0)));
        assert_eq!(run("color", "blue").brush, Some((0, 0, 255)));
        assert_eq!(run("brushcolor", "lime").brush, Some((0, 255, 0)));
        run("style", "none");
        let cleared = MarkerOverride {
            shape: Some(MarkerShape::None),
            ..Default::default()
        };
        assert_eq!(
            run("color", "default"),
            cleared,
            "{state} の塗りだけが消える"
        );
        assert_eq!(run("style", "default"), MarkerOverride::default());
    }
}

/// 色のキーは `\f[color,…]` と同じ書き方を受け、同じ語から同じ色と同じ印を得る。
/// 塗りと線は、文字の色だけに使える 3 語を拒む。
#[test]
fn a_marker_color_reads_the_same_words_as_the_text_color() {
    let layers = value_layers();
    let values: [&[&str]; 12] = [
        &["1", "2", "3"],
        &["0%", "50%", "100%"],
        &["#f0a"],
        &["red"],
        &["disable"],
        &["default.anchor"],
        &["default.anchornotselect"],
        &["default.anchorvisited"],
        &["zzz"],
        &["default.plain"],
        &["default.cursor"],
        &["default.cursornotselect"],
    ];
    for (state, slot) in MARKER_STATES {
        for value in values {
            let mut text = styled();
            let args = [&["color"], value].concat();
            let want = apply_font_tag(&mut text, &layers, &args);
            for suffix in ["color", "brushcolor", "pencolor", "fontcolor"] {
                let key = format!("{state}{suffix}");
                let args = [&[key.as_str()], value].concat();
                let text_only = matches!(
                    value,
                    ["default.plain" | "default.cursor" | "default.cursornotselect"]
                );
                match &want {
                    Ok(_) if text_only && suffix != "fontcolor" => {
                        expect_refused(&args, REASON_TEXT_COLOR_WORD);
                    }
                    Ok(want) => {
                        let note = expect_only(&args, |look| {
                            let state = slot(&mut look.marker);
                            *match suffix {
                                "fontcolor" => &mut state.font,
                                "pencolor" => &mut state.pen,
                                _ => &mut state.brush,
                            } = Some(text.color);
                        });
                        assert_eq!(note, *want, "{args:?} の印");
                    }
                    Err(issue) => expect_refused(&args, issue.reason),
                }
            }
        }
    }
}

/// 計算に背景の色が要る描画方法は受け取って印を返す。ほかの名前と戻しは印を返さない。
#[test]
fn a_marker_method_that_falls_back_is_marked() {
    for (state, slot) in MARKER_STATES {
        let key = format!("{state}method");
        for (word, method, want) in [
            (
                "mergepennot",
                Some(MarkerMethod::Fallback),
                Some(Note::MarkerMethodFallback),
            ),
            ("nop", Some(MarkerMethod::Nop), None),
            ("default", None, None),
        ] {
            let note = expect_only(&[&key, word], |look| slot(&mut look.marker).method = method);
            assert_eq!(note, want, "\\f[{key},{word}] の印");
        }
    }
}

/// 値が無い・多い・読めない指定は項目を変えず、理由を返す（語は小文字だけ）。
#[test]
fn a_marker_value_that_cannot_be_read_leaves_the_marker_alone() {
    for (state, _) in MARKER_STATES {
        let rows: [(&str, &[&str], &str); 9] = [
            ("style", &[], REASON_VALUE_COUNT),
            ("style", &["square", "none"], REASON_VALUE_COUNT),
            ("style", &["Underline"], REASON_UNKNOWN_SHAPE),
            ("method", &[], REASON_VALUE_COUNT),
            ("method", &["black", "white"], REASON_VALUE_COUNT),
            ("method", &["R2_BLACK"], REASON_UNKNOWN_METHOD),
            ("pencolor", &[], REASON_COMPONENT_COUNT),
            ("brushcolor", &["1", "2"], REASON_COMPONENT_COUNT),
            ("fontcolor", &["300", "0", "0"], REASON_OUT_OF_RANGE),
        ];
        for (suffix, values, reason) in rows {
            let key = format!("{state}{suffix}");
            let args = [&[key.as_str()], values].concat();
            expect_refused(&args, reason);
        }
    }
}

/// `\f[anchor.font.color,…]` は状態ごとの文字の色とは別の 1 項目だけを動かし、`default` で消える。
#[test]
fn the_anchor_text_color_key_moves_only_its_own_item() {
    const KEY: &str = "anchor.font.color";
    let note = expect_only(&[KEY, "red"], |look| {
        look.marker.anchor.font = Some((255, 0, 0));
    });
    assert_eq!(note, None);
    expect_refused(&[KEY], REASON_COMPONENT_COUNT);
    expect_refused(&[KEY, "300", "0", "0"], REASON_OUT_OF_RANGE);

    let mut look = styled();
    for args in [[KEY, "red"], ["anchorfontcolor", "blue"], [KEY, "default"]] {
        apply_font_tag(&mut look, &value_layers(), &args).expect("正しい指定");
    }
    let mut want = MarkerOverrides::default();
    want.anchor.selected.font = Some((0, 0, 255));
    assert_eq!(look.marker, want);
}
