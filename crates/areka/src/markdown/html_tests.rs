//! HTML のタグの落とし方・閉じるまでの持ち越し・落とした数のテスト。

use std::time::{Duration, Instant};

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use super::HtmlStripper;

/// 1 度だけ渡したときの、残った文・落とした数・閉じるのを待っているか。
fn once(html: &str) -> (String, usize, bool) {
    let mut stripper = HtmlStripper::default();
    let kept = stripper.strip(html);
    (kept, stripper.dropped, stripper.is_hiding())
}

fn kept(text: &str, dropped: usize) -> (String, usize, bool) {
    (text.to_owned(), dropped, false)
}

fn hiding(text: &str, dropped: usize) -> (String, usize, bool) {
    (text.to_owned(), dropped, true)
}

/// Markdown の読み取りが渡す区切りのまま通し、残った文を出来事ごとに返す。
fn through_parser(markdown: &str) -> (Vec<String>, HtmlStripper) {
    let mut stripper = HtmlStripper::default();
    let (mut out, mut block) = (Vec::new(), None);
    for event in Parser::new(markdown) {
        let text = match event {
            Event::Start(Tag::HtmlBlock) => {
                block = Some(String::new());
                continue;
            }
            Event::Html(line) => {
                block.as_mut().unwrap().push_str(&line);
                continue;
            }
            Event::End(TagEnd::HtmlBlock) => stripper.strip(&block.take().unwrap()),
            Event::InlineHtml(tag) => stripper.strip(&tag),
            Event::Text(text) => stripper.text(&text).to_owned(),
            _ => continue,
        };
        if !text.trim().is_empty() {
            out.push(text.trim().to_owned());
        }
    }
    (out, stripper)
}

#[test]
fn tags_go_and_the_text_between_them_stays() {
    assert_eq!(once("前<b>太い</b>後"), kept("前太い後", 2));
    assert_eq!(
        once("<div align=\"center\">\n  <p>文</p>\n</div>\n"),
        kept("\n  文\n\n", 4)
    );
    assert_eq!(once("<!DOCTYPE html>文<?xml version='1'?>"), kept("文", 2));
    assert_eq!(once("<img src=x onerror=alert(1)>&amp;"), kept("&amp;", 1));
}

#[test]
fn br_becomes_a_line_break() {
    assert_eq!(
        once("a<br>b<BR/>c<br />d<br\nclass=x>e"),
        kept("a\nb\nc\nd\ne", 4)
    );
    assert_eq!(once("a<broken>b"), kept("ab", 1));
}

#[test]
fn a_less_than_sign_that_begins_no_tag_stays() {
    for text in ["1 < 2", "<3", "<", "a<", "<<", "<あ>", "< b>"] {
        assert_eq!(once(text), kept(text, 0), "{text}");
    }
    assert_eq!(once("<<b>x"), kept("<x", 1));
}

#[test]
fn a_tag_may_span_lines() {
    assert_eq!(
        once("前<a\n  href=\"x\"\r\n  title='y'\n>中</a\n>後"),
        kept("前中後", 2)
    );
}

#[test]
fn a_quoted_greater_than_sign_does_not_end_the_tag() {
    assert_eq!(once(r#"<a title="1 > 0">中</a>"#), kept("中", 2));
    assert_eq!(once("<a title = '\">'>中"), kept("中", 1));
    assert_eq!(once("<a title=\"'>\">中"), kept("中", 1));
}

#[test]
fn a_quote_outside_a_value_opens_nothing() {
    assert_eq!(once(r#"<p class="a"">中</p>"#), kept("中", 2));
    assert_eq!(once("<p it's>中"), kept("中", 1));
}

#[test]
fn a_tag_without_an_end_drops_the_rest_of_the_piece_only() {
    assert_eq!(once("前<div class=\"a\""), kept("前", 1));
    assert_eq!(once("前<div class=\"a>中</div>"), kept("前", 1));
    let mut stripper = HtmlStripper::default();
    stripper.strip("<div class=\"a>");
    assert_eq!(stripper.text("次の文"), "次の文");
}

#[test]
fn script_style_and_comments_lose_their_contents() {
    assert_eq!(
        once("前<script>if (a<b) x('</b>')</script>後"),
        kept("前後", 2)
    );
    assert_eq!(once("前<STYLE type=a>p{}</Style\n>後"), kept("前後", 2));
    assert_eq!(once("前<!-- <b>x</b> > -- -->後"), kept("前後", 1));
    assert_eq!(
        once("<script>a</scripts>b</script x=\">\">後"),
        kept("後", 2)
    );
    assert_eq!(once("<script><!--</script>後"), kept("後", 2));
    assert_eq!(once("<!--<script>-->後"), kept("後", 1));
    assert_eq!(once("<scripts>中</scripts>"), kept("中", 2));
}

#[test]
fn the_shortest_comments_are_closed() {
    assert_eq!(once("<!-->a<!--->b<!---->c"), kept("abc", 3));
}

#[test]
fn a_close_that_nothing_waits_for_is_a_plain_tag() {
    assert_eq!(once("a</script>b-->c"), kept("ab-->c", 1));
}

#[test]
fn a_forgotten_close_hides_everything_after() {
    for open in [
        "<script>",
        "<style media=x>",
        "<!--",
        "<script/>",
        "<script",
        "<style a=\"",
    ] {
        let mut stripper = HtmlStripper::default();
        assert_eq!(stripper.strip(&format!("前{open}")), "前", "{open}");
        assert_eq!(stripper.text("次の <文"), "", "{open}");
        assert_eq!(stripper.strip("<b>また</b>次<br>"), "", "{open}");
        assert!(stripper.is_hiding(), "{open}");
        assert_eq!(stripper.dropped, 1, "{open}");
    }
    assert_eq!(once("<script>a</style>-->b"), hiding("", 1));
    assert_eq!(once("<!-- a</script>b"), hiding("", 1));
}

#[test]
fn a_close_in_a_later_piece_ends_the_hiding() {
    let mut stripper = HtmlStripper::default();
    assert_eq!(stripper.strip("前<script>a"), "前");
    assert_eq!(stripper.text("b"), "");
    assert_eq!(stripper.strip("</script>後<i>"), "後");
    assert_eq!((stripper.dropped, stripper.is_hiding()), (3, false));

    assert_eq!(stripper.strip("<!-- a"), "");
    assert_eq!(stripper.text("b --> 後 --> <"), " 後 --> <");
    assert_eq!((stripper.dropped, stripper.is_hiding()), (4, false));
}

#[test]
fn a_close_beyond_a_blank_line_is_found_in_what_the_parser_hands_over() {
    let (out, stripper) =
        through_parser("<div><script>\nalert(1)\n\nalert(2)\n\n</script></div>\n\n後の**文**\n");
    assert_eq!(out, ["後の", "文"]);
    assert_eq!((stripper.dropped, stripper.is_hiding()), (4, false));

    let (out, stripper) =
        through_parser("<div>前<!-- a\n\n- b\n\nc -->後</div>\n\n<script>\n\nx\n</script >\n\n終");
    assert_eq!(out, ["前", "後", "終"]);
    assert_eq!((stripper.dropped, stripper.is_hiding()), (5, false));
}

#[test]
fn a_forgotten_close_hides_the_rest_of_what_the_parser_hands_over() {
    let (out, stripper) = through_parser("前\n\n<div><style>\np{}\n\n# 見出し\n\n文 <b>x</b>\n");
    assert_eq!(out, ["前"]);
    assert_eq!((stripper.dropped, stripper.is_hiding()), (2, true));
}

#[test]
fn hostile_pieces_of_one_mebibyte_finish_in_one_read() {
    for unit in [
        "<",
        "</",
        "<a",
        "<!",
        "<!--",
        "<!-- -->",
        "<script",
        "<script>",
        "<script></script>",
        "<script></script ",
        "<script></scrip",
        "<a b=\"",
        "<a b='\"",
    ] {
        let html = unit.repeat(1024 * 1024 / unit.len());
        let mut stripper = HtmlStripper::default();
        let started = Instant::now();
        stripper.strip(&html);
        stripper.text(&html);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(10), "{unit}: {took:?}");
    }
}
