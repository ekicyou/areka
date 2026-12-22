//! 読む前の支度（大きさと表の空のマスでの切り方・行の頭の幅・太字の印）と、入口の上限のテスト。

use std::path::Path;
use std::time::{Duration, Instant};

use areka_reactor::{Block, BlockBody};
use log_capture_kit::capture;
use pulldown_cmark::{Event, Options, Parser, Tag};
use temp_path_kit::TempPath;

use super::builder::tests::{PNG, block};
use super::{
    Converted, MARK, MAX_BLOCKS, MAX_BREAKS, MAX_PADDED_CELLS, MAX_TEXT_BYTES, TextEnd, convert,
    prepare,
};

#[path = "../../tests/readme_markdown_real_run/specimen.rs"]
mod specimen;

/// 支度の後の文。印は見えるように `|` で書く。
fn marked(text: &str) -> String {
    let (text, end, _) = prepare(text).expect("幅は上限の内");
    assert_eq!(end, TextEnd::Whole);
    text.replace(MARK, "|")
}

fn cut(text: &str) -> (usize, TextEnd) {
    let (text, end, _) = prepare(text).expect("幅は上限の内");
    (text.len(), end)
}

fn refused(text: &str) -> bool {
    prepare(text).is_none()
}

#[test]
fn text_up_to_the_limit_is_kept_whole() {
    let text = "a".repeat(MAX_TEXT_BYTES);
    assert_eq!(cut(&text), (MAX_TEXT_BYTES, TextEnd::Whole));
}

#[test]
fn text_over_the_limit_is_cut_at_the_last_blank() {
    for blank in [" ", "\n", "\u{3000}"] {
        let head = "a ".repeat(100) + &"a".repeat(MAX_TEXT_BYTES - 1000);
        let text = format!("{head}{blank}{}", "a".repeat(2000));
        assert_eq!(cut(&text), (head.len(), TextEnd::AtBlank), "{blank:?}");
    }
}

#[test]
fn the_search_for_a_blank_goes_back_four_kib_at_most() {
    let with_blank_at = |at: usize| {
        let mut text = "a".repeat(MAX_TEXT_BYTES + 1);
        text.replace_range(at..=at, " ");
        text
    };
    let farthest = MAX_TEXT_BYTES - 4096;
    assert_eq!(cut(&with_blank_at(farthest)), (farthest, TextEnd::AtBlank));
    assert_eq!(
        cut(&with_blank_at(farthest - 1)),
        (MAX_TEXT_BYTES, TextEnd::MidWord)
    );
}

#[test]
fn a_long_line_without_blanks_is_cut_between_characters() {
    // 256 KiB は 3 で割り切れないので、上限は「あ」の途中に当たる。
    let text = "あ".repeat(MAX_TEXT_BYTES / 3 + 1);
    assert_eq!(cut(&text), (MAX_TEXT_BYTES / 3 * 3, TextEnd::MidWord));
}

#[test]
fn a_line_prefix_of_256_is_read_and_257_is_refused() {
    let shapes: [(&str, String); 7] = [
        ("引用", ">".repeat(256)),
        ("箇条書き", "- ".repeat(128)),
        ("記号の種類", "* + ".repeat(64)),
        ("番号", "123456789. 1) ".repeat(18) + "1.  "),
        ("字下げ", " ".repeat(256)),
        ("タブ", "\t".repeat(64)),
        ("脚注の後", format!("[^1]:{}", ">".repeat(255))),
    ];
    for (name, prefix) in shapes {
        assert!(!refused(&format!("{prefix}a")), "{name}");
        assert!(refused(&format!("{prefix}>a")), "{name}");
    }
}

#[test]
fn piled_up_indentation_is_refused_once_a_line_gets_too_wide() {
    let piled = |levels: usize| -> String {
        (0..levels)
            .map(|level| format!("{}- a\n", "  ".repeat(level)))
            .collect()
    };
    // 最後の行の幅は、字下げ 2 ×（段 − 1）に記号と空白の 2 を足した数。
    assert!(!refused(&piled(128)));
    assert!(refused(&piled(129)));
}

#[test]
fn every_line_is_measured_whatever_ends_it() {
    let wide = ">".repeat(257);
    for before in ["a\n", "a\r\n", "a\r", "\n\n"] {
        assert!(refused(&format!("{before}{wide}")), "{before:?}");
    }
}

#[test]
fn a_marker_at_the_end_of_a_line_counts() {
    let blanks = " ".repeat(256);
    for marker in ["-", "+", "*", "1.", "1)"] {
        assert!(refused(&format!("{blanks}{marker}")), "{marker}");
        assert!(refused(&format!("{blanks}{marker}\r\na")), "{marker}");
    }
}

#[test]
fn characters_that_do_not_nest_end_the_prefix() {
    let blanks = " ".repeat(256);
    for text in [
        "-a",
        "**a**",
        "1.a",
        "1234567890. a",
        "1",
        "[a]: >",
        "[^a] >",
    ] {
        assert!(!refused(&format!("{blanks}{text}")), "{text}");
    }
    assert!(!refused(&format!("a{}", ">".repeat(300))));
}

#[test]
fn a_footnote_name_may_hold_an_escaped_bracket() {
    let wide = ">".repeat(257);
    assert!(refused(&format!(r"[^a\]: b]: {wide}")));
}

#[test]
fn blanks_the_parser_skips_after_a_footnote_name_do_not_end_the_prefix() {
    let wide = ">".repeat(257);
    for blank in ["\x0b", "\x0c"] {
        assert!(refused(&format!("[^a]:{blank}{wide}")), "{blank:?}");
    }
}

#[test]
fn the_mark_character_cannot_hide_a_wide_prefix() {
    assert!(refused(&format!("{MARK}{}", ">".repeat(257))));
}

#[test]
fn a_full_size_text_of_quote_signs_is_refused_within_a_second() {
    let text = ">".repeat(MAX_TEXT_BYTES);
    let started = Instant::now();
    assert!(refused(&text));
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn bold_next_to_brackets_and_punctuation_gets_a_mark() {
    for (written, expected) in [
        ("**「重要」**です", "**「重要」|**です"),
        ("これは**「重要」**", "これは**|「重要」**"),
        (
            "**「重要」**です。これは**「別」**です",
            "**「重要」|**です。これは**|「別」|**です",
        ),
        ("a**(b)**c", "a**|(b)|**c"),
    ] {
        assert_eq!(marked(written), expected);
    }
}

#[test]
fn stars_that_are_not_a_plain_pair_get_no_mark() {
    for text in [
        "2 ** 3",
        "これは**重要**です",
        "**「重要」** です",
        r"a\**「b",
        "a*「b」*c",
        "a***「b」***c",
        "「**「",
        "**",
        "",
    ] {
        assert_eq!(marked(text), text);
    }
}

#[test]
fn the_mark_character_written_in_the_text_is_dropped_first() {
    assert_eq!(marked("a\u{FDD0}b"), "ab");
    assert_eq!(marked("は*\u{FDD0}*「重要」"), "は**|「重要」");
}

/// 途中で終えたことを伝える、先頭と終わりの塊。
const NOTICE: &str = "0 （長いため、途中までを表示しています）";

fn converted(text: &str) -> Converted {
    convert(text, Path::new("no-such-folder")).expect("幅は上限の内")
}

/// 全部を出した塊の列。
fn whole(text: &str) -> Vec<Block> {
    let result = converted(text);
    assert!(result.cut.is_empty(), "{:?}", result.cut);
    result.blocks
}

/// 途中で終えた塊の列から、先頭と終わりの文を外したもの。
fn cut_short(text: &str, reasons: &[&str]) -> Vec<Block> {
    let mut result = converted(text);
    assert_eq!(result.cut, reasons);
    assert_eq!(block(&result.blocks.remove(0)), NOTICE);
    assert_eq!(block(&result.blocks.pop().unwrap()), NOTICE);
    result.blocks
}

fn shown(blocks: &[Block]) -> Vec<String> {
    blocks.iter().map(block).collect()
}

/// 番号だけの段落を並べた文。
fn paragraphs(count: usize) -> String {
    (0..count).map(|n| format!("{n}\n\n")).collect()
}

fn rows(block: &Block) -> (usize, &[Vec<Vec<Block>>]) {
    let BlockBody::Table { aligns, rows } = &block.body else {
        panic!("表でない: {block:?}");
    };
    (aligns.len(), rows)
}

fn breaks(blocks: &[Block]) -> usize {
    let count = |block: &Block| match &block.body {
        BlockBody::Text(runs) => {
            let lines = |text: &str| text.matches('\n').count();
            runs.len() - 1 + runs.iter().map(|run| lines(&run.text)).sum::<usize>()
        }
        BlockBody::Code(code) => code.matches('\n').count(),
        _ => 0,
    };
    blocks.iter().map(count).sum()
}

#[test]
fn blocks_up_to_the_limit_are_shown_and_one_more_is_cut() {
    assert_eq!(whole(&paragraphs(MAX_BLOCKS)).len(), MAX_BLOCKS);
    let cut = cut_short(&paragraphs(MAX_BLOCKS + 1), &["blocks"]);
    assert_eq!(cut.len(), MAX_BLOCKS);
    assert_eq!(block(&cut[MAX_BLOCKS - 1]), "0 999");
}

#[test]
fn links_count_as_blocks() {
    let pairs = "文 http://a\n\n".repeat(MAX_BLOCKS / 2);
    assert_eq!(whole(&pairs).len(), MAX_BLOCKS);
    let cut = cut_short(&(pairs + "後"), &["blocks"]);
    assert_eq!(cut.len(), MAX_BLOCKS);

    // 1 つの段落の途中で達しても、書かれた順に 1 度ずつ並ぶ。
    let links = |count: usize| -> String {
        let links = (1..=count).map(|n| format!(" [{n}](http://a/{n})"));
        "文".to_owned() + &links.collect::<String>()
    };
    assert_eq!(whole(&links(MAX_BLOCKS - 1)).len(), MAX_BLOCKS);
    let mut expected = vec!["0 文".to_owned()];
    expected.extend((1..MAX_BLOCKS).map(|n| format!("0 link:{n}（http://a/{n}）")));
    let cut = cut_short(&(links(MAX_BLOCKS) + "\n\n後"), &["blocks"]);
    assert_eq!(shown(&cut), expected);
}

#[test]
fn reading_stops_at_the_limit() {
    let images: String = (0..5000).map(|n| format!("![](x{n}.png) ")).collect();
    let (cut, events) = capture(|| cut_short(&images, &["blocks"]));
    assert_eq!(cut.len(), MAX_BLOCKS);
    assert_eq!(events.len(), MAX_BLOCKS + 1, "残りの画像は確かめない");
}

#[test]
fn breaks_up_to_the_limit_are_shown_and_one_more_is_cut() {
    let lines = |count: usize| "a\n".repeat(count) + "a";
    let bold =
        |count: usize| "a**b**".repeat(count / 2) + ["", "a"][usize::from(count > MAX_BREAKS)];
    assert_eq!(breaks(&whole(&lines(MAX_BREAKS))), MAX_BREAKS);
    // 交互に替わる n 個の文の切れ目は n − 1。
    assert_eq!(breaks(&whole(&bold(MAX_BREAKS))), MAX_BREAKS - 1);
    assert_eq!(breaks(&whole(&bold(MAX_BREAKS + 1))), MAX_BREAKS);
    let code = |count: usize| format!("```\n{}\n```", lines(count));
    assert_eq!(breaks(&whole(&code(MAX_BREAKS))), MAX_BREAKS);

    for text in [
        lines(MAX_BREAKS + 1),
        bold(MAX_BREAKS) + "a**b**",
        code(MAX_BREAKS + 1),
        // 切れ目は塊をまたいで数える。
        format!("{}\n\n{}", lines(MAX_BREAKS / 2), lines(MAX_BREAKS / 2 + 1)),
    ] {
        let cut = cut_short(&(text + "\n\n後\n\n後"), &["breaks"]);
        assert_eq!(breaks(&cut), MAX_BREAKS);
        assert_ne!(block(cut.last().unwrap()), "0 後");
    }
}

#[test]
fn a_block_cut_by_breaks_keeps_the_links_it_still_shows() {
    let lines = "a\n".repeat(MAX_BREAKS);
    let text = format!("[一](http://a) {lines}[二](http://b)後\n[三](http://c)後\n\n後");
    let cut = cut_short(&text, &["breaks"]);
    assert_eq!(
        shown(&cut[1..]),
        ["0 link:一（http://a）", "0 link:二（http://b）"]
    );
    assert!(block(&cut[0]).ends_with("\n二後"));
}

#[test]
fn table_cells_count_one_by_one() {
    let table = |body: usize| "|a|b|c|\n|-|-|-|\n".to_owned() + &"|1|2|3|\n".repeat(body);
    // 見出しを入れて 333 行で 999 マス。次の行は 1 マスで終わる。
    let at_limit = whole(&(table(332) + "\n後"));
    assert_eq!(at_limit.len(), 2);

    let cut = cut_short(&(table(700) + "\n後"), &["blocks"]);
    let [only] = &cut[..] else {
        panic!("表 1 つでない: {}", cut.len());
    };
    let (columns, rows) = rows(only);
    assert_eq!((columns, rows.len()), (3, 334));
    assert_eq!(rows[332].len(), 3);
    assert_eq!(
        rows[333].iter().flatten().map(block).collect::<Vec<_>>(),
        ["0 1"]
    );
}

#[test]
fn a_table_that_ends_at_the_limit_leaves_no_empty_row() {
    let table = "|a|b|\n|-|-|\n".to_owned() + &"|1|2|\n".repeat(1200);
    let cut = cut_short(&table, &["blocks"]);
    assert_eq!(rows(&cut[0]).1.len(), MAX_BLOCKS / 2);
    // 1 マスも出せない表は、表ごと出さない。
    let cut = cut_short(&(paragraphs(MAX_BLOCKS) + "|a|\n|-|\n"), &["blocks"]);
    assert_eq!(block(cut.last().unwrap()), "0 999");
}

#[test]
fn a_header_row_wider_than_the_limit_is_shown_up_to_it() {
    let text = format!("{}\n{}\n|1|2|\n", "|a".repeat(2500), "|-".repeat(2500));
    let cut = cut_short(&text, &["blocks"]);
    let (columns, rows) = rows(&cut[0]);
    assert_eq!((cut.len(), columns, rows.len()), (1, MAX_BLOCKS, 1));
    assert_eq!(rows[0].len(), MAX_BLOCKS);
}

#[test]
fn blocks_after_the_first_in_a_cell_count_too() {
    let links: String = (0..2500).map(|n| format!("http://a/{n} ")).collect();
    let images: String = (0..2500).map(|n| format!("![{n}](x.png)")).collect();
    for cell in [links, images] {
        let cut = cut_short(&format!("|a|\n|-|\n|{cell}|\n\n後"), &["blocks"]);
        let (_, rows) = rows(&cut[0]);
        assert_eq!((cut.len(), rows.len()), (1, 2));
        // 見出しのマスが 1、マスそのものは最初の塊と合わせて 1。
        assert_eq!(rows[1][0].len(), MAX_BLOCKS - 1);
    }
}

#[test]
fn a_heading_cut_among_its_links_is_finished() {
    let text = paragraphs(MAX_BLOCKS - 2) + "# 題 [一](http://a) [二](http://b)";
    let cut = cut_short(&text, &["blocks"]);
    assert_eq!(
        shown(&cut[MAX_BLOCKS - 2..]),
        ["0#1 {b:題}", "0 link:一（http://a）"]
    );
}

/// 実機の走りの検体が、決めた分量どおりに切れずに読める。
#[test]
fn the_real_run_specimens_hold_the_amounts_they_name() {
    for (name, amounts) in specimen::LIMITS {
        let tmp = TempPath::under_target("md-specimen");
        amounts.place(tmp.path());
        let (result, events) =
            capture(|| convert(&amounts.text(), tmp.path()).expect("幅は上限の内"));
        assert!(result.cut.is_empty(), "{name} {:?}", result.cut);
        assert!(events.is_empty(), "{name} {events:?}");
        if let Some((columns, lines)) = amounts.table {
            assert_eq!(result.blocks.len(), 1, "{name}");
            let (width, rows) = rows(&result.blocks[0]);
            assert_eq!((width, rows.len()), (columns, lines), "{name}");
            assert!(rows.iter().flatten().all(|cell| cell.len() == 1), "{name}");
        } else {
            let is_link = |block: &&Block| matches!(block.body, BlockBody::Link { .. });
            let links = result.blocks.iter().filter(is_link).count();
            assert_eq!(amounts.text().len(), amounts.bytes, "{name}");
            assert_eq!(links, amounts.links, "{name}");
            assert_eq!(result.blocks.len(), amounts.texts + amounts.links, "{name}");
            assert_eq!(breaks(&result.blocks), amounts.breaks, "{name}");
        }
    }
}

/// 上限いっぱいの検体が、上限とちょうど合い、画像をもう 1 枚足すと断られる。
#[test]
fn the_full_real_run_specimens_reach_the_limits_exactly() {
    for (name, amounts) in specimen::LIMITS {
        match amounts.table {
            Some((columns, rows)) => assert_eq!(columns * rows, MAX_BLOCKS),
            None => {
                assert_eq!(amounts.bytes, MAX_TEXT_BYTES);
                assert_eq!(amounts.texts + amounts.links, MAX_BLOCKS);
                assert_eq!(amounts.breaks, MAX_BREAKS);
            }
        }
        let tmp = TempPath::under_target("md-limit-specimen");
        amounts.place(tmp.path());
        std::fs::write(tmp.path().join("one-more.png"), PNG).unwrap();
        let text = format!("![](one-more.png)\n\n{}", amounts.text());
        let (_, events) = capture(|| convert(&text, tmp.path()));
        assert_eq!(events.len(), 1, "{name} {events:?}");
    }
}

#[test]
fn hidden_tables_do_not_count() {
    let rows = "|a|\n".repeat(1500);
    let tables = "|a|\n|-|\n\n".repeat(2500);
    let hidden = format!("<div><!--\n\n|a|\n|-|\n{rows}\n{tables}\n--></div>\n\n後");
    assert_eq!(shown(&whole(&hidden)), ["0 後"]);
}

#[test]
fn unclosed_html_is_told_at_both_ends() {
    let text = "前\n\n<script>\n隠\n\n隠";
    assert_eq!(shown(&cut_short(text, &["unclosed_html"])), ["0 前"]);
    assert_eq!(
        shown(&whole("前\n\n<script>隠</script>後")),
        ["0 前", "0 後"]
    );
    // 先に上限で終えたら、閉じているかどうかは分からない。
    let text = paragraphs(MAX_BLOCKS) + "前<script>隠\n\n隠</script>";
    cut_short(&text, &["blocks"]);
}

#[test]
fn nesting_and_dropped_tags_are_reported_without_a_cut() {
    let result = converted(&(">".repeat(17) + "<b>a</b>"));
    assert!(result.cut.is_empty());
    assert_eq!((result.too_deep, result.html_dropped), (true, 2));
    assert_eq!(result.blocks.len(), 1);
}

#[test]
fn a_line_prefix_too_wide_is_not_converted() {
    assert!(convert(&(">".repeat(257) + "a"), Path::new(".")).is_none());
}

#[test]
fn text_over_the_size_limit_is_cut_and_told() {
    let long = "a".repeat(MAX_TEXT_BYTES - 11);
    assert_eq!(whole(&format!("{long} http://abc")).len(), 2);
    // 空白で切れたなら、終わりの URL は途中で切れていない。
    let cut = cut_short(&format!("{long} http://ab 後"), &["bytes"]);
    assert_eq!(block(&cut[1]), "0 link:http://ab");
}

#[test]
fn links_in_the_last_block_are_not_pressable_when_a_word_was_cut() {
    let filler = "x ".repeat(MAX_TEXT_BYTES / 2 - 5000);
    let word = "z".repeat(20_000);
    let last = |text: &str| {
        let blocks = cut_short(&format!("{filler}\n\n{text}{word}"), &["bytes"]);
        blocks[1..]
            .iter()
            .map(block)
            .map(|text| text.replace('z', ""))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        last("- http://b\n- 前[一](http://c)中 http://d/"),
        [
            "1[•] link:http://b",
            "1[•] 前一中",
            "1 一（http://c）",
            "1 http://d/"
        ]
    );
    assert_eq!(
        last("|h|i|\n|-|-|\n|http://b|\n|http://c http://d/"),
        ["0 table:[Left, Left] 0 {b:h}|0 {b:i} / 0 link:http://b| / 0 http://c+0 http://d/|"]
    );
    // 最後の塊が文でなければ、前の塊のリンクは切れていない。
    assert_eq!(last("http://b\n\n    ")[0], "0 link:http://b");
}

#[test]
fn links_stay_pressable_when_the_cut_word_was_not_reached() {
    let word = "a".repeat(MAX_TEXT_BYTES);
    let links = "http://b\n\n".repeat(MAX_BLOCKS + 1);
    let cut = cut_short(&format!("{links}{word}"), &["bytes", "blocks"]);
    assert_eq!(block(cut.last().unwrap()), "0 link:http://b");
    // 切れた語の段落の手前で、ちょうど上限に達する。
    let links = "http://b\n\n".repeat(MAX_BLOCKS);
    let cut = cut_short(&format!("{links}{word}"), &["bytes", "blocks"]);
    assert_eq!(block(cut.last().unwrap()), "0 link:http://b");
    let table = "|a".repeat(300) + "\n" + &"|-".repeat(300) + "\n" + &"a\n".repeat(300);
    let text = format!("http://b\n\n{table}{word}");
    let (_, end, cut) = prepare(&text).unwrap();
    assert_eq!((end, cut), (TextEnd::AtBlank, vec!["bytes", "blocks"]));
}

/// `head` の後を空白のある文で埋め、`tail` の途中の、空白の無い所で大きさの上限に達する文。
fn cut_inside(head: &str, tail: &str) -> String {
    let filler = "x ".repeat((MAX_TEXT_BYTES - 5000 - head.len()) / 2);
    let text = format!("{head}{filler}\n\n{tail}");
    assert_eq!(cut(&text), (MAX_TEXT_BYTES, TextEnd::MidWord));
    text
}

#[test]
fn a_cut_link_before_padding_cells_is_not_pressable_at_the_block_limit() {
    let table = format!("|a|b|c|d|\n|-|-|-|-|\n|http://e/{}", "q".repeat(9000));
    // 埋めの文と見出しとリンクで 6 つ。行を埋める 3 マスの 1 つ目・2 つ目・3 つ目で上限に達する。
    for before in [994, 993, 992] {
        let text = cut_inside(&paragraphs(before), &table);
        let cut = cut_short(&text, &["bytes", "blocks"]);
        let (_, rows) = rows(cut.last().unwrap());
        assert!(
            block(&rows[1][0][0]).starts_with("0 http://e/q"),
            "{before}"
        );
    }
}

#[test]
fn a_definition_whose_destination_was_cut_makes_no_link() {
    let word = "q".repeat(9000);
    for quote in ["", "> "] {
        let text = cut_inside("[押す][x]\n\n", &format!("{quote}[x]: http://e/{word}"));
        assert_eq!(block(&cut_short(&text, &["bytes"])[0]), "0 [押す][x]");
    }
    // 切れた語より前で終わる定義の行き先は切れていない。
    let text = cut_inside("[押す][x]\n\n", &format!("[x]: http://e/\n\n{word}"));
    assert_eq!(
        block(&cut_short(&text, &["bytes"])[0]),
        "0 link:押す（http://e/）"
    );
}

/// 列の数だけ見出しを持ち、1 マスだけの行が続く表。
fn sparse_table(columns: usize, body: usize) -> String {
    let (head, rule) = ("|a".repeat(columns), "|-".repeat(columns));
    format!("{head}\n{rule}\n{}", "b\n".repeat(body))
}

#[test]
fn a_table_is_cut_before_the_line_that_pads_too_many_cells() {
    let kept = |text: &str| {
        let (kept, end, cut) = prepare(text).unwrap();
        assert!(text.starts_with(&kept));
        assert_eq!(cut.is_empty(), kept.len() == text.len());
        assert_eq!(end == TextEnd::Whole, cut.is_empty());
        kept.lines().count()
    };
    // 256 列 × 256 行でちょうど 65,536。
    assert_eq!(kept(&sparse_table(256, 256)), 258);
    assert_eq!(kept(&sparse_table(256, 257)), 258);
    let two = sparse_table(256, 200) + "\n" + &sparse_table(256, 200);
    assert_eq!(kept(&two), 202 + 1 + 2 + 56);
    for shape in ["\r\n", "\r", "\n> ", "\n  > \t"] {
        let text = "\n".to_owned() + &sparse_table(256, 300);
        let text = text.replace('\n', shape);
        let kept = prepare(&text).unwrap().0;
        assert_eq!(kept.matches('b').count(), 256, "{shape:?}");
    }
}

#[test]
fn the_parser_never_pads_much_more_than_the_estimate() {
    let head = |rule: &str| format!("{}\n{}\n", ["a"; 500].join("|"), [rule; 500].join(" | "));
    let rows = |row: &str| format!("{row}\n").repeat(720);
    let plain = head("-") + &rows("b");
    let indented = |first: &str, rest: &str| first.to_owned() + &plain.replace('\n', rest);
    let shapes = [
        plain.clone(),
        head(":-:") + &rows("|b|"),
        head("-") + &rows(r"\|\|\|b"),
        head("-") + &rows("\tb"),
        head("-") + &rows("    \u{3000}"),
        plain.replace('\n', "\r\n"),
        plain.replace('\n', "\r"),
        indented("> ", "\n> "),
        indented(">> ", "\n>\t> "),
        indented("- ", "\n  "),
        indented("- ", "\n\t"),
        indented("12. > - ", "\n    >   "),
        indented("[^1]: ", "\n    "),
        "文\n|".to_owned() + &plain.replacen('\n', "|\n", 1),
        "#\n".to_owned() + &plain,
    ];
    for shape in shapes {
        let text = (shape + "\n\n").repeat(4);
        let (kept, ..) = prepare(&text).unwrap();
        let options =
            Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_TASKLISTS;
        let cells = Parser::new_ext(&kept, options)
            .filter(|event| matches!(event, Event::Start(Tag::TableCell)))
            .count();
        let head: String = text.chars().skip(990).take(40).collect();
        assert!(cells > 50_000, "表として読まれない: {cells} {head:?}");
        assert!(cells <= MAX_PADDED_CELLS + kept.len(), "{cells} {head:?}");
    }
}

#[test]
fn ordinary_texts_are_not_cut_by_the_estimate() {
    let section = "題\n---\n文 | と | 文\n続き\n\n---\n\n| 名前 | 説明 | 値 |\n|:--|:-:|--:|\n\
        | a | b |\n| c |\n| d \\| e | f | g |\n\n```\n|-|-|-|\na\n```\n\n> |a|b|\n> |-|-|\n> |c|\n\n";
    let text = section.repeat(100) + &"---\n\n".repeat(500);
    let (kept, end, cut) = prepare(&text).unwrap();
    assert_eq!((kept, end, cut), (text, TextEnd::Whole, Vec::new()));
}

/// JPEG の画像と、見出しと、かっこの隣の太字を並べた説明書。
#[test]
fn a_readme_with_a_jpeg_and_headings_comes_out_in_order() {
    let tmp = TempPath::under_target("md-readme-jpeg");
    let jpeg = b"\xff\xd8\xff\xc0\x00\x0b\x08\x00\x02\x00\x03\x01\x01\x11\x00";
    std::fs::write(tmp.path().join("cover.jpg"), jpeg).unwrap();
    let text = "# ふたりの名前\r\n\r\n![表紙](cover.jpg)\r\n\r\n短い紹介。\r\n**「大事」**です。\r\n\r\n\
        ## 入れ方\r\n\r\n1. 落とす\r\n2. 選ぶ\r\n\r\n### 連絡先\r\n\r\n- 配布: https://example.com/a\r\n";
    let result = convert(text, tmp.path()).unwrap();
    assert!(result.cut.is_empty());
    assert_eq!(
        shown(&result.blocks),
        [
            "0#1 {b:ふたりの名前}",
            "0 image:表紙",
            "0 短い紹介。\n{b:「大事」}です。",
            "0#2 {b:入れ方}",
            "1[1.] 落とす",
            "1[2.] 選ぶ",
            "0#3 {b:連絡先}",
            "1[•] 配布:",
            "1 link:https://example.com/a",
        ]
    );
}

/// PNG の画像と、相対パスのリンクを並べた説明書。
#[test]
fn a_readme_with_a_png_and_relative_links_comes_out_in_order() {
    let tmp = TempPath::under_target("md-readme-png");
    std::fs::write(tmp.path().join("thumbnail.png"), PNG).unwrap();
    let text = "<p align=\"center\">\n  <b>名前</b>\n</p>\n\n![thumbnail](thumbnail.png)\n\n\
        詳しくは [GHOST.md](GHOST.md) と [サイト](site/) を見る。\n\n\
        | 場所 | 中身 |\n|---|---|\n| [site/](site/) | 頁 |\n\n---\n\n[許諾](LICENSE)\n";
    let result = convert(text, tmp.path()).unwrap();
    assert!(result.cut.is_empty());
    assert_eq!(
        shown(&result.blocks),
        [
            "0 名前",
            "0 image:thumbnail",
            "0 詳しくは GHOST.md と サイト（site/） を見る。",
            "0 table:[Left, Left] 0 {b:場所}|0 {b:中身} / 0 site/|0 頁",
            "0 rule",
            "0 許諾（LICENSE）",
        ]
    );
}

/// コードブロックと、そのままの URL を並べた説明書。
#[test]
fn a_readme_with_code_and_bare_urls_comes_out_in_order() {
    let text = "# 名前\n\n配布元 https://example.com/ghost （予備 http://example.org/b_c ）\n\n\
        ## 置き方\n\n```\nghost/\n  master/\n```\n\n続けて:\n\n```sh\nrun https://example.com/x\n```\n\n\
        https://example.com/end\n";
    assert_eq!(
        shown(&whole(text)),
        [
            "0#1 {b:名前}",
            "0 配布元 https://example.com/ghost （予備 http://example.org/b_c ）",
            "0 link:https://example.com/ghost",
            "0 link:http://example.org/b_c",
            "0#2 {b:置き方}",
            "0 code:ghost/\n  master/",
            "0 続けて:",
            "0 code:run https://example.com/x",
            "0 link:https://example.com/end",
        ]
    );
}
