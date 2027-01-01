//! アンカーの定義の値と描く結果（[`AnchorStyle`]）の単体テスト。

use super::tests::{RED, STATES, WORDS};
use super::*;
use crate::choice::ResolvedChoiceStyle;
use crate::color::MarkerShape::{None as NoShape, Square, SquareUnderline, Underline};
use areka_parsers::balloon::{BalloonModel, parse_str};

/// 普通の文字の色。
const PLAIN: Rgb = (30, 60, 90);
/// `PLAIN` の補色。
const PLAIN_COMPLEMENT: Rgb = (225, 195, 165);
/// 範囲の先頭の字の元の色。
const ORIGINAL: Rgb = (11, 12, 13);
const BLACK: Rgb = (0, 0, 0);
const WHITE: Rgb = (255, 255, 255);

/// 選択肢の選択中の定義の値。
const CURSOR: MarkerDef = MarkerDef {
    shape: Square,
    brush: (201, 202, 203),
    font: MarkerFont::Fixed((204, 205, 206)),
    pen: (207, 208, 209),
    method: MarkerMethod::Plain,
};
/// 書かれた項目の無い選択肢の、反転の印。
const INVERTING: MarkerDef = MarkerDef {
    shape: Square,
    brush: PLAIN,
    font: MarkerFont::OnFill(PLAIN_COMPLEMENT),
    pen: PLAIN,
    method: MarkerMethod::Plain,
};

const PAINT_STATES: [AnchorState; 3] = [
    AnchorState::Selected,
    AnchorState::NotSelected,
    AnchorState::Visited,
];

/// 定義の行（`;` 区切り）を本番の読み手で読む。`色のキー,R,G,B` は 3 成分の行の略記。
fn model(lines: &str) -> BalloonModel {
    let mut text = String::new();
    for line in lines.split(';') {
        match line.split(',').collect::<Vec<_>>()[..] {
            [key, r, g, b] => text += &format!("{key}.r,{r}\n{key}.g,{g}\n{key}.b,{b}\n"),
            _ => text += &format!("{line}\n"),
        }
    }
    parse_str(&text, None)
}

fn style_with(lines: &str, cursor: MarkerDef, plain: Rgb) -> AnchorStyle {
    AnchorStyle::resolve(model(lines).anchor(), cursor, plain)
}

fn style(lines: &str) -> AnchorStyle {
    style_with(lines, CURSOR, PLAIN)
}

/// `\f` の列（`;` 区切り）を順に入れた上書き。
fn script(tags: &str) -> AnchorMarkerOverride {
    let mut over = MarkerOverrides::default();
    for tag in tags.split(';').filter(|tag| !tag.is_empty()) {
        let (key, values) = tag.split_once(',').expect("キーと値");
        let values: Vec<&str> = values.split(',').collect();
        assert!(
            matches!(over.apply(key, &values, &WORDS), Some(Ok(_))),
            "{tag}"
        );
    }
    over.anchor
}

fn fixed(color: Rgb) -> Option<MarkerPen> {
    Some(MarkerPen::Fixed(color))
}

fn paint(
    fill: Option<Rgb>,
    frame: Option<Rgb>,
    underline: Option<MarkerPen>,
    text: Option<Rgb>,
) -> ChoicePaint {
    ChoicePaint {
        fill,
        frame,
        underline,
        text,
    }
}

/// 1 つの状態で決まる値——形状・塗り・文字（`None` は元の色のまま）・線。
type Look = (MarkerShape, Rgb, Option<Rgb>, Rgb);

/// 3 つの状態の描く結果が期待の値になるかを見る。印の無い形では塗りと線が画面に出ないので、
/// 矩形と下線を持つ形へ替えても見る。
fn assert_looks(style: &AnchorStyle, over: &AnchorMarkerOverride, looks: [Look; 3], what: &str) {
    for (index, (shape, fill, text, pen)) in looks.into_iter().enumerate() {
        let state = PAINT_STATES[index];
        let what = format!("{what} {state:?}");
        let frame = (pen != fill).then_some(pen);
        let whole = paint(Some(fill), frame, fixed(pen), text);
        let expected = match shape {
            NoShape => paint(None, None, None, text),
            Underline => paint(None, None, fixed(pen), text),
            Square => paint(Some(fill), frame, None, text),
            SquareUnderline => whole,
        };
        assert_eq!(style.paint(state, over, &[ORIGINAL]), expected, "{what}");

        let mut boxed = *over;
        STATES[index].1(&mut boxed).shape = Some(SquareUnderline);
        let painted = style.paint(state, &boxed, &[ORIGINAL]);
        assert_eq!(painted, whole, "{what} の矩形と下線");
    }
}

/// `\f[anchor.font.color]` の色と、同じ色の指定。
const S: Rgb = (7, 8, 9);
const S_TAG: &str = "anchor.font.color,7,8,9";

/// 色も形も書かれていない 3 つの状態。訪問済みは `PLAIN` ÷ 3。
const SEL: Look = (Underline, PLAIN, None, (207, 208, 209));
const NOT: Look = (NoShape, PLAIN, None, ORIGINAL);
const VIS: Look = (NoShape, PLAIN, Some((10, 20, 30)), (10, 20, 30));
/// 同じく `S` が在るとき。訪問済みは（`S`×2＋`PLAIN`）÷ 3 の切り捨て。
const SEL_S: Look = (Underline, PLAIN, Some(S), S);
const NOT_S: Look = (NoShape, PLAIN, Some(S), S);
const VIS_S: Look = (NoShape, PLAIN, Some((14, 25, 36)), (14, 25, 36));

/// 定義の行と、`S` の無いとき・在るときの 3 つの状態の値。
type Row = (&'static str, [Look; 3], [Look; 3]);

fn assert_rows(rows: &[Row]) {
    for (lines, plain, with_s) in rows {
        assert_looks(&style(lines), &script(""), *plain, lines);
        assert_looks(
            &style(lines),
            &script(S_TAG),
            *with_s,
            &format!("{lines} S"),
        );
    }
}

#[test]
fn unwritten_items_take_the_canon_defaults() {
    const FONT: Rgb = (100, 150, 200);
    const BRUSH: Rgb = (101, 102, 103);
    const PEN: Rgb = (104, 105, 106);
    const MIXED: Option<Rgb> = Some((76, 120, 163));
    let rows: [Row; 9] = [
        (
            "anchor.style,underline",
            [SEL, NOT, VIS],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.notselect.style,none",
            [SEL, NOT, VIS],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.visited.style,none",
            [SEL, NOT, VIS],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.blendmethod,none",
            [SEL, NOT, VIS],
            [SEL_S, NOT_S, VIS_S],
        ),
        ("anchor.style,wavy", [SEL, NOT, VIS], [SEL_S, NOT_S, VIS_S]),
        (
            "anchor.blendmethod,xor",
            [SEL, NOT, VIS],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.font.color,100,150,200",
            [
                (Underline, PLAIN, Some(FONT), FONT),
                (NoShape, PLAIN, Some(FONT), FONT),
                (NoShape, PLAIN, MIXED, (76, 120, 163)),
            ],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.brush.color,101,102,103",
            [
                (Underline, BRUSH, None, (207, 208, 209)),
                (NoShape, BRUSH, None, ORIGINAL),
                VIS,
            ],
            [
                (Underline, BRUSH, Some(S), S),
                (NoShape, BRUSH, Some(S), S),
                VIS_S,
            ],
        ),
        (
            "anchor.pen.color,104,105,106",
            [
                (Underline, PLAIN, None, PEN),
                (NoShape, PLAIN, None, PEN),
                VIS,
            ],
            [
                (Underline, PLAIN, Some(S), PEN),
                (NoShape, PLAIN, Some(S), PEN),
                VIS_S,
            ],
        ),
    ];
    assert_rows(&rows);
}

const FULL: &str = "anchor.style,square;anchor.brush.color,101,102,103;\
    anchor.pen.color,104,105,106;anchor.font.color,100,150,200;\
    anchor.notselect.style,Square+Underline;anchor.notselect.brush.color,111,112,113;\
    anchor.notselect.pen.color,114,115,116;anchor.notselect.font.color,117,118,119;\
    anchor.visited.style,UNDERLINE;anchor.visited.brush.color,121,122,123;\
    anchor.visited.pen.color,124,125,126;anchor.visited.font.color,127,128,129";
const FULL_SEL: Look = (
    Square,
    (101, 102, 103),
    Some((100, 150, 200)),
    (104, 105, 106),
);
const FULL_NOT: Look = (
    SquareUnderline,
    (111, 112, 113),
    Some((117, 118, 119)),
    (114, 115, 116),
);
const FULL_VIS: Look = (
    Underline,
    (121, 122, 123),
    Some((127, 128, 129)),
    (124, 125, 126),
);

#[test]
fn written_items_win_and_do_not_leak_to_other_states() {
    const N: Rgb = (117, 118, 119);
    const V: Rgb = (127, 128, 129);
    let rows: [Row; 9] = [
        (
            FULL,
            [FULL_SEL, FULL_NOT, FULL_VIS],
            [
                (Square, FULL_SEL.1, Some(S), FULL_SEL.3),
                (SquareUnderline, FULL_NOT.1, Some(S), FULL_NOT.3),
                FULL_VIS,
            ],
        ),
        (
            "anchor.notselect.style,square",
            [SEL, (Square, PLAIN, None, ORIGINAL), VIS],
            [SEL_S, (Square, PLAIN, Some(S), S), VIS_S],
        ),
        (
            "anchor.notselect.brush.color,111,112,113;anchor.brush.color,111,112,0",
            [
                (Underline, (111, 112, 0), None, SEL.3),
                (NoShape, (111, 112, 113), None, ORIGINAL),
                VIS,
            ],
            [
                (Underline, (111, 112, 0), Some(S), S),
                (NoShape, (111, 112, 113), Some(S), S),
                VIS_S,
            ],
        ),
        (
            "anchor.notselect.font.color,117,118,119",
            [SEL, (NoShape, PLAIN, Some(N), N), VIS],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.notselect.pen.color,114,115,116",
            [SEL, (NoShape, PLAIN, None, (114, 115, 116)), VIS],
            [SEL_S, (NoShape, PLAIN, Some(S), (114, 115, 116)), VIS_S],
        ),
        (
            "anchor.visited.style,square",
            [SEL, NOT, (Square, PLAIN, VIS.2, VIS.3)],
            [SEL_S, NOT_S, (Square, PLAIN, VIS_S.2, VIS_S.3)],
        ),
        (
            "anchor.visited.brush.color,121,122,123",
            [SEL, NOT, (NoShape, (121, 122, 123), VIS.2, VIS.3)],
            [SEL_S, NOT_S, (NoShape, (121, 122, 123), VIS_S.2, VIS_S.3)],
        ),
        (
            "anchor.visited.font.color,127,128,129",
            [SEL, NOT, (NoShape, PLAIN, Some(V), V)],
            [SEL_S, NOT_S, (NoShape, PLAIN, Some(V), V)],
        ),
        (
            "anchor.visited.pen.color,124,125,126",
            [SEL, NOT, (NoShape, PLAIN, VIS.2, (124, 125, 126))],
            [SEL_S, NOT_S, (NoShape, PLAIN, VIS_S.2, (124, 125, 126))],
        ),
    ];
    assert_rows(&rows);
}

#[test]
fn a_missing_component_comes_from_the_color_used_when_the_item_is_unwritten() {
    let sel = |fill, text, pen| (Underline, fill, text, pen);
    let idle = |fill, text, pen| (NoShape, fill, text, pen);
    let same = |color| (NoShape, PLAIN, Some(color), color);
    let rows: [Row; 10] = [
        (
            "anchor.font.color.r,100",
            [
                sel(PLAIN, Some((100, 60, 90)), (100, 208, 209)),
                same((100, 60, 90)),
                same((76, 20, 30)),
            ],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.brush.color.g,102",
            [
                sel((30, 102, 90), None, SEL.3),
                idle((30, 102, 90), None, ORIGINAL),
                VIS,
            ],
            [
                sel((30, 102, 90), Some(S), S),
                idle((30, 102, 90), Some(S), S),
                VIS_S,
            ],
        ),
        (
            "anchor.brush.color.g,102;anchor.notselect.brush.color.b,5",
            [
                sel((30, 102, 90), None, SEL.3),
                idle((30, 102, 5), None, ORIGINAL),
                VIS,
            ],
            [
                sel((30, 102, 90), Some(S), S),
                idle((30, 102, 5), Some(S), S),
                VIS_S,
            ],
        ),
        (
            "anchor.pen.color.r,104",
            [
                sel(PLAIN, None, (104, 208, 209)),
                idle(PLAIN, None, (104, 60, 90)),
                VIS,
            ],
            [
                sel(PLAIN, Some(S), (104, 8, 9)),
                idle(PLAIN, Some(S), (104, 8, 9)),
                VIS_S,
            ],
        ),
        (
            "anchor.notselect.pen.color.r,120",
            [SEL, idle(PLAIN, None, (120, 60, 90)), VIS],
            [SEL_S, idle(PLAIN, Some(S), (120, 8, 9)), VIS_S],
        ),
        (
            "anchor.notselect.font.color.r,110",
            [SEL, same((110, 60, 90)), VIS],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.font.color,100,150,200;anchor.notselect.font.color.r,110",
            [
                sel(PLAIN, Some((100, 150, 200)), (100, 150, 200)),
                same((110, 150, 200)),
                same((76, 120, 163)),
            ],
            [SEL_S, NOT_S, VIS_S],
        ),
        (
            "anchor.visited.brush.color.b,123",
            [SEL, NOT, idle((30, 60, 123), VIS.2, VIS.3)],
            [SEL_S, NOT_S, idle((30, 60, 123), VIS_S.2, VIS_S.3)],
        ),
        // 訪問済みの文字の色が 1 成分でも在れば、`\f[anchor.font.color]` は式に入らない。
        (
            "anchor.font.color,100,150,200;anchor.visited.font.color.r,130",
            [
                sel(PLAIN, Some((100, 150, 200)), (100, 150, 200)),
                same((100, 150, 200)),
                same((130, 120, 163)),
            ],
            [SEL_S, NOT_S, same((130, 120, 163))],
        ),
        (
            "anchor.visited.pen.color.g,140",
            [SEL, NOT, idle(PLAIN, VIS.2, (10, 140, 30))],
            [SEL_S, NOT_S, idle(PLAIN, VIS_S.2, (14, 140, 36))],
        ),
    ];
    assert_rows(&rows);
}

/// キーの残り・値・そのキーだけが替える欄を書き替える関数。
type ScriptItem = (&'static str, &'static str, fn(&mut Look));

const SCRIPT_ITEMS: [ScriptItem; 6] = [
    ("style", "square", |look| look.0 = Square),
    ("color", "red", |look| look.1 = RED),
    ("brushcolor", "red", |look| look.1 = RED),
    ("fontcolor", "red", |look| look.2 = Some(RED)),
    ("pencolor", "red", |look| look.3 = RED),
    ("method", "black", |look| look.1 = BLACK),
];

#[test]
fn a_script_item_replaces_only_itself_and_default_restores_it() {
    let balloons = [
        ("anchor.style,underline", "", [SEL, NOT, VIS]),
        ("anchor.style,underline", S_TAG, [SEL_S, NOT_S, VIS_S]),
        (FULL, "", [FULL_SEL, FULL_NOT, FULL_VIS]),
    ];
    for (lines, before, looks) in balloons {
        for (index, (prefix, _)) in STATES.into_iter().enumerate() {
            for (suffix, value, replace) in SCRIPT_ITEMS {
                let what = format!("{lines} {before} {prefix}{suffix}");
                let mut expected = looks;
                replace(&mut expected[index]);
                let tag = format!("{before};{prefix}{suffix},{value}");
                assert_looks(&style(lines), &script(&tag), expected, &what);

                let erased = script(&format!("{tag};{prefix}{suffix},default"));
                assert_looks(&style(lines), &erased, looks, &what);
            }
        }
        let erased = script(&format!("{before};{S_TAG};anchor.font.color,default"));
        let looks = if before.is_empty() {
            looks
        } else {
            [SEL, NOT, VIS]
        };
        assert_looks(&style(lines), &erased, looks, lines);
    }
}

#[test]
fn the_state_font_key_beats_anchor_font_color_in_any_order() {
    const KEYS: &str = "anchorfontcolor,1,0,0;anchornotselectfontcolor,2,0,0;\
        anchorvisitedfontcolor,3,0,0";
    for tags in [format!("{KEYS};{S_TAG}"), format!("{S_TAG};{KEYS}")] {
        // 線の色は状態ごとのキーではなく、`\f[anchor.font.color]` から決まる。
        let looks = [
            (Underline, PLAIN, Some((1, 0, 0)), S),
            (NoShape, PLAIN, Some((2, 0, 0)), S),
            (NoShape, PLAIN, Some((3, 0, 0)), (14, 25, 36)),
        ];
        assert_looks(
            &style("anchor.style,underline"),
            &script(&tags),
            looks,
            &tags,
        );
    }
}

#[test]
fn the_blend_method_fills_all_three_states_and_only_rectangles() {
    const BRUSHES: &str = "anchor.brush.color,1,2,3;anchor.visited.brush.color,1,2,3";
    let names = [
        ("none", Some((1, 2, 3))),
        ("copypen", Some((1, 2, 3))),
        ("BLACK", Some(BLACK)),
        ("white", Some(WHITE)),
        ("notcopypen", Some((254, 253, 252))),
        ("nop", None),
        ("notmaskpen", Some((1, 2, 3))),
        ("unknown", Some((1, 2, 3))),
    ];
    for (name, fill) in names {
        let style = style(&format!("anchor.blendmethod,{name};{BRUSHES}"));
        for (index, state) in PAINT_STATES.into_iter().enumerate() {
            for (shape, expected) in [
                (Square, fill),
                (SquareUnderline, fill),
                (Underline, None),
                (NoShape, None),
            ] {
                let mut over = AnchorMarkerOverride::default();
                STATES[index].1(&mut over).shape = Some(shape);
                let painted = style.paint(state, &over, &[ORIGINAL]);
                assert_eq!(painted.fill, expected, "{name} {state:?} {shape:?}");
            }
        }
    }

    let lines = format!("anchor.blendmethod,black;{BRUSHES}");
    let over = script(
        "anchorstyle,square;anchornotselectstyle,square;anchorvisitedstyle,square;\
         anchornotselectmethod,white",
    );
    let fills = PAINT_STATES.map(|state| style(&lines).paint(state, &over, &[ORIGINAL]).fill);
    assert_eq!(fills, [Some(BLACK), Some(WHITE), Some(BLACK)]);
}

// ══ アンカーの指定が無いバルーン ══

#[test]
fn an_unwritten_balloon_keeps_the_choice_mark_plus_a_glyph_colored_underline() {
    const GLYPH: Option<MarkerPen> = Some(MarkerPen::Glyph);
    const FILL: Option<Rgb> = Some((201, 202, 203));
    const FRAME: Option<Rgb> = Some((207, 208, 209));
    const TEXT: Option<Rgb> = Some((204, 205, 206));
    let shaped = |shape| MarkerDef { shape, ..CURSOR };
    // 選択肢の線と下線は、`\f[anchor.font.color]` が在っても選択肢の線の色のまま。
    let rows = [
        (shaped(Square), FILL, FRAME, GLYPH, TEXT),
        (
            shaped(SquareUnderline),
            FILL,
            FRAME,
            fixed((207, 208, 209)),
            TEXT,
        ),
        (shaped(Underline), None, None, fixed((207, 208, 209)), TEXT),
        (shaped(NoShape), None, None, GLYPH, TEXT),
        (INVERTING, Some(PLAIN), None, GLYPH, Some(PLAIN_COMPLEMENT)),
    ];
    for (cursor, fill, frame, underline, text) in rows {
        // アンカーでない指定と影は「書いた」に数えない。
        for lines in ["", "cursor.style,none", "anchor.font.shadowstyle,offset"] {
            let style = style_with(lines, cursor, PLAIN);
            for (tags, script_text) in [("", None), (S_TAG, Some(S))] {
                let paints = PAINT_STATES.map(|s| style.paint(s, &script(tags), &[ORIGINAL]));
                let idle = paint(None, None, GLYPH, script_text);
                let selected = paint(fill, frame, underline, script_text.or(text));
                assert_eq!(paints, [selected, idle, idle], "{cursor:?} {lines} {tags}");
            }
        }
    }
}

#[test]
fn script_items_on_an_unwritten_balloon() {
    use AnchorState::{NotSelected, Selected, Visited};
    const GLYPH: Option<MarkerPen> = Some(MarkerPen::Glyph);
    const O: &[Rgb] = &[ORIGINAL];
    const P: &[Rgb] = &[PLAIN];
    let inverted = Some(PLAIN_COMPLEMENT);
    let fill = Some(PLAIN);
    let red = Some(RED);
    let rows = [
        // 塗りの無い形では反転の印の文字の色を使わず、文字の色のキーを足しても線の色は変わらない。
        (
            Selected,
            "anchorstyle,underline",
            O,
            paint(None, None, GLYPH, None),
        ),
        (
            Selected,
            "anchorstyle,underline;anchorfontcolor,red",
            O,
            paint(None, None, fixed(ORIGINAL), red),
        ),
        (
            Selected,
            "anchorfontcolor,red",
            O,
            paint(fill, None, fixed(PLAIN_COMPLEMENT), red),
        ),
        (
            Selected,
            "anchorstyle,square",
            O,
            paint(fill, None, None, inverted),
        ),
        (
            Selected,
            "anchorstyle,none",
            O,
            paint(None, None, None, None),
        ),
        (
            Selected,
            "anchorpencolor,red",
            O,
            paint(fill, red, fixed(RED), inverted),
        ),
        (
            NotSelected,
            "anchornotselectfontcolor,red",
            O,
            paint(None, None, fixed(ORIGINAL), red),
        ),
        (
            Visited,
            "anchorvisitedfontcolor,red;anchor.font.color,7,8,9",
            O,
            paint(None, None, fixed(S), red),
        ),
        // 字の無い範囲では、元の色の代わりに普通の色を使う。
        (
            Visited,
            "anchorvisitedfontcolor,red",
            &[],
            paint(None, None, fixed(PLAIN), red),
        ),
        (
            NotSelected,
            "anchornotselectpencolor,red",
            O,
            paint(None, None, fixed(RED), None),
        ),
        (
            NotSelected,
            "anchornotselectstyle,none",
            O,
            ChoicePaint::default(),
        ),
        // ほかの状態のキーは効かない。
        (
            Visited,
            "anchornotselectstyle,none",
            O,
            paint(None, None, GLYPH, None),
        ),
        (
            NotSelected,
            "anchornotselectstyle,square",
            O,
            paint(fill, Some(ORIGINAL), None, None),
        ),
        (
            NotSelected,
            "anchornotselectstyle,square+underline",
            P,
            paint(fill, None, GLYPH, inverted),
        ),
        // 下線は、文字の色のキーが無いときの字の色（補色を当てた後）になる。
        (
            NotSelected,
            "anchornotselectstyle,square+underline;anchornotselectfontcolor,red",
            P,
            paint(fill, None, fixed(PLAIN_COMPLEMENT), red),
        ),
    ];
    let style = style_with("", INVERTING, PLAIN);
    for (state, tags, originals, expected) in rows {
        let painted = style.paint(state, &script(tags), originals);
        assert_eq!(painted, expected, "{state:?} {tags}");
    }
}

// ══ 塗りと同じ色の文字の補色 ══

#[test]
fn text_of_the_fill_color_is_complemented_only_when_nobody_chose_it() {
    use AnchorState::{NotSelected, Selected, Visited};
    const SELECTED: &str = "anchor.style,square";
    const NOT_SELECTED: &str = "anchor.notselect.style,square";
    const VISITED: &str = "anchor.visited.style,square";
    let same: &[Rgb] = &[BLACK];
    let mixed: &[Rgb] = &[RED, BLACK];
    let other: &[Rgb] = &[RED];
    let (keep, black, white) = (None, Some(BLACK), Some(WHITE));
    let rows = [
        (SELECTED, Selected, "", same, white),
        (SELECTED, Selected, "", mixed, white),
        (SELECTED, Selected, "", other, keep),
        (NOT_SELECTED, NotSelected, "", same, white),
        (NOT_SELECTED, NotSelected, "", mixed, white),
        (NOT_SELECTED, NotSelected, "", other, keep),
        // 訪問済みの式の色は指定に数えず、字の元の色は見ない。
        (VISITED, Visited, "", other, white),
        (VISITED, Visited, "anchor.font.color,0,0,0", other, white),
        (
            VISITED,
            Visited,
            "anchor.font.color,90,90,90",
            same,
            Some((60, 60, 60)),
        ),
        // 台本が塗りだけを替えたとき。
        (
            SELECTED,
            Selected,
            "anchorbrushcolor,red",
            other,
            Some((0, 255, 255)),
        ),
        (SELECTED, Selected, "anchorbrushcolor,red", same, keep),
        (SELECTED, Selected, "anchormethod,white", same, keep),
        (SELECTED, Selected, "anchormethod,nop", same, keep),
        (SELECTED, Selected, "anchorstyle,underline", same, keep),
        // 台本が文字の色を指定したとき。
        (SELECTED, Selected, "anchor.font.color,0,0,0", other, black),
        (SELECTED, Selected, "anchorfontcolor,0,0,0", other, black),
        (
            NOT_SELECTED,
            NotSelected,
            "anchor.font.color,0,0,0",
            other,
            black,
        ),
        (
            NOT_SELECTED,
            NotSelected,
            "anchornotselectfontcolor,0,0,0",
            other,
            black,
        ),
        (
            VISITED,
            Visited,
            "anchorvisitedfontcolor,0,0,0",
            other,
            black,
        ),
        // バルーンが文字の色を指定したとき。
        (
            "anchor.style,square;anchor.font.color,0,0,0",
            Selected,
            "",
            other,
            black,
        ),
        (
            "anchor.notselect.style,square;anchor.font.color,0,0,0",
            NotSelected,
            "",
            other,
            black,
        ),
        (
            "anchor.notselect.style,square;anchor.notselect.font.color.r,0",
            NotSelected,
            "",
            other,
            black,
        ),
        (
            "anchor.visited.style,square;anchor.visited.font.color.r,0",
            Visited,
            "",
            other,
            black,
        ),
    ];
    for (lines, state, tags, originals, text) in rows {
        let style = style_with(lines, CURSOR, BLACK);
        let painted = style.paint(state, &script(tags), originals);
        assert_eq!(painted.text, text, "{lines} {state:?} {tags} {originals:?}");
    }
}

#[test]
fn the_complement_does_not_move_the_line_color() {
    let style = style_with("anchor.notselect.style,square+underline", CURSOR, BLACK);
    let painted = style.paint(AnchorState::NotSelected, &script(""), &[BLACK]);
    let expected = paint(Some(BLACK), None, fixed(BLACK), Some(WHITE));
    assert_eq!(painted, expected);
}

#[test]
fn an_unwritten_balloon_complements_the_selected_text_only_with_a_script_item() {
    let original = MarkerDef {
        shape: Square,
        brush: BLACK,
        font: MarkerFont::Original,
        pen: BLACK,
        method: MarkerMethod::Plain,
    };
    let chosen = MarkerDef {
        font: MarkerFont::Fixed(BLACK),
        ..original
    };
    let on_fill = MarkerDef {
        font: MarkerFont::OnFill(WHITE),
        ..original
    };
    let rows = [
        (original, "", None),
        (original, "anchornotselectstyle,square", None),
        (original, "anchorpencolor,red", Some(WHITE)),
        (original, "anchorpencolor,red;anchorpencolor,default", None),
        (
            original,
            "anchorpencolor,red;anchor.font.color,0,0,0",
            Some(BLACK),
        ),
        (chosen, "anchorpencolor,red", Some(BLACK)),
        (on_fill, "anchorbrushcolor,255,255,255", Some(BLACK)),
    ];
    for (cursor, tags, text) in rows {
        let style = style_with("", cursor, BLACK);
        let painted = style.paint(AnchorState::Selected, &script(tags), &[BLACK]);
        assert_eq!(painted.text, text, "{cursor:?} {tags}");
    }
}

// ══ 色の語と実物のバルーン ══

#[test]
fn color_words_use_the_defined_text_colors() {
    const F: Rgb = (100, 150, 200);
    let rows = [
        ("", [PLAIN, PLAIN, PLAIN]),
        ("anchor.style,underline", [PLAIN, PLAIN, (10, 20, 30)]),
        ("anchor.font.color,100,150,200", [F, F, (76, 120, 163)]),
        (
            "anchor.notselect.font.color.r,110",
            [PLAIN, (110, 60, 90), (10, 20, 30)],
        ),
        (FULL, [F, (117, 118, 119), (127, 128, 129)]),
    ];
    for (lines, [selected, not_selected, visited]) in rows {
        let expected = AnchorText {
            selected,
            not_selected,
            visited,
        };
        assert_eq!(style(lines).words(), expected, "{lines}");
    }
}

#[test]
fn sample_balloons_get_their_intended_looks() {
    let only_text = |text| paint(None, None, None, Some(text));
    let lined = |text, line| paint(None, None, fixed(line), Some(text));
    let rows = [
        (
            "emo2",
            "anchor.font.color,180,40,40;anchor.pen.color,180,40,40;cursor.style,square;\
             cursor.brush.color,105,25,25;cursor.pen.color,65,0,0;cursor.font.color,255,255,255",
            BLACK,
            [
                lined((180, 40, 40), (180, 40, 40)),
                only_text((180, 40, 40)),
                only_text((120, 26, 26)),
            ],
        ),
        (
            "StayseeBalloon",
            "anchor.font.color,0,80,180;cursor.style,square;cursor.brush.color,192,214,242;\
             cursor.pen.color,162,184,212;cursor.font.color,0,20,50",
            (0, 40, 100),
            [
                lined((0, 80, 180), (0, 80, 180)),
                only_text((0, 80, 180)),
                only_text((0, 66, 153)),
            ],
        ),
        (
            "claudia",
            "anchor.style,underline;anchor.font.color,140,59,31;anchor.pen.color,185,141,74;\
             anchor.notselect.style,underline;anchor.notselect.font.color,140,59,31;\
             anchor.notselect.pen.color,231,211,168;anchor.visited.style,underline;\
             anchor.visited.font.color,107,78,61;anchor.visited.pen.color,227,210,179;\
             cursor.style,square;cursor.brush.color,231,211,168;cursor.pen.color,180,83,47;\
             cursor.font.color,58,36,25",
            (58, 36, 25),
            [
                lined((140, 59, 31), (185, 141, 74)),
                lined((140, 59, 31), (231, 211, 168)),
                lined((107, 78, 61), (227, 210, 179)),
            ],
        ),
    ];
    for (name, lines, plain, expected) in rows {
        let model = model(lines);
        let choice = ResolvedChoiceStyle::resolve(model.cursor(), model.cursor_notselect(), plain);
        let style = AnchorStyle::resolve(model.anchor(), choice.selected, plain);
        let paints = PAINT_STATES.map(|state| style.paint(state, &script(""), &[plain]));
        assert_eq!(paints, expected, "{name}");
    }
}
