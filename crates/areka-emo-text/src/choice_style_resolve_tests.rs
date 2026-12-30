// ── 選択肢の印の定義の値（ResolvedChoiceStyle::resolve / cursor_text） ──
//
// 書かれていない項目の値の期待は ukadoc の `cursor.*`・`cursor.notselect.*` の既定から書く。
// 既定と違うのは、描画方法（既定 notmaskpen を none で描く）と文字の色（元の色のまま）。

use super::test_support::span;
use super::*;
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
        for (hover, expected) in [
            (None, [plain, plain]),
            (Some(0), [kept, plain]),
            (Some(1), [plain, kept]),
        ] {
            let paints = choice_paints(&spans, hover, &style);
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

/// 取り出し口は ROP 系の `blendmethod` と下線系の `style` の元の値を返す。
#[test]
fn cursor_fallback_returns_rop_blendmethod_and_underline_style() {
    assert_eq!(
        CursorFallback::of(&styled(Some("square"), Some("mergepennot"))),
        CursorFallback {
            blendmethod: Some("mergepennot".to_string()),
            underline_style: None,
            unknown_style: None,
        }
    );
    assert_eq!(
        CursorFallback::of(&styled(Some("underline"), None)),
        CursorFallback {
            blendmethod: None,
            underline_style: Some("underline".to_string()),
            unknown_style: None,
        }
    );
    assert_eq!(
        CursorFallback::of(&styled(Some("square+underline"), None)),
        CursorFallback {
            blendmethod: None,
            underline_style: Some("square+underline".to_string()),
            unknown_style: None,
        }
    );
}

/// 下線系の `style` は大小を問わない（ukadoc の値と大小だけ違う `UNDERLINE`・`Square+Underline` も
/// 下線系として返し、正典に無い値の側へは落とさない）。
#[test]
fn cursor_fallback_matches_underline_style_ignoring_case() {
    for style in ["UNDERLINE", "Square+Underline"] {
        assert_eq!(
            CursorFallback::of(&styled(Some(style), None)),
            CursorFallback {
                blendmethod: None,
                underline_style: Some(style.to_string()),
                unknown_style: None,
            },
            "{style}"
        );
    }
}

/// `blendmethod` が `none`（大小無視）・未指定、`style` が `square`・未指定・`none` では縮退の値は無し。
#[test]
fn cursor_fallback_is_empty_for_none_unspecified_and_square() {
    for c in [
        styled(Some("square"), Some("none")),
        styled(Some("square"), Some("NONE")),
        styled(Some("square"), None),
        styled(None, None),
        styled(Some("none"), None),
        styled(Some("SQUARE"), None),
        // `none` も大小無視で正典。
        styled(Some("NONE"), None),
        BalloonCursor::default(),
    ] {
        assert_eq!(CursorFallback::of(&c), CursorFallback::default(), "{c:?}");
    }
}

// ══ 正典の 4 つでない style は元の値を返す ══

/// 正典の 4 つのどれでもない `style` は元の値を返す（描く形は既定の square）。綴り誤りの `squre` の
/// ほか、`underline` を含むだけの `squareunderline`（`+` の抜け）・`underlined` も下線系に数えない。
#[test]
fn cursor_fallback_returns_unknown_style() {
    for style in ["squre", "squareunderline", "underlined"] {
        let c = styled(Some(style), None);
        assert_eq!(
            CursorFallback::of(&c),
            CursorFallback {
                blendmethod: None,
                underline_style: None,
                unknown_style: Some(style.to_string()),
            }
        );
        let style = ResolvedChoiceStyle::resolve(&c, &c, (0, 0, 0));
        assert_eq!(
            (style.selected.shape, style.not_selected.shape),
            (Square, NoShape)
        );
    }
}
