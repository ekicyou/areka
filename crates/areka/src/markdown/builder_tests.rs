//! 出来事から組んだ塊の列のテスト。入口と同じ支度を通してから読む。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use areka_reactor::{Block, BlockBody, BlockImage, CellAlign, TextRun};
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::super::{Converted, MARK, MAX_TEXT_BYTES, convert, prepare};
use super::build;

fn converted_in(folder: &Path, markdown: &str) -> Converted {
    let (text, end, _) = prepare(markdown).expect("幅は上限の内");
    build(&text, folder, end)
}

/// 画像の 1 つも無いフォルダの説明書として読む。
fn converted(markdown: &str) -> Converted {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-folder");
    converted_in(&folder, markdown)
}

/// 塊を 1 つ 1 行の字にする。`段数`・引用の `>`・見出しの `#段`・`[記号]`・中身の順。
fn shown(markdown: &str) -> Vec<String> {
    converted(markdown).blocks.iter().map(block).collect()
}

fn shown_in(folder: &Path, markdown: &str) -> Vec<String> {
    let blocks = converted_in(folder, markdown).blocks;
    blocks.iter().map(block).collect()
}

/// `a.png` と `b.png` の在るフォルダ。
fn image_folder() -> (TempPath, PathBuf) {
    let tmp = TempPath::under_target("md-builder-images");
    let folder = tmp.path().to_path_buf();
    for name in ["a.png", "b.png"] {
        std::fs::write(folder.join(name), PNG).unwrap();
    }
    (tmp, folder)
}

/// 幅 3・高さ 2 の PNG の見出し。
pub(in super::super) const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x03\0\0\0\x02\x08\x06\0\0\0";

pub(in super::super) fn block(block: &Block) -> String {
    let mut out = block.depth.to_string();
    if block.quoted {
        out.push('>');
    }
    if block.heading > 0 {
        out += &format!("#{}", block.heading);
    }
    if !block.marker.is_empty() {
        out += &format!("[{}]", block.marker);
    }
    out.push(' ');
    out + &match &block.body {
        BlockBody::Text(runs) => runs.iter().map(run).collect(),
        BlockBody::Code(code) => format!("code:{code}"),
        BlockBody::Rule => "rule".to_owned(),
        BlockBody::Table { aligns, rows } => format!("table:{aligns:?} {}", table(rows)),
        BlockBody::Image(image) => format!("image:{}", image.name),
        BlockBody::Link { text, url } => {
            let same = text == url || text.ends_with(&format!("（{url}）"));
            assert!(same, "見えている行き先と違う: {text} {url}");
            format!("link:{text}")
        }
    }
}

/// 太字は `{b:…}`、斜体は `{i:…}`、両方は `{bi:…}`。
fn run(run: &TextRun) -> String {
    assert!(!run.text.is_empty(), "空の文を足さない");
    match (run.bold, run.italic) {
        (false, false) => run.text.clone(),
        (true, false) => format!("{{b:{}}}", run.text),
        (false, true) => format!("{{i:{}}}", run.text),
        (true, true) => format!("{{bi:{}}}", run.text),
    }
}

/// 行は ` / `、マスは `|`、マスの中の塊は `+` で区切る。
fn table(rows: &[Vec<Vec<Block>>]) -> String {
    let cell = |cell: &Vec<Block>| cell.iter().map(block).collect::<Vec<_>>().join("+");
    let row = |row: &Vec<Vec<Block>>| row.iter().map(cell).collect::<Vec<_>>().join("|");
    rows.iter().map(row).collect::<Vec<_>>().join(" / ")
}

#[test]
fn paragraphs_and_headings_come_in_order() {
    assert_eq!(
        shown("# 題\n\n文 1\n\n### 小**見**出し\n文 2\n\n下線\n===\n\n#\n\n###### 六"),
        [
            "0#1 {b:題}",
            "0 文 1",
            "0#3 {b:小見出し}",
            "0 文 2",
            "0#1 {b:下線}",
            "0#6 {b:六}",
        ]
    );
    assert!(shown("").is_empty());
}

#[test]
fn bold_and_italic_split_the_text() {
    assert_eq!(
        shown("前**太**中*斜***両***後 `a < *b*` &amp; ~~消~~"),
        ["0 前{b:太}中{i:斜}{b:両}*後 a < *b* & ~~消~~"]
    );
    assert_eq!(shown("***両***_斜_字_斜_字"), ["0 {bi:両}_斜_字_斜_字"]);
    assert_eq!(shown("**太*両*太**"), ["0 {b:太}{bi:両}{b:太}"]);
}

#[test]
fn bold_works_next_to_brackets_and_punctuation() {
    assert_eq!(shown("**「重要」**です"), ["0 {b:「重要」}です"]);
    assert_eq!(
        shown("**「重要」**です。これは**「別」**です"),
        ["0 {b:「重要」}です。これは{b:「別」}です"]
    );
    assert_eq!(shown(r"\**「重要」**"), ["0 **「重要」**"]);
    assert_eq!(shown("2 ** 3"), ["0 2 ** 3"]);
}

#[test]
fn stars_without_a_partner_come_out_as_they_do_now() {
    assert_eq!(
        shown("値は2**（a）です。**注意**です"),
        ["0 値は2{b:（a）です。}注意**です"]
    );
}

#[test]
fn text_that_was_only_a_mark_adds_no_run() {
    assert_eq!(shown("a**[l](u)**b"), ["0 a{b:l（u）}b"]);
}

#[test]
fn no_mark_is_left_anywhere() {
    let markdown = "a**「x**「\n\n`a**「`\n\n    a**「\n\n<p title=\"a**「\">\na**「\n</p>\n\n\
        a<b title=\"x**「y\">b</b>[^a**「x]\n\n[^a**「x]: 中**（\n\n|a**「|\n|-|\n|b**「|\n\n&#xFDD0;字";
    assert!(prepare(markdown).unwrap().0.contains(MARK));
    let result = converted(markdown);
    assert!(!format!("{:?}", result.blocks).contains("fdd0"));
    assert_eq!(
        shown(markdown),
        [
            "0 a{b:「x}「",
            "0 a**「",
            "0 code:a**「",
            "0 a**「",
            "0 ab[^a**「x]",
            "0 [^a**「x]: 中**（",
            "0 table:[Left] 0 {b:a**「} / 0 b**「",
            "0 字",
        ]
    );
}

#[test]
fn single_line_breaks_stay_line_breaks() {
    assert_eq!(
        shown("a\nb  \nc\\\nd<br>e\r\nf\rg"),
        ["0 a\nb\nc\nd\ne\nf\ng"]
    );
    assert_eq!(shown("**a\nb**"), ["0 {b:a\nb}"]);
}

#[test]
fn list_items_get_marks_and_numbers() {
    assert_eq!(shown("- a\n- b"), ["1[•] a", "1[•] b"]);
    assert_eq!(
        shown("7. a\n7. b\n\n文\n\n0) c"),
        ["1[7.] a", "1[8.] b", "0 文", "1[0.] c"]
    );
    assert_eq!(
        shown("999999999. a\n1. b"),
        ["1[999999999.] a", "1[1000000000.] b"]
    );
}

#[test]
fn check_boxes_replace_the_mark() {
    assert_eq!(
        shown("- [x] a\n- [ ] b\n- c\n\n1. [X] d\n\n2. [ ] e"),
        ["1[☑] a", "1[☐] b", "1[•] c", "1[☑] d", "1[☐] e"]
    );
}

#[test]
fn only_the_first_block_of_an_item_has_the_mark() {
    // 項目の間に空行が在っても無くても、同じ塊になる。
    let expected = ["1[•] a", "2[1.] b", "2[2.] c", "1[•] d"];
    assert_eq!(shown("- a\n  1. b\n  2. c\n- d"), expected);
    assert_eq!(shown("- a\n\n  1. b\n\n  2. c\n\n- d"), expected);
    assert_eq!(
        shown("- a\n\n  b\n\n      c\n\n  ---\n- # d"),
        ["1[•] a", "1 b", "1 code:c", "1 rule", "1#1[•] {b:d}"]
    );
}

#[test]
fn an_item_without_text_of_its_own_still_shows_its_mark() {
    assert_eq!(shown("-\n- a\n-"), ["1[•] ", "1[•] a", "1[•] "]);
    assert_eq!(
        shown("3. - a\n   - b\n4. c"),
        ["1[3.] ", "2[•] a", "2[•] b", "1[4.] c"]
    );
    assert_eq!(shown("- <!-- x -->"), ["1[•] "]);
}

#[test]
fn quotes_nest_with_lists() {
    assert_eq!(
        shown("> a\n>\n> > b\n>\n> c\n\nd"),
        ["1> a", "2> b", "1> c", "0 d"]
    );
    assert_eq!(
        shown("- a\n  > b\n  >\n  > c\n\n  d\n- > e"),
        ["1[•] a", "2> b", "2> c", "1 d", "2>[•] e"]
    );
    assert_eq!(
        shown("> - a\n>   - b\n>\n> ```\n> c\n> ```\n> # d\n> ---"),
        ["2>[•] a", "3>[•] b", "1> code:c", "1>#1 {b:d}", "1> rule"]
    );
}

#[test]
fn nesting_stops_at_sixteen_levels() {
    let list = |levels: usize| -> String {
        (0..levels)
            .map(|level| format!("{}- {level}\n", "  ".repeat(level)))
            .collect()
    };
    let sixteen = converted(&list(16));
    assert_eq!(sixteen.blocks[15].depth, 16);
    assert!(!sixteen.too_deep);

    let markdown = list(20) + "\n後";
    let twenty = converted(&markdown);
    let depths: Vec<u8> = twenty.blocks.iter().map(|block| block.depth).collect();
    let expected: Vec<u8> = (1..=16).chain([16; 4]).chain([0]).collect();
    assert_eq!(depths, expected);
    assert_eq!(shown(&markdown)[19], "16[•] 19");
    assert!(twenty.too_deep);
    assert!(twenty.cut.is_empty(), "深いだけでは途中で切らない");

    let quotes = converted(&(">".repeat(20) + "a"));
    assert_eq!((quotes.blocks[0].depth, quotes.too_deep), (16, true));
    let widest = converted(&(">".repeat(256) + "a\n\nb"));
    assert_eq!((widest.blocks[0].depth, widest.blocks[1].depth), (16, 0));
}

#[test]
fn code_blocks_keep_their_blanks_and_lines() {
    assert_eq!(
        shown("```rust\n  a  \r\n\r\n<b>*c*</b>\n\n```\n\n    d\n\t e\n\n~~~\nf"),
        ["0 code:  a  \n\n<b>*c*</b>\n", "0 code:d\n e", "0 code:f"]
    );
}

#[test]
fn a_lone_carriage_return_is_a_line_break_everywhere() {
    assert_eq!(shown("```\na\rb\n```"), ["0 code:a\nb"]);
    assert_eq!(shown("<p>a\rb</p>"), ["0 a\nb"]);
    assert_eq!(shown("a&#13;b"), ["0 a\nb"]);
}

#[test]
fn tables_keep_rows_columns_and_alignment() {
    use CellAlign::{Center, Left, Right};
    let result = converted("|a|b|c|d|\n|-|:-|:-:|-:|\n|1|**2**<br>`3`||\n");
    let [
        Block {
            body: BlockBody::Table { aligns, .. },
            ..
        },
    ] = &result.blocks[..]
    else {
        panic!("表が 1 つでない: {:?}", result.blocks);
    };
    assert_eq!(aligns, &[Left, Left, Center, Right]);
    assert_eq!(
        block(&result.blocks[0]),
        "0 table:[Left, Left, Center, Right] 0 {b:a}|0 {b:b}|0 {b:c}|0 {b:d} / 0 1|0 {b:2}\n3||"
    );
}

#[test]
fn a_table_inside_a_quoted_item_keeps_its_place() {
    assert_eq!(
        shown("> - |a|\n>   |-|\n>   |b|\n>\n>   c"),
        ["2>[•] table:[Left] 0 {b:a} / 0 b", "2> c"]
    );
}

#[test]
fn rules_and_footnotes_come_out() {
    assert_eq!(
        shown("a[^1]b[^無い]\n\n---\n\n[^1]: 注**太**\n\n    続き\n\n[^2]:\n    - 項目\n\n後"),
        [
            "0 a[^1]b[^無い]",
            "0 rule",
            "0 [^1]: 注{b:太}",
            "0 続き",
            "0 [^2]:",
            "1[•] 項目",
            "0 後",
        ]
    );
}

#[test]
fn a_link_in_the_middle_keeps_its_words_and_is_listed_below() {
    assert_eq!(
        shown("前[一](http://a)中<http://b>と<c@d.e>後\n\n次"),
        [
            "0 前一中http://bとc@d.e後",
            "0 link:一（http://a）",
            "0 link:http://b",
            "0 link:c@d.e（mailto:c@d.e）",
            "0 次",
        ]
    );
    assert_eq!(
        shown("[一](http://a)。"),
        ["0 一。", "0 link:一（http://a）"]
    );
}

#[test]
fn links_at_the_end_leave_the_text() {
    assert_eq!(
        shown("配布サイト： [一](http://a)"),
        ["0 配布サイト：", "0 link:一（http://a）"]
    );
    // 空白だけを挟んで続くリンクは全部省く。句読点を挟むと、その前までは文に残る。
    assert_eq!(
        shown("前 [一](http://a) \n[二](http://b)　<http://c><br>\n"),
        [
            "0 前",
            "0 link:一（http://a）",
            "0 link:二（http://b）",
            "0 link:http://c",
        ]
    );
    assert_eq!(
        shown("前 [一](http://a)、[二](http://b)"),
        [
            "0 前 一、",
            "0 link:一（http://a）",
            "0 link:二（http://b）"
        ]
    );
    // 押せないリンクは文の字なので、そこで止まる。
    assert_eq!(
        shown("前 [一](http://a) [二](b.txt) [三](http://c)"),
        [
            "0 前 一 二（b.txt）",
            "0 link:一（http://a）",
            "0 link:三（http://c）",
        ]
    );
}

#[test]
fn a_block_that_is_only_links_shows_each_once() {
    for markdown in [
        "[一](http://a)",
        "　[一](http://a)　",
        "**[一](http://a)** ",
    ] {
        assert_eq!(shown(markdown), ["0 link:一（http://a）"], "{markdown}");
    }
    assert_eq!(shown("http://a"), ["0 link:http://a"]);
    assert_eq!(shown("\u{3000}[](http://a)"), ["0 link:http://a"]);
    // 同じ行き先でも、書かれた数だけ並べる。
    assert_eq!(
        shown("[一](http://a) http://a"),
        ["0 link:一（http://a）", "0 link:http://a"]
    );
}

#[test]
fn only_a_heading_made_of_links_shows_them_at_heading_size() {
    assert_eq!(
        shown(
            "# [一](http://a)\n\n## 題 [二](http://b)\n\n### [三](http://c) http://d\n\n[四](http://e)"
        ),
        [
            "0#1 link:一（http://a）",
            "0#2 {b:題}",
            "0 link:二（http://b）",
            "0#3 link:三（http://c）",
            "0#3 link:http://d",
            "0 link:四（http://e）",
        ]
    );
    let (_tmp, folder) = image_folder();
    assert_eq!(
        shown_in(
            &folder,
            "# [一](http://a) ![絵](a.png) 題\n# [![絵](a.png)](http://b)"
        ),
        [
            "0 link:一（http://a）",
            "0#1 image:絵",
            "0#1 {b:題}",
            "0#1 image:絵",
            "0#1 link:絵（http://b）",
        ]
    );
}

#[test]
fn bold_and_italic_may_cross_a_link() {
    assert_eq!(
        shown("**太 [*斜*と](http://a)** *後 [一](http://b)*"),
        [
            "0 {b:太 }{bi:斜}{b:と} {i:後}",
            "0 link:斜と（http://a）",
            "0 link:一（http://b）",
        ]
    );
}

#[test]
fn words_of_a_link_come_out_on_one_line() {
    assert_eq!(
        shown("[一<br>\n`二`\n三[^1]](http://a)後"),
        ["0 一\n二\n三[^1]後", "0 link:一 二 三[^1]（http://a）"]
    );
}

#[test]
fn links_that_cannot_be_pressed_stay_in_the_text() {
    assert_eq!(
        shown("[**太**\n字](a/b.txt)と[c.txt](c.txt)と[](d.txt)と[見出し](#e)と[f](file:///f)後"),
        ["0 {b:太}\n字（a/b.txt）とc.txtとd.txtと見出しとf後"]
    );
    assert_eq!(shown("[\u{200B}](a.txt)"), ["0 a.txt"]);
    assert_eq!(
        shown("**前[a\u{202E}b](c.txt)**後"),
        ["0 {b:前ab（c.txt）}後"]
    );
    assert_eq!(shown("[http://a](#b)"), ["0 http://a"]);
    assert_eq!(shown("[一](<http://a b>)"), ["0 一"]);
}

#[test]
fn bare_urls_are_found_in_the_joined_text() {
    assert_eq!(
        shown("前（http://a/b_c_d）と **https://e/**f_g_、後"),
        [
            "0 前（http://a/b_c_d）と {b:https://e/}f_g_、後",
            "0 link:http://a/b_c_d",
            "0 link:https://e/f_g_",
        ]
    );
    assert_eq!(
        shown("<p>\nhttp://a を見る\n</p>\n\n<div>http://b</div>"),
        ["0 http://a を見る", "0 link:http://a", "0 link:http://b"]
    );
    assert_eq!(
        shown("- http://a\nhttp://b\n"),
        ["1[•] link:http://a", "1 link:http://b"]
    );
    assert_eq!(
        shown("http://[::1]/ と <http://[::1]/> と [a](http://[::1]/)"),
        [
            "0 http://[::1]/ と http://[::1]/ と",
            "0 link:http://[::1]/",
            "0 link:a（http://[::1]/）",
        ]
    );
}

#[test]
fn bare_urls_are_not_found_in_code_or_names() {
    assert_eq!(
        shown("`http://a`と`x`http://b`c`\n\n    http://d\n\n![http://e](x.png)"),
        [
            "0 http://aとxhttp://bc",
            "0 link:http://b",
            "0 code:http://d",
            "0 http://e（画像を表示できません）",
        ]
    );
    // すぐ後に続く脚注の印とリンクの字は、URL に含めない。
    assert_eq!(
        shown("http://a[^1]と http://b[c](http://d)後\n\n[^1]: 注"),
        [
            "0 http://a[^1]と http://bc後",
            "0 link:http://a",
            "0 link:http://b",
            "0 link:c（http://d）",
            "0 [^1]: 注",
        ]
    );
}

#[test]
fn links_keep_the_place_of_their_block() {
    assert_eq!(
        shown(
            "> - [一](http://a)\n>\n>   文 [二](http://b)\n> - [ ] 三 http://c\n\n[^1]: http://d"
        ),
        [
            "2>[•] link:一（http://a）",
            "2> 文",
            "2> link:二（http://b）",
            "2>[☐] 三",
            "2> link:http://c",
            "0 [^1]:",
            "0 link:http://d",
        ]
    );
}

#[test]
fn links_and_images_in_a_cell_stay_in_the_cell() {
    let (_tmp, folder) = image_folder();
    assert_eq!(
        shown_in(
            &folder,
            "- |[一](http://a)|b|\n  |-|-|\n  |前 ![絵](a.png) 後 http://c|[![](b.png)](http://d)|\n  |![](x.png)|e|"
        ),
        ["1[•] table:[Left, Left] 0 link:一（http://a）|0 {b:b} \
          / 0 前+0 image:絵+0 後+0 link:http://c|0 image:b.png+0 link:http://d \
          / 0 x.png（画像を表示できません）|0 e"]
    );
}

#[test]
fn an_image_splits_the_text_around_it() {
    let (_tmp, folder) = image_folder();
    assert_eq!(
        shown_in(
            &folder,
            "- **前** [一](http://a) と ![絵](a.png) 中\n![](b.png)\n[二](http://b) 後\n- ![絵](a.png)"
        ),
        [
            "1[•] {b:前} 一 と",
            "1 link:一（http://a）",
            "1 image:絵",
            "1 中",
            "1 image:b.png",
            "1 二 後",
            "1 link:二（http://b）",
            "1[•] image:絵",
        ]
    );
}

#[test]
fn an_image_carries_what_the_window_needs() {
    let (_tmp, folder) = image_folder();
    let long = "名".repeat(101);
    let result = converted_in(&folder, &format!("![{long}](./a.png \"題\")"));
    assert_eq!(
        result.blocks[0].body,
        BlockBody::Image(BlockImage {
            bytes: PNG.into(),
            width: 3,
            name: long,
            fallback: "名".repeat(100) + "（画像を表示できません）",
            source: "./a.png".to_owned(),
        })
    );
}

#[test]
fn the_name_of_an_image_is_its_plain_words() {
    let (_tmp, folder) = image_folder();
    assert_eq!(
        shown_in(
            &folder,
            "![*斜* `code`<br>\n![中 [字](http://a)](b.png)<b>太</b>](a.png)後"
        ),
        ["0 image:斜 code 中 字太", "0 後"]
    );
    assert_eq!(shown_in(&folder, "![a<br>b\nc](a.png)"), ["0 image:a b c"]);
    assert_eq!(
        shown_in(&folder, "[![a<br>](a.png)\nb](http://c)"),
        ["0 image:a", "0 link:a b（http://c）"]
    );
}

#[test]
fn an_image_that_cannot_be_shown_leaves_its_name() {
    let ((), events) = capture(|| {
        assert_eq!(
            shown("前 ![絵](x.png) 後\n\n![](http://a/b/c.png)\n\n# ![](img/)\n\n![]()"),
            [
                "0 前",
                "0 絵（画像を表示できません）",
                "0 後",
                "0 c.png（画像を表示できません）",
                "0#1 {b:img（画像を表示できません）}",
                "0 （画像を表示できません）",
            ]
        );
    });
    assert_eq!(events.len(), 4, "1 枚につき 1 件だけ残す");
    let data = format!("![](data:image/png;base64,{})", "A".repeat(1000));
    let expected = format!("0 png;base64,{}（画像を表示できません）", "A".repeat(89));
    assert_eq!(shown(&data), [expected]);
}

#[test]
fn an_image_inside_a_link_is_followed_by_the_link() {
    let (_tmp, folder) = image_folder();
    assert_eq!(
        shown_in(
            &folder,
            "[![絵](a.png)](http://a) 後 [前 ![一](b.png) 中 ![二](b.png)字](http://b)\n続き"
        ),
        [
            "0 image:絵",
            "0 link:絵（http://a）",
            "0 後 前",
            "0 image:一",
            "0 中",
            "0 image:二",
            "0 link:前 一 中 二字（http://b）",
            "0 続き",
        ]
    );
    assert_eq!(
        shown_in(
            &folder,
            "[![絵](x.png)](http://a)\n\n[![絵](a.png)](c.txt)後\n\n[![絵](a.png)](#d)後"
        ),
        [
            "0 絵（画像を表示できません）",
            "0 link:絵（http://a）",
            "0 image:絵",
            "0 絵（c.txt）後",
            "0 image:絵",
            "0 後",
        ]
    );
}

#[test]
fn a_break_right_after_a_br_tag_is_not_added() {
    assert_eq!(
        shown("a<br>\nb<br/>  \n**c<BR>**\nd<br><br>\ne\n<br>f"),
        ["0 a\nb\n{b:c\n}d\n\ne\n\nf"]
    );
    assert_eq!(shown("a<br>b\nc"), ["0 a\nb\nc"]);
    assert_eq!(shown("a<br> \nb"), ["0 a\nb"]);
}

#[test]
fn html_blocks_become_one_text_without_tags() {
    let markdown =
        "<div\n  align=\"center\"\n>\n\t<b>太い</b> &amp; **字**\n\n  <p>\n   次 </p>\n</div>";
    assert_eq!(shown(markdown), ["0 太い &amp; **字**", "0 次"]);
    assert_eq!(
        shown("<div>\n  a<br>\n  b\n  <br>\n c\n</div>"),
        ["0 a\nb\nc"]
    );
    assert!(shown("<br>\n\n<a id=\"x\"></a>\n").is_empty());
    assert_eq!(converted(markdown).html_dropped, 6);
}

#[test]
fn a_tag_spanning_lines_leaves_nothing_behind() {
    assert_eq!(
        shown("前<a\nhref=\"x\"\ntitle='**「y'>中</a>後"),
        ["0 前中後"]
    );
    assert_eq!(
        shown("- <img\n  src=\"x\"\n  alt=\"y\">\n  後"),
        ["1[•] 後"]
    );
}

#[test]
fn blanks_left_around_the_text_by_dropped_tags_go() {
    assert_eq!(
        shown("<b> </b>\n**太 <i> </i>**中 *斜*<br>"),
        ["0 {b:太  }中 {i:斜}"]
    );
    assert!(shown("<i></i> <b> </b>").is_empty());
    // 全角の空白だけの行は、作者が空けた行として残す。
    assert_eq!(shown("a\n\n\u{3000}\n\nb"), ["0 a", "0 \u{3000}", "0 b"]);
}

#[test]
fn nothing_is_added_while_hiding_whatever_the_block() {
    let hidden = "# 見出し\n\n文 `code` **太**[^1]\n改行<br>\n\n- 項目\n- [x] 済\n  1. 番号\n\n\
        > 引用\n\n```\ncode\n```\n\n---\n\n|a|\n|-|\n|b|\n\n[^1]: 注\n\n![絵](x.png) [文字](y)\n\n-\n\n";
    let (_tmp, folder) = image_folder();
    let hidden = &format!("{hidden}[![絵](a.png) http://a](http://b) http://c\n\n![絵](a.png)\n\n");
    for (open, close) in [
        ("<div><script>", "</script></div>"),
        ("<div><style>", "</style></div>"),
        ("<div><!--", "--></div>"),
    ] {
        let markdown = format!("前\n\n{open}\n\n{hidden}{close}\n\n- 後\n");
        assert_eq!(shown_in(&folder, &markdown), ["0 前", "1[•] 後"], "{open}");
        let unclosed = format!("前\n\n{open}\n\n{hidden}");
        assert_eq!(shown_in(&folder, &unclosed), ["0 前"]);
    }
}

#[test]
fn a_hidden_image_is_not_read() {
    let ((), events) = capture(|| {
        assert_eq!(
            shown("前<script>![絵](x.png)[![絵](y.png)](http://a)</script>後"),
            ["0 前後"]
        );
    });
    assert!(events.is_empty(), "読もうとすれば記録が残る");
}

#[test]
fn hiding_may_begin_or_end_inside_a_link() {
    assert_eq!(
        shown("前[一<script>隠](http://a) http://b</script>後"),
        ["0 前一後", "0 link:一（http://a）"]
    );
    assert_eq!(shown("前<script>[隠</script>後](http://a)"), ["0 前後"]);
    let (_tmp, folder) = image_folder();
    assert_eq!(
        shown_in(&folder, "前![絵<script>隠](a.png)![隠](b.png)</script>後"),
        ["0 前", "0 image:絵", "0 後"]
    );
}

#[test]
fn hiding_may_begin_and_end_in_different_blocks() {
    // 項目の中で始まり、引用の中で終わる。
    assert_eq!(
        shown("- 前<script>隠\n  - 隠\n\n> 隠\n>\n> 隠</script>後\n\n終"),
        ["1[•] 前", "1> 後", "0 終"]
    );
    // 太字の中で始まり、次の見出しの中で終わる。
    assert_eq!(
        shown("**前<style>隠**隠\n\n# 隠</style>後\n\n終"),
        ["0 {b:前}", "0#1 {b:後}", "0 終"]
    );
    // 項目の中で終わっても、隠れていた記号は残らない。
    for mark in ["", "[x] ", "[ ] "] {
        let markdown = format!("<div><script>\n\n- {mark}隠</script>後\n- 次");
        assert_eq!(shown(&markdown), ["1 後", "1[•] 次"], "{mark}");
    }
    // コメントは、普通の文とコードの中の終わりでも閉じる。
    assert_eq!(shown("<div><!--\n\n隠 --> 後\n\n終"), ["0 後", "0 終"]);
    assert_eq!(
        shown("<div><!--\n\n    隠 -->\n\n終\n\n<div><!--\n\n    隠 -->残\n"),
        ["0 終", "0 code:残"]
    );
    // 隠した番号つきの項目も数える。
    assert_eq!(
        shown("1. a<script>\n2. 隠\n3. 隠</script>\n4. b"),
        ["1[1.] a", "1[4.] b"]
    );
}

#[test]
fn hiding_inside_a_table_drops_the_hidden_rows() {
    assert_eq!(
        shown("|a|b|\n|-|-|\n|c<script>|d|\n|e|f|\n|g|h</script>i|\n|j|k|\n\n終"),
        [
            "0 table:[Left, Left] 0 {b:a}|0 {b:b} / 0 c| / |0 i / 0 j|0 k",
            "0 終",
        ]
    );
    // 見出しの行は、中身を隠しても見出しの行のまま残す。
    assert_eq!(
        shown("<div><!--\n\n|a|\n|-|\n|b --> c|\n|d|"),
        ["0 table:[Left]  / 0 c / 0 d"]
    );
}

#[test]
fn hostile_texts_of_full_size_are_converted_in_linear_time() {
    let units = [
        "- a\n",
        "a **b** ",
        "a<b>",
        "<script>",
        "|a",
        "a\n",
        "*a",
        "`a`",
        "[^1]",
        "> - a\n",
        "<p>\n\n",
        "[",
        "![",
        "[a](http://b) ",
        "[*a*](b) ",
        "http://a ",
        "[![a](b)](http://c)",
        "a<br>\n",
        "|-|\n",
    ];
    let mut texts: Vec<String> = units
        .iter()
        .map(|unit| unit.repeat(MAX_TEXT_BYTES / unit.len()))
        .collect();
    // 短い行を空のマスで埋めると、1 つで 26 万マスになる表。
    let table = "|a".repeat(362) + "\n" + &"|-".repeat(362) + "\n" + &"a\n".repeat(720) + "\n";
    texts.push(table.repeat(MAX_TEXT_BYTES / table.len()));
    texts.push("x".to_owned() + &" [](http://b)".repeat(80_000));
    texts.push((0..90_000).map(|n| format!("![]({n}) ")).collect());
    let hidden_table = format!("<div><!--\n\n|a|b|\n|-|-|\n{}", "|a|b|\n".repeat(170_000));
    texts.push(hidden_table);
    let convert_all = |texts: &[String]| {
        for markdown in texts {
            assert!(markdown.len() <= MAX_TEXT_BYTES);
            let started = Instant::now();
            convert(markdown, Path::new("no-such-folder")).expect("幅は上限の内");
            let took = started.elapsed();
            let head: String = markdown.chars().take(12).collect();
            assert!(took < Duration::from_secs(10), "{head}: {took:?}");
        }
    };
    std::thread::scope(|scope| {
        for texts in texts.chunks(6) {
            scope.spawn(move || convert_all(texts));
        }
    });
}
