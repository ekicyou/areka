use super::TokenKind::{self, Ident, Lifetime, Literal, Punct};
use super::{LexFault, lex};
use crate::error::SourceReason;

fn texts(source: &str) -> Vec<&str> {
    lex(source).unwrap().iter().map(|t| t.text).collect()
}

fn kinds(source: &str) -> Vec<(TokenKind, &str)> {
    let tokens = lex(source).unwrap();
    tokens.iter().map(|t| (t.kind, t.text)).collect()
}

fn lines(source: &str) -> Vec<(&str, u32)> {
    let tokens = lex(source).unwrap();
    tokens.iter().map(|t| (t.text, t.line)).collect()
}

#[track_caller]
fn assert_one_literal(literal: &str) {
    let source = format!("a {literal} b");
    assert_eq!(
        kinds(&source),
        [(Ident, "a"), (Literal, literal), (Ident, "b")]
    );
}

#[track_caller]
fn assert_unbalanced(source: &str, line: u32) {
    let fault = lex(source).unwrap_err();
    assert!(
        matches!(fault, LexFault { line: l, reason: SourceReason::Unbalanced } if l == line),
        "{source:?}: {fault:?}"
    );
}

#[track_caller]
fn assert_unclosed(source: &str, line: u32) {
    let fault = lex(source).unwrap_err();
    assert!(
        matches!(fault, LexFault { line: l, reason: SourceReason::UnclosedLiteral } if l == line),
        "{source:?}: {fault:?}"
    );
}

#[test]
fn line_and_doc_comments_are_dropped() {
    let source = "//! use a::b; (\n/// \"open\n// it's\nx // }\n/** use c; { */ y";
    assert_eq!(lines(source), [("x", 4), ("y", 5)]);
    assert_eq!(texts("x //"), ["x"]);
}

#[test]
fn nested_block_comments_are_dropped() {
    let source = "a /* 1 /* 2 \n ( */ still \" */ b /**/ c /***/ d /*/ e */ f";
    assert_eq!(
        lines(source),
        [("a", 1), ("b", 2), ("c", 2), ("d", 2), ("f", 2)]
    );
}

#[test]
fn comment_marks_inside_strings_do_not_start_comments() {
    assert_eq!(texts(r#""/*" x "//" y"#), [r#""/*""#, "x", r#""//""#, "y"]);
}

#[test]
fn quoted_strings_are_one_literal() {
    for literal in [
        r#""""#,
        r#""use a::b; { (""#,
        r#""a\"b\\""#,
        r#"b"\x00\"""#,
        r#"c"x""#,
        r#""日本\語""#,
    ] {
        assert_one_literal(literal);
    }
}

#[test]
fn raw_strings_are_one_literal() {
    for literal in [
        r##"r"\""##,
        r###"r#"a "quoted" { "#"###,
        r####"r##"a "# b"##"####,
        r###"br#"""#"###,
        r###"cr#"\"#"###,
    ] {
        assert_one_literal(literal);
    }
}

#[test]
fn chars_and_bytes_are_literals() {
    for literal in [
        "'a'",
        "'('",
        "'\"'",
        r"'\''",
        r"'\\'",
        r"'\n'",
        r"'\u{1F600}'",
        "'あ'",
        "'。'",
        "' '",
        r"b'\''",
        "b'{'",
        "b'x'",
    ] {
        assert_one_literal(literal);
    }
}

#[test]
fn lifetimes_are_told_from_chars() {
    assert_eq!(
        kinds("&'a T<'a,'b> 'static '_ 'a' 'outer: 'r#fn"),
        [
            (Punct, "&"),
            (Lifetime, "'a"),
            (Ident, "T"),
            (Punct, "<"),
            (Lifetime, "'a"),
            (Punct, ","),
            (Lifetime, "'b"),
            (Punct, ">"),
            (Lifetime, "'static"),
            (Lifetime, "'_"),
            (Literal, "'a'"),
            (Lifetime, "'outer"),
            (Punct, ":"),
            (Lifetime, "'r#fn"),
        ]
    );
}

#[test]
fn raw_identifiers_lose_their_prefix() {
    assert_eq!(
        kinds("r#type br r b c _x 名前2"),
        [
            (Ident, "type"),
            (Ident, "br"),
            (Ident, "r"),
            (Ident, "b"),
            (Ident, "c"),
            (Ident, "_x"),
            (Ident, "名前2"),
        ]
    );
}

#[test]
fn numbers_are_one_literal() {
    for literal in [
        "0", "1_u32", "1.0", "1.0e-3", "1e+3", "2E5", "1.", "0xE", "0b01_u8", "1.5f32",
    ] {
        assert_one_literal(literal);
    }
}

#[test]
fn numbers_stop_before_ranges_methods_and_operators() {
    assert_eq!(texts("0..10"), ["0", ".", ".", "10"]);
    assert_eq!(texts("0xE+1"), ["0xE", "+", "1"]);
    assert_eq!(texts("1.max(2)"), ["1", ".", "max", "(", "2", ")"]);
    assert_eq!(texts("x.0.1.y"), ["x", ".", "0.1", ".", "y"]);
    assert_eq!(texts("x.0.y"), ["x", ".", "0", ".", "y"]);
}

#[test]
fn path_and_arrows_are_one_token() {
    assert_eq!(
        texts("a::b<c>->d=>e >= :: <<"),
        [
            "a", "::", "b", "<", "c", ">", "->", "d", "=>", "e", ">", "=", "::", "<", "<"
        ]
    );
}

#[test]
fn brackets_point_at_each_other_and_others_at_themselves() {
    let tokens = lex("f({ [x] }) '(' <").unwrap();
    let mates: Vec<u32> = tokens.iter().map(|t| t.mate).collect();
    //                f  (  {  [  x  ]  }  ) '(' <
    assert_eq!(mates, [0, 7, 6, 5, 4, 3, 2, 1, 8, 9]);
}

#[test]
fn unbalanced_brackets_fail_with_their_line() {
    assert_unbalanced("a\n(b\n]", 3);
    assert_unbalanced("a\n}", 2);
    assert_unbalanced("{\n(\n)\n", 1);
    assert_unbalanced("{\n(\n", 2);
}

#[test]
fn unclosed_literals_and_comments_fail_with_their_first_line() {
    assert_unclosed("a\n\"b\nc", 2);
    assert_unclosed("\n\nr#\"b\"\n", 3);
    assert_unclosed("a\n/* /* */\n", 2);
    assert_unclosed("a '\\n", 1);
    assert_unclosed("a\n'(\n'", 2);
    assert_unclosed("b'", 1);
    assert_unclosed("\"a\\", 1);
}

#[test]
fn lines_after_multi_line_strings_stay_right() {
    assert_eq!(
        lines("\"a\n\\\nb\" x\nr\"\n\" y"),
        [("\"a\n\\\nb\"", 1), ("x", 3), ("r\"\n\"", 4), ("y", 5)]
    );
}

#[test]
fn crlf_counts_lines_like_lf() {
    assert_eq!(
        lines("a // c\r\nb\r\n\"x\r\ny\" d"),
        [("a", 1), ("b", 2), ("\"x\r\ny\"", 3), ("d", 4)]
    );
}

#[test]
fn a_shebang_is_dropped_but_an_inner_attribute_is_not() {
    assert_eq!(lines("#!/usr/bin/env (run\nx"), [("x", 2)]);
    assert_eq!(texts("#![a]"), ["#", "!", "[", "a", "]"]);
    assert_eq!(texts("#! [a]"), ["#", "!", "[", "a", "]"]);
}

#[test]
fn empty_source_has_no_tokens() {
    assert_eq!(texts(""), [""; 0]);
}
