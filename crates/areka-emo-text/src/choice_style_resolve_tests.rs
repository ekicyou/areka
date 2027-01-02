// ── 選択肢の印の定義の値（ResolvedChoiceStyle::resolve / cursor_text） ──
//
// 書かれていない項目の値の期待は ukadoc の `cursor.*`・`cursor.notselect.*` の既定から書く。
// 既定と違うのは、描画方法（既定 notmaskpen を none で描く）と文字の色（元の色のまま）。

use super::test_support::{plain_paints, span};
use super::*;
use crate::color::MarkerPen;
use crate::color::MarkerShape::{None as NoShape, Square, SquareUnderline, Underline};
use areka_parsers::balloon::{BalloonCursor, BalloonModel, CursorColor, parse_str};
use log_capture_kit::capture;

/// cursor 全体を組む簡易ビルダ。
fn cursor(
    style: Option<&str>,
    brush: (Option<u8>, Option<u8>, Option<u8>),
    font: (Option<u8>, Option<u8>, Option<u8>),
    blend: Option<&str>,
) -> BalloonCursor {
    BalloonCursor::new(
        style.map(str::to_string),
        CursorColor::new(brush.0, brush.1, brush.2),
        CursorColor::new(None, None, None),
        CursorColor::new(font.0, font.1, font.2),
        blend.map(str::to_string),
    )
}

/// 普通の文字の色。
const PLAIN: Rgb = (1, 2, 3);

/// 選択中の指定が 1 つも無いときの、反転の印。
const INVERTING: MarkerDef = MarkerDef {
    shape: Square,
    brush: PLAIN,
    font: MarkerFont::OnFill((254, 253, 252)),
    pen: PLAIN,
    method: MarkerMethod::Plain,
};

/// 非選択中の指定が 1 つも無いときの印。
const IDLE: MarkerDef = MarkerDef {
    shape: NoShape,
    brush: PLAIN,
    font: MarkerFont::Original,
    pen: PLAIN,
    method: MarkerMethod::Plain,
};

/// 定義の行（`;` 区切り）を本番の読み手で読む。`color.名前,R,G,B` は 3 成分の行の略記。
fn model(lines: &str) -> BalloonModel {
    parse_str(&descript(lines), None)
}

fn descript(lines: &str) -> String {
    let mut out = String::new();
    for line in lines.split(';').filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split(',').collect();
        match fields[..] {
            [key, r, g, b] => {
                for (component, value) in [("r", r), ("g", g), ("b", b)] {
                    out += &format!("{key}.{component},{value}\n");
                }
            }
            _ => out += &format!("{line}\n"),
        }
    }
    out
}

fn resolve(model: &BalloonModel, font_color: Rgb) -> ResolvedChoiceStyle {
    ResolvedChoiceStyle::resolve(model.cursor(), model.cursor_notselect(), font_color)
}

fn def(shape: MarkerShape, brush: Rgb, font: MarkerFont, pen: Rgb) -> MarkerDef {
    MarkerDef {
        shape,
        brush,
        font,
        pen,
        method: MarkerMethod::Plain,
    }
}

/// 選択中: 書かれた項目を採り、書かれていない項目と色の欠けた成分を埋める。非選択中は動かない。
#[test]
fn selected_definition_fills_the_unwritten_items() {
    use MarkerFont::{Fixed, Original};
    const OLIVE: Rgb = (127, 127, 0);
    let olive = |shape| def(shape, OLIVE, Original, OLIVE);
    let with_method = |method| MarkerDef {
        method,
        ..olive(Square)
    };
    let full = "cursor.brush.color,10,20,30;cursor.font.color,40,50,60;cursor.pen.color,70,80,90";
    let written = |shape| def(shape, (10, 20, 30), Fixed((40, 50, 60)), (70, 80, 90));
    let cases = [
        ("", INVERTING),
        // 1 項目だけ書いても反転の印ではない。
        ("cursor.style,square", olive(Square)),
        ("cursor.style,none", olive(NoShape)),
        ("cursor.style,NONE", olive(NoShape)),
        ("cursor.style,underline", olive(Underline)),
        ("cursor.style,Square+Underline", olive(SquareUnderline)),
        ("cursor.style,squre", olive(Square)),
        ("cursor.blendmethod,none", olive(Square)),
        ("cursor.blendmethod,copypen", olive(Square)),
        ("cursor.blendmethod,xor", olive(Square)),
        ("cursor.blendmethod,BLACK", with_method(MarkerMethod::Black)),
        ("cursor.blendmethod,White", with_method(MarkerMethod::White)),
        (
            "cursor.blendmethod,notcopypen",
            with_method(MarkerMethod::Inverted),
        ),
        ("cursor.blendmethod,nop", with_method(MarkerMethod::Nop)),
        (
            "cursor.blendmethod,MergePenNot",
            with_method(MarkerMethod::Fallback),
        ),
        // 塗りの欠けた成分は 127,127,0、線は決まった塗りに従う。
        (
            "cursor.brush.color.g,50",
            def(Square, (127, 50, 0), Original, (127, 50, 0)),
        ),
        // 文字の欠けた成分は普通の文字の色。線の欠けた成分は、書かれた文字の成分か塗り。
        (
            "cursor.font.color.r,200",
            def(Square, OLIVE, Fixed((200, 2, 3)), (200, 127, 0)),
        ),
        (
            "cursor.pen.color.g,9;cursor.font.color,40,50,60",
            def(Square, OLIVE, Fixed((40, 50, 60)), (40, 9, 60)),
        ),
        (
            "cursor.pen.color.b,9;cursor.brush.color,10,20,30",
            def(Square, (10, 20, 30), Original, (10, 20, 9)),
        ),
        (full, written(Square)),
        (&format!("cursor.style,none;{full}"), written(NoShape)),
    ];
    for (lines, expected) in cases {
        let style = resolve(&model(lines), PLAIN);
        assert_eq!(style.selected, expected, "{lines}");
        assert_eq!(style.not_selected, IDLE, "{lines}");
    }
}

/// 非選択中: 形状の既定は無し、色の欠けた成分は普通の文字の色。選択中は反転の印のまま。
#[test]
fn not_selected_definition_fills_the_unwritten_items() {
    use MarkerFont::{Fixed, Original};
    let cases = [
        (
            "cursor.notselect.style,square",
            def(Square, PLAIN, Original, PLAIN),
        ),
        (
            "cursor.notselect.style,UNDERLINE",
            def(Underline, PLAIN, Original, PLAIN),
        ),
        ("cursor.notselect.style,squre", IDLE),
        (
            "cursor.notselect.brush.color.r,9",
            def(NoShape, (9, 2, 3), Original, PLAIN),
        ),
        (
            "cursor.notselect.pen.color.g,9",
            def(NoShape, PLAIN, Original, (1, 9, 3)),
        ),
        // 線は、書かれた文字の色に従わない。
        (
            "cursor.notselect.font.color.b,9",
            def(NoShape, PLAIN, Fixed((1, 2, 9)), PLAIN),
        ),
    ];
    for (lines, expected) in cases {
        let style = resolve(&model(lines), PLAIN);
        assert_eq!(style.not_selected, expected, "{lines}");
        assert_eq!(style.selected, INVERTING, "{lines}");
    }
}

/// 面ごとの設定ファイルの値が、`descript.txt` の値より優先する。
#[test]
fn face_file_overrides_the_definition() {
    let base = descript("cursor.style,square;cursor.notselect.style,square");
    let face = descript("cursor.style,underline;cursor.notselect.font.color.r,9");
    let style = resolve(&parse_str(&base, Some(&face)), PLAIN);
    assert_eq!(style.selected.shape, Underline);
    assert_eq!(
        (style.not_selected.shape, style.not_selected.font),
        (Square, MarkerFont::Fixed((9, 2, 3)))
    );
}

/// 選択肢の文字の色の語は、それぞれの状態の定義の色を引き、決めていない状態では普通の文字の色を引く。
#[test]
fn cursor_text_takes_each_definition() {
    let idle = "cursor.notselect.font.color,7,8,9";
    let selected = "cursor.font.color,4,5,6";
    for (lines, expected) in [
        ("", ((254, 253, 252), PLAIN)),
        (idle, ((254, 253, 252), (7, 8, 9))),
        ("cursor.style,square", (PLAIN, PLAIN)),
        (selected, ((4, 5, 6), PLAIN)),
        (
            &format!("cursor.style,none;{selected};{idle}"),
            ((4, 5, 6), (7, 8, 9)),
        ),
    ] {
        let CursorText {
            selected,
            not_selected,
        } = resolve(&model(lines), PLAIN).cursor_text(PLAIN);
        assert_eq!((selected, not_selected), expected, "{lines}");
    }
}

/// 塗りと文字の色だけを持っていた頃の規則が返した（塗り, 文字）の表と、同じ定義の描く結果が一致する。
///
/// 表に在るのは、線の色が塗りと同じで、選択中の色が全部書かれているか 1 つも無く、非選択中の指定も
/// 下線も無い定義——印の指定が増えても見た目の変わらない定義——だけである。
#[test]
fn unchanged_definitions_keep_the_recorded_fill_and_text() {
    const FULL: &str =
        "cursor.brush.color,105,25,25;cursor.pen.color,105,25,25;cursor.font.color,255,255,255";
    const KEPT: Option<(Rgb, Rgb)> = Some(((105, 25, 25), (255, 255, 255)));
    let full = |head: &str| format!("{head};{FULL}");
    let cases = [
        (String::new(), Some(((0, 0, 0), (255, 255, 255)))),
        (
            "font.color,10,20,30".to_string(),
            Some(((10, 20, 30), (245, 235, 225))),
        ),
        (
            "font.color.r,30".to_string(),
            Some(((30, 0, 0), (225, 255, 255))),
        ),
        (full(""), KEPT),
        (full("font.color,10,20,30"), KEPT),
        (full("cursor.style,square"), KEPT),
        (full("cursor.style,SQUARE"), KEPT),
        (full("cursor.style,squre"), KEPT),
        (full("cursor.blendmethod,none"), KEPT),
        (full("cursor.blendmethod,copypen"), KEPT),
        (full("cursor.blendmethod,mergepennot"), KEPT),
        (full("cursor.blendmethod,notmaskpen"), KEPT),
        (full("cursor.blendmethod,xor"), KEPT),
        ("cursor.style,none".to_string(), None),
        ("cursor.style,NONE".to_string(), None),
        (
            "cursor.style,none;cursor.brush.color,105,25,25;cursor.pen.color,1,2,3".to_string(),
            None,
        ),
    ];
    let choice = span(0, 0..1);
    let anchor = ChoiceSpan {
        kind: SpanKind::Anchor,
        ..span(1, 1..2)
    };
    let spans = [choice, anchor];
    for (lines, recorded) in cases {
        let model = model(&lines);
        let c = model.font().color();
        let font_color = color_or(CursorColor::new(c.r(), c.g(), c.b()), (0, 0, 0));
        let style = resolve(&model, font_color);
        let kept = ChoicePaint {
            fill: recorded.map(|(fill, _)| fill),
            text: recorded.map(|(_, text)| text),
            frame: None,
            underline: None,
        };
        let plain = ChoicePaint::default();
        let lined = |paint| ChoicePaint {
            underline: Some(MarkerPen::Glyph),
            ..paint
        };
        for (hover, expected) in [
            (None, [plain, lined(plain)]),
            (Some(0), [kept, lined(plain)]),
            (Some(1), [plain, lined(kept)]),
        ] {
            let paints = plain_paints(&spans, hover, &style);
            assert_eq!(paints, expected, "{lines} {hover:?}");
        }
        assert_eq!(
            style.cursor_text(font_color).selected,
            recorded.map_or(font_color, |(_, text)| text),
            "{lines}"
        );
    }
}

// ══ resolve は記録を出さず、縮退の値は取り出し口が返す ══

/// 白抜きの fixture 色で `style`・`blendmethod` だけを替えた cursor。
fn styled(style: Option<&str>, blend: Option<&str>) -> BalloonCursor {
    cursor(
        style,
        (Some(105), Some(25), Some(25)),
        (Some(255), Some(255), Some(255)),
        blend,
    )
}

/// 縮退する描画方法・下線の形・知らない値のどれでも、resolve は記録を出さない
/// （解き直し 1 回で 2 度呼ばれるので、警告は登録の側が出す）。
#[test]
fn resolve_writes_no_record() {
    for c in [
        styled(Some("square"), Some("mergepennot")),
        styled(Some("underline"), None),
        styled(Some("square+underline"), Some("xor")),
        styled(Some("square"), Some("notmaskpen")),
        styled(Some("squre"), Some("none")),
    ] {
        let (_, events) = capture(|| ResolvedChoiceStyle::resolve(&c, &c, PLAIN));
        assert!(
            events.is_empty(),
            "resolve は記録を出さない: {c:?} → {events:?}"
        );
    }
}

/// 選択中と非選択中の `cursor.style` と `cursor.blendmethod` だけを書いた定義の、返る (key, value, reason)。
fn fallbacks_of(
    style: Option<&str>,
    notselect_style: Option<&str>,
    blend: Option<&str>,
) -> Vec<(&'static str, String, &'static str)> {
    let model = parse_str("", None)
        .with_cursor(styled(style, blend))
        .with_cursor_notselect(styled(notselect_style, None));
    marker_fallbacks(&model)
        .into_iter()
        .map(|it| (it.key, it.value, it.reason))
        .collect()
}

/// 正典の 4 つのどれでもない形状は、状態ごとに元の値で返る（描く形は書かれていないときの形）。
#[test]
fn marker_fallbacks_name_unknown_shapes_of_both_states() {
    for style in ["squre", "squareunderline", "Underlined"] {
        assert_eq!(
            fallbacks_of(Some(style), Some(style), None),
            [
                (
                    "cursor.style",
                    style.to_string(),
                    REASON_UNKNOWN_DEFINED_SHAPE
                ),
                (
                    "cursor.notselect.style",
                    style.to_string(),
                    REASON_UNKNOWN_DEFINED_SHAPE
                ),
            ]
        );
        let c = styled(Some(style), None);
        let style = ResolvedChoiceStyle::resolve(&c, &c, (0, 0, 0));
        assert_eq!(
            (style.selected.shape, style.not_selected.shape),
            (Square, NoShape)
        );
    }
}

/// 背景の色が要る 11 個は縮退、17 個の名前に無い値は知らない値として返る（形状に関わらない）。
#[test]
fn marker_fallbacks_name_degrading_and_unknown_methods() {
    let degrading = [
        "notmergepen",
        "masknotpen",
        "maskpennot",
        "not",
        "xorpen",
        "notmaskpen",
        "maskpen",
        "notxorpen",
        "mergenotpen",
        "MergePenNot",
        "mergepen",
    ];
    for (methods, reason) in [
        (&degrading[..], REASON_METHOD_NEEDS_BACKGROUND),
        (&["xor", "r2_black"][..], REASON_UNKNOWN_DEFINED_METHOD),
    ] {
        for method in methods {
            assert_eq!(
                fallbacks_of(Some("underline"), None, Some(method)),
                [("cursor.blendmethod", method.to_string(), reason)]
            );
        }
    }
}

/// アンカーは 3 状態の形状と、1 つの描画方法を見る。
#[test]
fn marker_fallbacks_name_anchor_keys() {
    let keys = |lines: &str| -> Vec<(&'static str, String)> {
        marker_fallbacks(&parse_str(lines, None))
            .into_iter()
            .map(|it| (it.key, it.value))
            .collect()
    };
    assert_eq!(
        keys(
            "anchor.style,a\nanchor.notselect.style,b\nanchor.visited.style,c\nanchor.blendmethod,xor\n"
        ),
        [
            ("anchor.style", "a"),
            ("anchor.notselect.style", "b"),
            ("anchor.visited.style", "c"),
            ("anchor.blendmethod", "xor"),
        ]
        .map(|(key, value)| (key, value.to_string()))
    );
    assert_eq!(
        keys(
            "anchor.style,SQUARE\nanchor.notselect.style,None\nanchor.visited.style,Underline\nanchor.blendmethod,NOP\n"
        ),
        []
    );
}

/// 定義の値は大小を問わないので、理由に小文字の決まりを書かない。
#[test]
fn defined_value_reasons_do_not_ask_for_lowercase() {
    for (_, value, reason) in fallbacks_of(Some("Squre"), Some("Squre"), Some("Xor")) {
        assert!(!reason.contains("小文字"), "{value}: {reason}");
    }
}

/// 定義のとおりに描ける値（大小無視）と未指定は何も返さない。
#[test]
fn marker_fallbacks_are_empty_for_drawable_values() {
    for shape in ["square", "UNDERLINE", "Square+Underline", "NONE"] {
        assert_eq!(fallbacks_of(Some(shape), Some(shape), None), [], "{shape}");
    }
    for method in ["none", "copypen", "black", "White", "notcopypen", "nop"] {
        assert_eq!(fallbacks_of(None, None, Some(method)), [], "{method}");
    }
}
