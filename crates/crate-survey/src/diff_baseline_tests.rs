use super::parse_baseline;
use super::test_support::{crate_row, empty};

#[test]
fn a_written_report_is_a_baseline() {
    let mut report = empty();
    report.crates.push(crate_row("app"));
    assert_eq!(parse_baseline(&report.to_json()), Ok(report));
}

#[test]
fn another_version_is_refused_without_reading_the_rest() {
    assert_eq!(
        parse_baseline(r#"{"totals": "other shape", "format_version": 2}"#),
        Err("format version 2 is not supported (expected 1)".to_owned())
    );
}

#[test]
fn a_missing_or_strange_version_is_refused() {
    for text in ["{}", "[]", "3", r#"{"format_version": "版"}"#] {
        assert_eq!(
            parse_baseline(text),
            Err("format_version is missing or not a whole number".to_owned()),
            "{text}"
        );
    }
}

#[test]
fn text_that_is_not_json_is_refused_with_its_place() {
    for (text, place) in [
        ("", "line 1 column 0"),
        ("{\n  版", "line 2 column 3"),
        ("{\"format_version\": 1", "line 1 column 20"),
    ] {
        assert_eq!(
            parse_baseline(text),
            Err(format!("not valid JSON at {place}"))
        );
    }
}

#[test]
fn a_wrong_shape_is_refused_without_repeating_the_content() {
    let json = empty()
        .to_json()
        .replacen("\"crates\": 0", "\"crates\": \"版\"", 1);
    let reason = parse_baseline(&json).unwrap_err();
    assert!(reason.starts_with("unexpected content for format version 1 at line 4 "));
    assert!(reason.is_ascii());
}
