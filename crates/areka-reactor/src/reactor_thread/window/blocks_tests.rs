use std::cell::RefCell;

use super::*;
use crate::api::BlockImage;

const ZOOM_100: usize = 2;
const ZOOM_200: usize = 5;

fn block(body: BlockBody) -> Block {
    Block {
        depth: 0,
        quoted: false,
        heading: 0,
        marker: String::new(),
        body,
    }
}

fn run(text: &str, bold: bool, italic: bool) -> TextRun {
    TextRun {
        text: text.to_string(),
        bold,
        italic,
    }
}

fn text(text: &str) -> Block {
    block(BlockBody::Text(vec![run(text, false, false)]))
}

/// 組んだ部品の字と、部品に渡した知らせ。
fn drawn(blocks: &[Block], zoom: usize, failed: &[(usize, &str)]) -> (String, Vec<Message>) {
    let messages = RefCell::new(Vec::new());
    let failed = failed
        .iter()
        .map(|(tab, source)| (*tab, source.to_string()))
        .collect();
    let drawing = Drawing {
        tab: 1,
        zoom,
        bold: false,
        failed: &failed,
        message: &|message| {
            messages.borrow_mut().push(message);
            Callback::new(|()| {})
        },
    };
    let view = format!("{:?}", stack(blocks, CellAlign::Left, drawing));
    (view, messages.into_inner())
}

fn shown(blocks: &[Block], zoom: usize) -> String {
    drawn(blocks, zoom, &[]).0
}

/// 組んだ部品の数。
fn parts(view: &str) -> usize {
    view.matches("Declaration { kind: ").count()
}

fn table(aligns: Vec<CellAlign>, rows: Vec<Vec<Vec<Block>>>) -> Block {
    block(BlockBody::Table { aligns, rows })
}

fn link(text: &str, url: &str) -> Block {
    block(BlockBody::Link {
        text: text.to_string(),
        url: url.to_string(),
    })
}

fn image() -> Block {
    block(BlockBody::Image(BlockImage {
        bytes: vec![0; 7].into(),
        width: 120,
        name: "絵".to_string(),
        fallback: "代わり".to_string(),
        source: "a.png".to_string(),
    }))
}

fn assert_has(view: &str, parts: &[&str]) {
    for part in parts {
        assert!(view.contains(part), "{part} is missing: {view}");
    }
}

#[test]
fn headings_shrink_to_the_third_and_stay_larger_than_text() {
    let sizes: Vec<f64> = (0..=6).map(font_size).collect();
    let [body, first, second, third, rest @ ..] = sizes.as_slice() else {
        panic!("{sizes:?}");
    };
    assert!(first > second && second > third, "{sizes:?}");
    for size in rest {
        assert!(third >= size && size > body, "{sizes:?}");
    }
    assert_eq!(font_size(7), font_size(6));
}

#[test]
fn text_is_split_at_bold_italic_and_line_breaks() {
    let piece = |text: &str, is_bold, is_italic| {
        RichTextInline::Run(RichTextRun {
            text: text.to_string(),
            is_bold,
            is_italic,
        })
    };
    let runs = [
        run("前\n", false, false),
        run("太い\n\n字", true, false),
        run("斜め", false, true),
        run("両方", true, true),
    ];
    assert_eq!(
        inlines(&runs, false),
        [
            piece("前", false, false),
            RichTextInline::LineBreak,
            piece("太い", true, false),
            RichTextInline::LineBreak,
            RichTextInline::LineBreak,
            piece("字", true, false),
            piece("斜め", false, true),
            piece("両方", true, true),
        ]
    );
}

#[test]
fn a_heading_is_bold_throughout_and_keeps_its_italic() {
    let runs = [run("題", false, false), run("名", false, true)];
    let bold: Vec<(bool, bool)> = inlines(&runs, true)
        .into_iter()
        .map(|inline| match inline {
            RichTextInline::Run(run) => (run.is_bold, run.is_italic),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(bold, [(true, false), (true, true)]);
}

#[test]
fn a_heading_carries_its_level_and_text_does_not() {
    for heading in 1..=6 {
        let view = shown(
            &[Block {
                heading,
                ..text("題")
            }],
            ZOOM_100,
        );
        assert_has(
            &view,
            &[
                "RichTextBlock",
                "AutomationHeadingLevel",
                &format!("Level{heading}"),
            ],
        );
    }
    assert!(!shown(&[text("文")], ZOOM_100).contains("AutomationHeadingLevel"));
}

#[test]
fn text_and_code_can_be_selected_and_wrap() {
    for body in [
        BlockBody::Text(vec![run("文", false, false)]),
        BlockBody::Code("文".to_string()),
    ] {
        let view = shown(&[block(body)], ZOOM_100);
        assert_has(&view, &["IsTextSelectionEnabled", "TextWrapping"]);
    }
}

#[test]
fn code_keeps_its_spaces_in_a_fixed_width_font_on_a_background() {
    let view = shown(&[block(BlockBody::Code("a  b\n c".to_string()))], ZOOM_100);
    assert_has(
        &view,
        &[
            r"a  b\n c",
            "Consolas, MS Gothic",
            "Background",
            &format!("{FILL:?}"),
        ],
    );
}

#[test]
fn the_zoom_scales_the_letters_and_not_the_indent() {
    let item = Block {
        depth: 3,
        ..text("文")
    };
    let (normal, double) = (
        shown(std::slice::from_ref(&item), ZOOM_100),
        shown(&[item], ZOOM_200),
    );
    assert_has(&normal, &["F64(14.0)", "left: 60.0"]);
    assert_has(&double, &["F64(28.0)", "left: 60.0"]);
}

#[test]
fn a_marker_takes_the_last_step_of_the_indent() {
    let item = Block {
        depth: 2,
        marker: "3.".to_string(),
        ..text("文")
    };
    let view = shown(&[item], ZOOM_200);
    assert_has(
        &view,
        &["Grid", "\"3.\"", "MinWidth", "F64(20.0)", "left: 20.0"],
    );
    assert!(!shown(&[text("文")], ZOOM_100).contains("MinWidth"));
}

#[test]
fn a_quote_has_a_left_line_and_its_text_keeps_the_indent() {
    let quoted = Block {
        depth: 1,
        quoted: true,
        ..text("文")
    };
    let view = shown(&[quoted], ZOOM_100);
    assert_has(
        &view,
        &[
            "BorderBrush",
            &format!("{LINE:?}"),
            "left: 3.0",
            "left: 17.0",
        ],
    );
    assert!(!shown(&[text("文")], ZOOM_100).contains("BorderBrush"));
}

#[test]
fn a_rule_is_a_line_one_unit_high() {
    let view = shown(&[block(BlockBody::Rule)], ZOOM_200);
    assert_has(&view, &["Height", "F64(1.0)", &format!("{LINE:?}")]);
}

fn mixed() -> Vec<Block> {
    vec![
        text("見出し"),
        block(BlockBody::Rule),
        image(),
        block(BlockBody::Code("code".to_string())),
        table(
            vec![CellAlign::Left; 2],
            vec![vec![vec![text("左")], vec![text("右")]]],
        ),
        link("配布元", "https://example.com/"),
    ]
}

#[test]
fn blocks_are_stacked_in_order() {
    let view = shown(&mixed(), ZOOM_100);
    let places: Vec<usize> = ["見出し", "\"絵\"", "code", "左", "右", "配布元"]
        .iter()
        .map(|part| {
            view.find(part)
                .unwrap_or_else(|| panic!("{part} is missing: {view}"))
        })
        .collect();
    assert!(places.is_sorted(), "{places:?}");
}

#[test]
fn the_size_counts_only_text_and_code() {
    assert_eq!(text_bytes(&mixed()), "見出しcode左右".len());
    assert_eq!(text_bytes(&[]), 0);
}

#[test]
fn column_widths_follow_the_longest_cell_within_4_to_40() {
    let long = "長".repeat(41);
    let rows = vec![
        vec![
            vec![text("項")],
            vec![text("十字までのマスです。")],
            vec![],
            vec![text("短い")],
        ],
        vec![
            vec![text("目")],
            vec![text("短い")],
            vec![text(&long)],
            vec![text("前の文"), link("の後のリンク", "https://example.com/")],
        ],
    ];
    assert_eq!(column_widths(4, &rows), [4.0, 10.0, 40.0, 9.0]);
    assert_eq!(column_widths(2, &[]), [4.0, 4.0]);
}

#[test]
fn a_table_is_a_grid_with_its_header_row_on_a_background() {
    let row = |left: &str, right: &str| vec![vec![text(left)], vec![text(right)]];
    let view = shown(
        &[table(
            vec![CellAlign::Left; 2],
            vec![row("項目", "十字までのマスです。"), row("一", "二")],
        )],
        ZOOM_100,
    );
    assert_has(&view, &["Star(4.0)", "Star(10.0)", "GridRow", "GridColumn"]);
    let fill = format!("{FILL:?}");
    assert_eq!(view.matches(&fill).count(), 2, "{view}");
    assert!(view.rfind(&fill) < view.find("\"一\""), "{view}");
}

#[test]
fn a_column_puts_its_blocks_at_the_side_it_asks_for() {
    for (align, side) in [
        (CellAlign::Left, None),
        (CellAlign::Center, Some("\"Center\"")),
        (CellAlign::Right, Some("\"Right\"")),
    ] {
        let view = shown(
            &[table(vec![align], vec![vec![vec![text("文"), text("文")]]])],
            ZOOM_100,
        );
        match side {
            Some(side) => assert_eq!(view.matches(side).count(), 2, "{view}"),
            None => assert!(!view.contains("HorizontalAlignment"), "{view}"),
        }
    }
}

#[test]
fn an_image_keeps_its_shape_and_grows_only_with_the_zoom() {
    let (view, messages) = drawn(&[image()], ZOOM_200, &[(0, "a.png"), (1, "b.png")]);
    assert_has(
        &view,
        &[
            "kind: Image",
            "EncodedImage { len: 7 }",
            "\"Uniform\"",
            "MaxWidth",
            "F64(240.0)",
            "AutomationName",
            "\"絵\"",
            "ImageFailed",
        ],
    );
    assert!(!view.contains("代わり"), "{view}");
    assert_eq!(messages, [Message::ImageFailed(1, "a.png".to_string())]);
    assert_has(&shown(&[image()], ZOOM_100), &["F64(120.0)"]);
}

#[test]
fn a_failed_image_gives_way_to_its_fallback_text() {
    let (view, messages) = drawn(&[image()], ZOOM_100, &[(1, "a.png")]);
    assert_has(&view, &["代わり"]);
    assert!(!view.contains("kind: Image"), "{view}");
    assert_eq!(messages, []);
}

#[test]
fn a_link_hands_back_its_url_and_never_gives_it_to_the_library() {
    let url = "https://example.com/?a=1&b=%20#c";
    let (view, messages) = drawn(&[link("配布元（URL）", url)], ZOOM_200, &[]);
    assert_has(
        &view,
        &[
            "kind: HyperlinkButton",
            "Click",
            "AutomationName",
            "TextWrapping",
            "F64(28.0)",
        ],
    );
    assert_eq!(view.matches("配布元（URL）").count(), 2, "{view}");
    assert!(
        !view.contains("NavigateUri") && !view.contains(url),
        "{view}"
    );
    assert_eq!(messages, [Message::LinkPressed(url.to_string())]);
}

#[test]
fn a_link_as_a_heading_looks_and_reads_as_one() {
    let heading = Block {
        heading: 2,
        ..link("配布元", "https://example.com/")
    };
    assert_has(
        &shown(&[heading], ZOOM_100),
        &["F64(22.0)", "FontWeight", "Level2"],
    );
    let plain = shown(&[link("配布元", "https://example.com/")], ZOOM_100);
    assert!(!plain.contains("FontWeight"), "{plain}");
}

#[test]
fn links_and_failed_images_are_bold_only_in_the_header_row_of_a_table() {
    for cell in [link("配布元", "https://example.com/"), image()] {
        // One bold label with the header row alone, and still one with a second row.
        for rows in [1, 2] {
            let rows = vec![vec![vec![cell.clone()]]; rows];
            let table = table(vec![CellAlign::Left], rows);
            let (view, _) = drawn(&[table], ZOOM_100, &[(1, "a.png")]);
            assert_eq!(view.matches("id: FontWeight,").count(), 1, "{view}");
            assert!(!view.contains("AutomationHeadingLevel"), "{view}");
        }
    }
}

#[test]
fn a_link_lines_up_with_the_text_on_both_sides() {
    let view = shown(&[link("配布元", "https://example.com/")], ZOOM_100);
    assert_has(&view, &["left: -12.0", "right: -12.0"]);
}

#[test]
fn one_block_never_takes_more_than_nine_parts() {
    // The surrounding stack is not part of a block.
    let count = |block: Block| parts(&shown(&[block], ZOOM_100)) - 1;
    let in_list = |block: Block| Block {
        depth: 1,
        marker: "•".to_string(),
        ..block
    };
    let deepest = table(
        vec![CellAlign::Left],
        vec![vec![vec![link("a", "https://example.com/")]]],
    );
    assert_eq!(count(in_list(deepest)), 9);
    let counts: Vec<usize> = [
        text("文"),
        block(BlockBody::Rule),
        image(),
        block(BlockBody::Code("code".to_string())),
        link("a", "https://example.com/"),
    ]
    .into_iter()
    .map(|block| count(in_list(block)))
    .collect();
    assert_eq!(counts, [4, 4, 4, 5, 5]);
}
