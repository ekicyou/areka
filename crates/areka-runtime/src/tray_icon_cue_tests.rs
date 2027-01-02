use super::*;
use areka_parsers::sakura::{Instruction, parse};

fn file(written: &str) -> PictureField {
    PictureField::File {
        written: written.to_string(),
        numbered: false,
    }
}

fn numbered(written: &str) -> PictureField {
    PictureField::File {
        written: written.to_string(),
        numbered: true,
    }
}

/// 余分の無い差し替え。
fn set(picture: PictureField, text: Option<&str>) -> ParsedTag<'static> {
    ParsedTag {
        directive: TrayIconDirective::Set {
            picture,
            text: text.map(str::to_string),
        },
        playback: vec![],
        text_option: None,
        extra: vec![],
    }
}

fn reset() -> ParsedTag<'static> {
    ParsedTag {
        directive: TrayIconDirective::Reset,
        playback: vec![],
        text_option: None,
        extra: vec![],
    }
}

fn picture_of(args: &[&str]) -> PictureField {
    match parse_tray_icon(args).expect("断られないこと").directive {
        TrayIconDirective::Set { picture, .. } => picture,
        TrayIconDirective::Reset => panic!("{args:?}: 取り消しでないこと"),
    }
}

/// 台本を字句から読み、`tasktrayicon` より後ろの引数を返す。
fn script_args(script: &str) -> Vec<String> {
    parse(script)
        .into_iter()
        .find_map(|instruction| match instruction {
            Instruction::GenericCommand { raw_args, .. }
                if raw_args.first().is_some_and(|arg| arg == "tasktrayicon") =>
            {
                Some(raw_args[1..].to_vec())
            }
            _ => None,
        })
        .expect("差し替えのタグが在ること")
}

// ---------------------------------------------------------------- ファイル名の欄

#[test]
fn missing_file_field_and_empty_file_field_differ() {
    let missing = ["tasktrayicon"];
    let empty = ["tasktrayicon", ""];
    assert_eq!(parse_tray_icon(&missing[1..]), Err(TagRefusal::NoFileField));
    assert_eq!(
        parse_tray_icon(&empty[1..]),
        Ok(set(PictureField::Restore, None))
    );
}

#[test]
fn reset_ignores_everything_after_it() {
    assert_eq!(parse_tray_icon(&["--reset"]), Ok(reset()));
    assert_eq!(
        parse_tray_icon(&["--reset", "text", "--duration=50", "--foo", "rest"]),
        Ok(reset())
    );
}

#[test]
fn option_in_file_field_is_refused() {
    for option in [
        "--duration=50",
        "--runcount=2",
        "--interval=random",
        "--duration",
        "--runcount",
        "--interval",
        "--foo",
        "--foo=1",
        "--Duration=50",
        "--Reset",
        "--reset=1",
        "--reset=",
    ] {
        assert_eq!(
            parse_tray_icon(&[option, "text"]),
            Err(TagRefusal::OptionInFileField(option)),
            "{option}"
        );
    }
}

#[test]
fn file_name_is_kept_as_written() {
    for written in [
        "alert.png",
        "icon/Alert.ICO",
        "-- 値",
        "--5",
        "---",
        "--",
        "--値",
        "-reset",
        " --reset",
    ] {
        assert_eq!(
            parse_tray_icon(&[written]),
            Ok(set(file(written), None)),
            "{written}"
        );
    }
}

// ---------------------------------------------------------------- テキストの欄

#[test]
fn missing_or_empty_text_leaves_text_unchanged() {
    assert_eq!(parse_tray_icon(&["a.png"]), Ok(set(file("a.png"), None)));
    assert_eq!(
        parse_tray_icon(&["a.png", ""]),
        Ok(set(file("a.png"), None))
    );
}

#[test]
fn text_is_kept_as_written() {
    for text in ["お知らせがあります", " ", "-- 値", "--5", "---", "--値"] {
        assert_eq!(
            parse_tray_icon(&["a.png", text]),
            Ok(set(file("a.png"), Some(text))),
            "{text}"
        );
    }
}

#[test]
fn empty_file_name_with_text_restores_picture_and_sets_text() {
    assert_eq!(
        parse_tray_icon(&["", "text"]),
        Ok(set(PictureField::Restore, Some("text")))
    );
}

#[test]
fn playback_option_in_text_field_is_not_text() {
    for option in [
        "--duration=50",
        "--runcount=2",
        "--interval=periodic",
        "--duration",
        "--runcount",
        "--interval",
        "--duration=",
        "--runcount=abc",
    ] {
        assert_eq!(
            parse_tray_icon(&["a.gif", option]),
            Ok(ParsedTag {
                playback: vec![option],
                ..set(file("a.gif"), None)
            }),
            "{option}"
        );
    }
}

#[test]
fn reset_or_unknown_option_in_text_field_is_reported_and_not_text() {
    for option in ["--reset", "--foo", "--Duration=50", "--reset=1"] {
        assert_eq!(
            parse_tray_icon(&["a.png", option]),
            Ok(ParsedTag {
                text_option: Some(option),
                ..set(file("a.png"), None)
            }),
            "{option}"
        );
    }
}

// ---------------------------------------------------------------- 3 番目から後ろ

#[test]
fn playback_options_after_text_are_collected_in_order() {
    assert_eq!(
        parse_tray_icon(&[
            "a.gif",
            "text",
            "--runcount=2",
            "--duration",
            "--interval=x"
        ]),
        Ok(ParsedTag {
            playback: vec!["--runcount=2", "--duration", "--interval=x"],
            ..set(file("a.gif"), Some("text"))
        })
    );
}

#[test]
fn one_value_right_after_interval_belongs_to_it() {
    for interval in ["--interval=random", "--interval=", "--interval"] {
        assert_eq!(
            parse_tray_icon(&["a.gif", interval, "5", "お知らせ"]),
            Ok(ParsedTag {
                playback: vec![interval, "5"],
                extra: vec!["お知らせ"],
                ..set(file("a.gif"), None)
            }),
            "テキストの欄の {interval}"
        );
        assert_eq!(
            parse_tray_icon(&["a.gif", "text", interval, "5", "6"]),
            Ok(ParsedTag {
                playback: vec![interval, "5"],
                extra: vec!["6"],
                ..set(file("a.gif"), Some("text"))
            }),
            "3 番目の {interval}"
        );
    }
    assert_eq!(
        parse_tray_icon(&["a.gif", "text", "--interval", "", "6"]),
        Ok(ParsedTag {
            playback: vec!["--interval", ""],
            extra: vec!["6"],
            ..set(file("a.gif"), Some("text"))
        }),
        "空の値"
    );
}

#[test]
fn option_right_after_interval_is_not_its_value() {
    assert_eq!(
        parse_tray_icon(&["a.gif", "--interval", "--duration=50", "5"]),
        Ok(ParsedTag {
            playback: vec!["--interval", "--duration=50"],
            extra: vec!["5"],
            ..set(file("a.gif"), None)
        })
    );
    assert_eq!(
        parse_tray_icon(&["a.gif", "--interval", "--foo", "5"]),
        Ok(ParsedTag {
            playback: vec!["--interval"],
            extra: vec!["--foo", "5"],
            ..set(file("a.gif"), None)
        })
    );
}

#[test]
fn value_after_other_options_is_extra() {
    for option in ["--duration=50", "--runcount"] {
        assert_eq!(
            parse_tray_icon(&["a.gif", "text", option, "5"]),
            Ok(ParsedTag {
                playback: vec![option],
                extra: vec!["5"],
                ..set(file("a.gif"), Some("text"))
            }),
            "{option}"
        );
    }
    assert_eq!(
        parse_tray_icon(&["a.gif", "--Interval=random", "5"]),
        Ok(ParsedTag {
            text_option: Some("--Interval=random"),
            extra: vec!["5"],
            ..set(file("a.gif"), None)
        })
    );
}

#[test]
fn remaining_arguments_are_extra() {
    assert_eq!(
        parse_tray_icon(&["a.png", "text", "rest", "", "--reset", "--foo"]),
        Ok(ParsedTag {
            extra: vec!["rest", "", "--reset", "--foo"],
            ..set(file("a.png"), Some("text"))
        })
    );
}

// ---------------------------------------------------------------- 連番の印

#[test]
fn only_duration_with_ico_is_numbered() {
    for args in [
        ["a.ico", "--duration=50", ""],
        ["a.ico", "--duration", ""],
        ["a.ico", "text", "--duration=x"],
        ["a.ico", "--interval", "--duration=50"],
    ] {
        assert_eq!(picture_of(&args), numbered("a.ico"), "{args:?}");
    }
    assert_eq!(picture_of(&["A.ICO", "--duration=50"]), numbered("A.ICO"));

    for (args, written) in [
        (["a.ico", "text"], "a.ico"),
        (["a.ico", "--runcount=2"], "a.ico"),
        (["a.ico", "--Duration=50"], "a.ico"),
        (["a.ico", "--durations=50"], "a.ico"),
        (["a.gif", "--duration=50"], "a.gif"),
        (["a.ico.png", "--duration=50"], "a.ico.png"),
        (["aico", "--duration=50"], "aico"),
    ] {
        assert_eq!(picture_of(&args), file(written), "{args:?}");
    }
    assert_eq!(
        picture_of(&["", "--duration=50"]),
        PictureField::Restore,
        "空のファイル名に連番の印は無い"
    );
}

// ---------------------------------------------------------------- 台本の字句から

#[test]
fn script_text_reaches_each_field() {
    for (script, expected) in [
        (r"\![set,tasktrayicon]", Err(TagRefusal::NoFileField)),
        (
            r"\![set,tasktrayicon,]",
            Ok(set(PictureField::Restore, None)),
        ),
        (
            r"\![set,tasktrayicon,,text]",
            Ok(set(PictureField::Restore, Some("text"))),
        ),
        (r"\![set,tasktrayicon,--reset]", Ok(reset())),
        (
            r"\![set,tasktrayicon,a.gif,--interval=random,5]",
            Ok(ParsedTag {
                playback: vec!["--interval=random", "5"],
                ..set(file("a.gif"), None)
            }),
        ),
    ] {
        let args = script_args(script);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        assert_eq!(parse_tray_icon(&args), expected, "{script}");
    }
}
