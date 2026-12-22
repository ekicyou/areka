use windows_reactor::RichTextRun;

use super::*;
use crate::api::{BlockBody, BlockImage, CellAlign};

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

fn shown(blocks: &[Block], zoom: usize) -> String {
    format!("{:?}", stack(blocks, zoom))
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
        block(BlockBody::Image(BlockImage {
            bytes: Vec::new().into(),
            width: 1,
            name: "絵".to_string(),
            fallback: "代わり".to_string(),
            source: "a.png".to_string(),
        })),
        block(BlockBody::Code("code".to_string())),
        block(BlockBody::Table {
            aligns: vec![CellAlign::Left; 2],
            rows: vec![vec![vec![text("左")], vec![text("右")]]],
        }),
        block(BlockBody::Link {
            text: "配布元".to_string(),
            url: "https://example.com/".to_string(),
        }),
    ]
}

#[test]
fn blocks_are_stacked_in_order() {
    let view = shown(&mixed(), ZOOM_100);
    let places: Vec<usize> = ["見出し", "代わり", "code", "左", "右", "配布元"]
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
