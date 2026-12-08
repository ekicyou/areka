use super::decode::Reading;
use super::model::{PatternWait, ShellIssue};
use super::pattern_wait::{WaitScale, read_wait};

fn row(wait: &str) -> Vec<String> {
    ["0pattern0", "1", wait, "overlay", "0", "0"]
        .map(String::from)
        .to_vec()
}

fn read(fields: &[String], scale: WaitScale) -> (u32, Vec<ShellIssue>) {
    let mut reading = Reading::default();
    reading.begin(&["surface0".to_string()]);
    let wait = read_wait(fields, 2, scale, &mut reading);
    (wait.min(), reading.issues)
}

#[test]
fn modern_wait_is_not_scaled() {
    assert_eq!(read(&row("50"), WaitScale::Millis), (50, vec![]));
}

#[test]
fn legacy_wait_is_ten_times() {
    assert_eq!(read(&row("5"), WaitScale::TenMillis), (50, vec![]));
}

#[test]
fn legacy_wait_over_u32_is_clamped_with_one_issue() {
    let fields = row("429496730");
    let (wait, issues) = read(&fields, WaitScale::TenMillis);
    assert_eq!(wait, u32::MAX);
    assert_eq!(
        issues,
        vec![ShellIssue::WaitClamped {
            heading: "surface0".into(),
            text: fields.join(","),
        }]
    );
}

#[test]
fn legacy_range_clamps_each_end_with_one_issue_per_line() {
    let (wait, issues) = read(&row("429496730-429496731"), WaitScale::TenMillis);
    assert_eq!(wait, u32::MAX);
    assert_eq!(issues.len(), 1);
    assert!(matches!(issues[0], ShellIssue::WaitClamped { .. }));
}

fn read_full(wait: &str, scale: WaitScale) -> (PatternWait, Vec<ShellIssue>) {
    let mut reading = Reading::default();
    reading.begin(&["surface0".to_string()]);
    let wait = read_wait(&row(wait), 2, scale, &mut reading);
    (wait, reading.issues)
}

fn unreadable(text: &str) -> Vec<ShellIssue> {
    vec![ShellIssue::WaitUnreadable {
        heading: "surface0".into(),
        text: text.into(),
    }]
}

#[test]
fn range_keeps_both_ends_silently() {
    let (wait, issues) = read_full(" 50 - 200 ", WaitScale::Millis);
    assert_eq!((wait.min(), wait.max()), (50, 200));
    assert!(issues.is_empty());
}

#[test]
fn reversed_range_is_ordered_silently() {
    let (wait, issues) = read_full("200-50", WaitScale::Millis);
    assert_eq!((wait.min(), wait.max()), (50, 200));
    assert!(issues.is_empty());
}

#[test]
fn equal_ends_are_fixed() {
    let (wait, issues) = read_full("30-30", WaitScale::Millis);
    assert!(wait.is_fixed());
    assert_eq!(wait.min(), 30);
    assert!(issues.is_empty());
}

#[test]
fn legacy_range_scales_each_end() {
    let (wait, issues) = read_full("10-5", WaitScale::TenMillis);
    assert_eq!((wait.min(), wait.max()), (50, 100));
    assert!(issues.is_empty());
}

#[test]
fn range_with_a_non_number_side_is_zero_with_one_issue() {
    for scale in [WaitScale::Millis, WaitScale::TenMillis] {
        for text in ["100-abc", "100-", "-100", "abc-5"] {
            let (wait, issues) = read_full(text, scale);
            assert_eq!((wait.min(), wait.max()), (0, 0), "{text}");
            assert_eq!(issues, unreadable(text), "{text}");
        }
    }
}

#[test]
fn non_number_wait_is_zero_with_one_issue() {
    for scale in [WaitScale::Millis, WaitScale::TenMillis] {
        let (wait, issues) = read_full("abc", scale);
        assert_eq!(wait, PatternWait::fixed(0));
        assert_eq!(issues, unreadable("abc"));
    }
}

#[test]
fn modern_number_over_u32_is_unreadable() {
    let (wait, issues) = read_full("4294967296", WaitScale::Millis);
    assert_eq!(wait, PatternWait::fixed(0));
    assert_eq!(issues, unreadable("4294967296"));
}

#[test]
fn legacy_number_over_u32_is_clamped_like_smaller_overflows() {
    let (wait, issues) = read_full("4294967296", WaitScale::TenMillis);
    assert_eq!(wait, PatternWait::fixed(u32::MAX));
    assert!(
        matches!(issues.as_slice(), [ShellIssue::WaitClamped { .. }]),
        "{issues:?}"
    );
}

#[test]
fn missing_or_empty_wait_is_silent_zero() {
    let short: Vec<String> = vec!["0pattern0".into(), "1".into()];
    for scale in [WaitScale::Millis, WaitScale::TenMillis] {
        assert_eq!(read(&short, scale), (0, vec![]));
        assert_eq!(read(&row(""), scale), (0, vec![]));
    }
}
