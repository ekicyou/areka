//! MAKOTO/2.0 の要求のバイト列と応答の読みを、符号化器から導かない定数で固定する。

use super::*;

const NEGOTIATE_UTF_8: CharsetPolicy = CharsetPolicy::Negotiate(Charset::UTF_8);

fn iso_2022_jp() -> Charset {
    Charset::for_label("iso-2022-jp").unwrap()
}

fn outcome(bytes: &[u8]) -> MakotoOutcome {
    parse_reply(bytes, NEGOTIATE_UTF_8).outcome
}

fn translated(text: &str) -> MakotoOutcome {
    MakotoOutcome::Translated(text.to_owned())
}

fn unusable(reason: UnusableReason) -> MakotoOutcome {
    MakotoOutcome::Unusable(reason)
}

// ---- 要求 --------------------------------------------------------------------

#[test]
fn request_bytes_are_fixed_per_charset() {
    let families: [(Charset, &[u8]); 3] = [
        (
            Charset::UTF_8,
            b"EXECUTE MAKOTO/2.0\r\nSender: areka\r\nString:  \\0\xE8\xA1\xA8\xE9\xAD\x82\\e\r\nCharset: UTF-8\r\n\r\n",
        ),
        (
            Charset::SHIFT_JIS,
            b"EXECUTE MAKOTO/2.0\r\nSender: areka\r\nString:  \\0\x95\x5C\x8D\xB0\\e\r\nCharset: Shift_JIS\r\n\r\n",
        ),
        (
            iso_2022_jp(),
            b"EXECUTE MAKOTO/2.0\r\nSender: areka\r\nString:  \\0\x1B$B\x49\x3D\x3A\x32\x1B(B\\e\r\nCharset: ISO-2022-JP\r\n\r\n",
        ),
    ];
    for (charset, bytes) in families {
        assert_eq!(
            build_execute("areka", " \\0表魂\\e", charset),
            Ok(EncodedExecute {
                bytes: bytes.to_vec(),
                removed: 0
            }),
            "{}",
            charset.name()
        );
    }
}

#[test]
fn line_breaks_and_nul_are_removed_and_counted() {
    let built = build_execute("areka", "a\r\nb\nc\rd\0e", Charset::UTF_8).unwrap();
    assert_eq!(built.removed, 5);
    assert_eq!(
        built.bytes,
        b"EXECUTE MAKOTO/2.0\r\nSender: areka\r\nString: abcde\r\nCharset: UTF-8\r\n\r\n"
    );
}

#[test]
fn unencodable_characters_make_no_request_and_are_counted() {
    assert_eq!(
        build_execute("areka", "あ😀い😀\n", Charset::SHIFT_JIS),
        Err(Unencodable(2))
    );
    assert_eq!(
        build_execute("areka", "あ\u{1B}", iso_2022_jp()),
        Err(Unencodable(1))
    );
    assert!(build_execute("areka", "あ😀", Charset::UTF_8).is_ok());
}

// ---- 応答の結果 --------------------------------------------------------------

#[test]
fn status_200_with_string_is_translated() {
    assert_eq!(
        parse_reply(
            b"MAKOTO/2.0 200 OK\r\nCharset: UTF-8\r\nString: \\0a: b\\e\r\n\r\n",
            NEGOTIATE_UTF_8
        ),
        MakotoReply {
            outcome: translated("\\0a: b\\e"),
            charset_header: Some("UTF-8".to_owned()),
            decode_had_errors: false,
        }
    );
}

#[test]
fn empty_string_is_a_translation() {
    for value in ["String: ", "String:"] {
        let reply = format!("MAKOTO/2.0 200 OK\r\n{value}\r\n\r\n");
        assert_eq!(outcome(reply.as_bytes()), translated(""), "{value:?}");
    }
}

#[test]
fn only_one_space_after_the_colon_is_dropped() {
    for (line, expected) in [
        ("String:x", "x"),
        ("String: x", "x"),
        ("String:  x  ", " x  "),
        ("String:\tx\t", "\tx\t"),
        ("String: \tx", "\tx"),
        ("String:\u{3000}x", "\u{3000}x"),
    ] {
        let reply = format!("MAKOTO/2.0 200 OK\r\n{line}\r\n\r\n");
        assert_eq!(outcome(reply.as_bytes()), translated(expected), "{line:?}");
    }
}

#[test]
fn status_204_is_no_content_even_with_string() {
    assert_eq!(
        outcome(b"MAKOTO/2.0 204 No Content\r\n\r\n"),
        MakotoOutcome::NoContent
    );
    assert_eq!(
        outcome(b"MAKOTO/2.0 204 No Content\r\nString: x\r\n\r\n"),
        MakotoOutcome::NoContent
    );
}

#[test]
fn other_statuses_are_unusable_with_the_code() {
    for status in [201, 311, 400, 500] {
        let reply = format!("MAKOTO/2.0 {status} Other\r\nCharset: Shift_JIS\r\nString: x\r\n\r\n");
        assert_eq!(
            parse_reply(reply.as_bytes(), NEGOTIATE_UTF_8),
            MakotoReply {
                outcome: unusable(UnusableReason::Status(status)),
                charset_header: Some("Shift_JIS".to_owned()),
                decode_had_errors: false,
            }
        );
    }
}

#[test]
fn status_200_without_string_is_unusable() {
    assert_eq!(
        outcome(b"MAKOTO/2.0 200 OK\r\nCharset: UTF-8\r\nValue: x\r\n\r\n"),
        unusable(UnusableReason::NoString)
    );
}

#[test]
fn replies_that_are_not_makoto_carry_no_charset() {
    let replies: [&[u8]; 6] = [
        b"SHIORI/3.0 500 Internal Server Error\r\nCharset: Shift_JIS\r\n\r\n",
        b"SHIORI/3.0 200 OK\r\nCharset: Shift_JIS\r\nString: x\xFF\r\n\r\n",
        b"MAKOTO/2.0 OK\r\nCharset: Shift_JIS\r\nString: 200\r\n\r\n",
        b"\r\nMAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString: x\r\n\r\n",
        b"\xFF\xFE",
        b"",
    ];
    for reply in replies {
        assert_eq!(
            parse_reply(reply, NEGOTIATE_UTF_8),
            MakotoReply {
                outcome: unusable(UnusableReason::NotMakoto),
                charset_header: None,
                decode_had_errors: false,
            },
            "{}",
            reply.escape_ascii()
        );
    }
}

#[test]
fn header_case_order_unknown_names_and_bare_lf_do_not_matter() {
    let replies: [&[u8]; 4] = [
        b"MAKOTO/2.0 200 OK\r\nsTRING: \x95\x5C\r\nX-Unknown: y\r\ncHARSET: Shift_JIS\r\n\r\n",
        b"MAKOTO/2.0 200 OK\r\nCHARSET: Shift_JIS\r\nno colon\r\nSTRING: \x95\x5C\r\n\r\n",
        b"MAKOTO/2.0 200 OK\nString : \x95\x5C\nCharset : Shift_JIS\n\n",
        b"MAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString: old\r\nString: \x95\x5C",
    ];
    for reply in replies {
        let read = parse_reply(reply, NEGOTIATE_UTF_8);
        assert_eq!(read.outcome, translated("表"), "{}", reply.escape_ascii());
        assert_eq!(read.charset_header.as_deref(), Some("Shift_JIS"));
    }
}

// ---- 応答の文字コード ----------------------------------------------------------

#[test]
fn reply_charset_decodes_the_string() {
    let replies: [&[u8]; 2] = [
        b"MAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString:  \x95\x5C\x8D\xB0 \r\n\r\n",
        b"MAKOTO/2.0 200 OK\r\nCharset: ISO-2022-JP\r\nString:  \x1B$B\x49\x3D\x3A\x32\x1B(B \r\n\r\n",
    ];
    for reply in replies {
        assert_eq!(
            outcome(reply),
            translated(" 表魂 "),
            "{}",
            reply.escape_ascii()
        );
    }
}

#[test]
fn missing_or_unknown_charset_falls_back_to_the_sent_one() {
    for (header, raw) in [
        ("", None),
        ("Charset: nonsense \r\n", Some("nonsense ")),
        ("Charset: UTF-16LE\r\n", Some("UTF-16LE")),
    ] {
        let mut reply = format!("MAKOTO/2.0 200 OK\r\n{header}String: ").into_bytes();
        reply.extend(b"\x95\x5C\r\n\r\n");
        let read = parse_reply(&reply, CharsetPolicy::Negotiate(Charset::SHIFT_JIS));
        assert_eq!(read.outcome, translated("表"), "{header:?}");
        assert_eq!(read.charset_header.as_deref(), raw);
        assert!(!read.decode_had_errors);
    }
}

#[test]
fn forced_charset_ignores_the_reply_charset() {
    let read = parse_reply(
        b"MAKOTO/2.0 200 OK\r\nCharset: UTF-8\r\nString: \x95\x5C\r\n\r\n",
        CharsetPolicy::Force(Charset::SHIFT_JIS),
    );
    assert_eq!(read.outcome, translated("表"));
    assert_eq!(read.charset_header.as_deref(), Some("UTF-8"));
    assert!(!read.decode_had_errors);
}

#[test]
fn broken_bytes_are_replaced_and_reported() {
    let read = parse_reply(
        b"MAKOTO/2.0 200 OK\r\nCharset: UTF-8\r\nString: a\xFFb\r\n\r\n",
        NEGOTIATE_UTF_8,
    );
    assert_eq!(read.outcome, translated("a\u{FFFD}b"));
    assert!(read.decode_had_errors);
}
