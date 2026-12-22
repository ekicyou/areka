//! 出来事から組んだ塊の列のテスト。入口と同じ支度を通してから読む。

use std::time::{Duration, Instant};

use areka_reactor::{Block, BlockBody, CellAlign, TextRun};

use super::super::{Converted, MARK, MAX_TEXT_BYTES, prepare};
use super::build;

fn converted(markdown: &str) -> Converted {
    let (text, _) = prepare(markdown).expect("幅は上限の内");
    build(&text)
}

/// 塊を 1 つ 1 行の字にする。`段数`・引用の `>`・見出しの `#段`・`[記号]`・中身の順。
fn shown(markdown: &str) -> Vec<String> {
    converted(markdown).blocks.iter().map(block).collect()
}

fn block(block: &Block) -> String {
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
        other => panic!("まだ組まない塊: {other:?}"),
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
    assert_eq!(shown("a**[l](u)**b"), ["0 a{b:l}b"]);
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
fn links_and_images_leave_their_words_in_the_text() {
    assert_eq!(
        shown("a [文字](http://x) ![代わり](y.png) <http://z>"),
        ["0 a 文字 代わり http://z"]
    );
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
    for (open, close) in [
        ("<div><script>", "</script></div>"),
        ("<div><style>", "</style></div>"),
        ("<div><!--", "--></div>"),
    ] {
        let markdown = format!("前\n\n{open}\n\n{hidden}{close}\n\n- 後\n");
        assert_eq!(shown(&markdown), ["0 前", "1[•] 後"], "{open}");
        assert_eq!(shown(&format!("前\n\n{open}\n\n{hidden}")), ["0 前"]);
    }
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
fn hostile_texts_of_full_size_are_built_in_linear_time() {
    for unit in [
        "- a\n", "a **b** ", "a<b>", "<script>", "|a", "a\n", "*a", "`a`", "[^1]", "> - a\n",
        "<p>\n\n",
    ] {
        let markdown = unit.repeat(MAX_TEXT_BYTES / unit.len());
        let started = Instant::now();
        converted(&markdown);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(10), "{unit}: {took:?}");
    }
    let table = "|a".repeat(500) + "\n" + &"|-".repeat(500) + "\n" + &"a\n".repeat(200_000);
    let started = Instant::now();
    converted(&table);
    assert!(started.elapsed() < Duration::from_secs(10));
}
