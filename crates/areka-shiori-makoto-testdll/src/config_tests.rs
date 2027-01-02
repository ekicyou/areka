use super::*;

#[test]
fn no_lines_mean_the_plain_echo() {
    assert_eq!(Settings::parse(""), Ok(Settings::default()));
}

#[test]
fn each_line_selects_its_own_setting() {
    let plain = Settings::default;
    for (text, expected) in [
        (
            "append= 語=1 ",
            Settings {
                append: Some(" 語=1 ".into()),
                ..plain()
            },
        ),
        (
            "reply_charset=shift_jis",
            Settings {
                reply_charset: Some(("shift_jis".into(), encoding_rs::SHIFT_JIS)),
                ..plain()
            },
        ),
        (
            "status=204",
            Settings {
                status: Some(204),
                ..plain()
            },
        ),
        (
            "load=fail",
            Settings {
                load_fail: Some(()),
                ..plain()
            },
        ),
        (
            "hang=request",
            Settings {
                hang_request: Some(()),
                ..plain()
            },
        ),
        (
            "hang=unload",
            Settings {
                hang_unload: Some(()),
                ..plain()
            },
        ),
        (
            "exit=request",
            Settings {
                exit_request: Some(()),
                ..plain()
            },
        ),
        (
            "request_mark=asked.txt",
            Settings {
                request_mark: Some("asked.txt".into()),
                ..plain()
            },
        ),
        (
            "unload_mark=ghost side.txt",
            Settings {
                unload_mark: Some("ghost side.txt".into()),
                ..plain()
            },
        ),
    ] {
        assert_eq!(Settings::parse(text), Ok(expected), "{text}");
    }
}

#[test]
fn lines_combine_with_either_line_ending() {
    assert_eq!(
        Settings::parse("append=a\r\nhang=request\nhang=unload\r\n"),
        Ok(Settings {
            append: Some("a".into()),
            hang_request: Some(()),
            hang_unload: Some(()),
            ..Settings::default()
        })
    );
}

#[test]
fn a_mistyped_line_is_an_error() {
    for text in [
        "apend=a",
        "append",
        "append=",
        " append=a",
        "append=a\n\nload=fail",
        "append=a\nappend=b",
        "reply_charset=Shift-JISS",
        "reply_charset=UTF-16LE",
        "status=abc",
        "status=20",
        "status=1000",
        "status=+204",
        "load=ok",
        "hang=load",
        "exit=unload",
        r"request_mark=sub\a.txt",
        "unload_mark=",
        "unload_mark=..",
        r"unload_mark=sub\a.txt",
    ] {
        assert!(Settings::parse(text).is_err(), "{text:?}");
    }
}
