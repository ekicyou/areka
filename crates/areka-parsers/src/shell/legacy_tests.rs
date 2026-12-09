use super::decode::Reading;
use super::legacy::{LegacyKey, classify, pattern};
use super::model::{DrawMethod, Pattern, ShellIssue};
use crate::shell::PatternWait;

fn row(text: &str) -> Vec<String> {
    super::lexer::lex(&format!("surface0\n{{\n{text}\n}}\n"))
        .into_iter()
        .find_map(|t| match t {
            super::lexer::Token::Brace { mut body, .. } => body.pop(),
            _ => None,
        })
        .expect("1 行")
}

fn map(text: &str) -> (Pattern, Vec<ShellIssue>) {
    let fields = row(text);
    let Some(Ok(LegacyKey::Pattern { index, .. })) = classify(&fields[0]) else {
        panic!("pattern でない: {text}");
    };
    let mut reading = Reading::default();
    reading.begin(&["surface0".to_string()]);
    let p = pattern(index, &fields, &mut reading);
    (p, reading.issues)
}

fn expected(method: &str, surface_id: i64, target: &str, wait: u32, x: i64, y: i64) -> Pattern {
    Pattern {
        index: 0,
        method: DrawMethod::new(method.into()),
        surface_id,
        target: target.into(),
        wait: PatternWait::fixed(wait),
        x,
        y,
    }
}

#[test]
fn classify_three_shapes() {
    assert_eq!(
        classify("0interval"),
        Some(Ok(LegacyKey::Interval { id: 0 }))
    );
    assert_eq!(classify("12option"), Some(Ok(LegacyKey::Option { id: 12 })));
    assert_eq!(
        classify("3pattern10"),
        Some(Ok(LegacyKey::Pattern { id: 3, index: 10 }))
    );
}

#[test]
fn classify_non_digit_keys_are_not_candidates() {
    for key in [
        "animation0.interval",
        "element0",
        "",
        "pattern0",
        "+0interval",
    ] {
        assert_eq!(classify(key), None, "{key}");
    }
}

#[test]
fn classify_unreadable_digit_keys() {
    for key in [
        "0foo",
        "0pattern",
        "0pattern0x",
        "99999999999interval",
        "0.5",
        "0Interval",
    ] {
        assert_eq!(classify(key), Some(Err(())), "{key}");
    }
}

#[test]
fn draw_word_reorders_fields_keeps_negative_id_and_scales_wait() {
    assert_eq!(
        map("0pattern0,100,5,overlay,10,-20"),
        (expected("overlay", 100, "100", 50, 10, -20), vec![])
    );
    assert_eq!(
        map("0pattern0,-1,0,overlay,0,0"),
        (expected("overlay", -1, "-1", 0, 0, 0), vec![])
    );
}

#[test]
fn missing_fields_are_zero_and_extra_fields_are_ignored() {
    assert_eq!(
        map("0pattern0,0,5,overlay"),
        (expected("overlay", 0, "0", 50, 0, 0), vec![])
    );
    assert_eq!(
        map("0pattern0,1,5,overlay,2,3,4,5"),
        (expected("overlay", 1, "1", 50, 2, 3), vec![])
    );
}

#[test]
fn call_word_takes_target_from_x_column() {
    assert_eq!(
        map("0pattern0,-1,0,stop,1"),
        (expected("stop", 1, "1", 0, 0, 0), vec![])
    );
    assert_eq!(
        map("0pattern0,-1,2,alternativestart,[1,2]"),
        (expected("alternativestart", 0, "[1,2]", 20, 0, 0), vec![])
    );
    assert_eq!(
        map("0pattern0,-1,2,alternativestart,(1,2)"),
        (expected("alternativestart", 0, "(1,2)", 20, 0, 0), vec![])
    );
}

#[test]
fn call_word_without_target_column_is_empty_target() {
    assert_eq!(
        map("0pattern0,-1,0,start"),
        (expected("start", 0, "", 0, 0, 0), vec![])
    );
}

#[test]
fn move_maps_like_draw_words() {
    assert_eq!(
        map("0pattern0,0,3,move,-5,7"),
        (expected("move", 0, "0", 30, -5, 7), vec![])
    );
}

mod format_seen {
    use super::super::legacy::FormatSeen;
    use super::super::model::{DeclaredVersion, ShellIssue, SourceLine};

    fn f(text: &str) -> Vec<String> {
        text.split(',').map(String::from).collect()
    }

    fn line(heading: &str, text: &str) -> SourceLine {
        SourceLine {
            heading: heading.into(),
            text: text.into(),
        }
    }

    fn finish(seen: &FormatSeen) -> Vec<ShellIssue> {
        let mut issues = Vec::new();
        seen.finish(&mut issues);
        issues
    }

    fn seen(version: Option<&str>, legacy: bool, modern: bool) -> FormatSeen {
        let mut seen = FormatSeen::default();
        if let Some(v) = version {
            seen.declare(&f(v));
        }
        if legacy {
            seen.saw_legacy("surface0", &f("0interval,sometimes"));
            seen.saw_legacy("surface1", &f("1interval,always"));
        }
        if modern {
            seen.saw_modern("surface2", &f("animation0.interval,always"));
            seen.saw_modern("surface3", &f("animation1.interval,always"));
        }
        seen
    }

    #[test]
    fn mixed_is_one_issue_with_declared_value_and_first_lines() {
        for (version, declared) in [
            (None, DeclaredVersion::Absent),
            (Some("version,0"), DeclaredVersion::Legacy),
            (Some("version,1"), DeclaredVersion::Modern),
        ] {
            assert_eq!(
                finish(&seen(version, true, true)),
                vec![ShellIssue::MixedFormats {
                    declared,
                    legacy: line("surface0", "0interval,sometimes"),
                    modern: line("surface2", "animation0.interval,always"),
                }]
            );
        }
    }

    #[test]
    fn legacy_only_with_version_1_is_one_mismatch() {
        assert_eq!(
            finish(&seen(Some("version,1"), true, false)),
            vec![ShellIssue::VersionMismatch {
                declared: DeclaredVersion::Modern,
                line: line("surface0", "0interval,sometimes"),
            }]
        );
    }

    #[test]
    fn legacy_only_without_version_or_with_0_is_silent() {
        assert_eq!(finish(&seen(None, true, false)), vec![]);
        assert_eq!(finish(&seen(Some("version,0"), true, false)), vec![]);
    }

    #[test]
    fn modern_only_without_version_or_with_0_is_one_mismatch() {
        for (version, declared) in [
            (None, DeclaredVersion::Absent),
            (Some("version,0"), DeclaredVersion::Legacy),
        ] {
            assert_eq!(
                finish(&seen(version, false, true)),
                vec![ShellIssue::VersionMismatch {
                    declared,
                    line: line("surface2", "animation0.interval,always"),
                }]
            );
        }
    }

    #[test]
    fn modern_only_with_version_1_is_silent() {
        assert_eq!(finish(&seen(Some("version,1"), false, true)), vec![]);
    }

    #[test]
    fn unreadable_version_is_read_as_0_with_one_issue() {
        assert_eq!(
            finish(&seen(Some("version,2"), true, false)),
            vec![ShellIssue::VersionUnreadable {
                text: "version,2".into()
            }]
        );
    }

    #[test]
    fn later_version_line_wins() {
        let mut seen = seen(Some("version,abc"), true, false);
        seen.declare(&f("version,1"));
        assert_eq!(finish(&seen).len(), 1);
        assert!(matches!(
            finish(&seen)[0],
            ShellIssue::VersionMismatch { .. }
        ));
    }
}
