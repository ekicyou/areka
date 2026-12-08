use super::decode::Reading;
use super::model::ShellIssue;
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
    let clamped = issues
        .iter()
        .filter(|i| matches!(i, ShellIssue::WaitClamped { .. }))
        .count();
    assert_eq!(clamped, 1);
    assert!(
        issues
            .iter()
            .any(|i| matches!(i, ShellIssue::WaitRange { .. }))
    );
}

#[test]
fn legacy_range_takes_smaller_end_times_ten() {
    let (wait, issues) = read(&row("10-5"), WaitScale::TenMillis);
    assert_eq!(wait, 50);
    assert_eq!(
        issues,
        vec![ShellIssue::WaitRange {
            heading: "surface0".into(),
            text: "10-5".into(),
        }]
    );
}

#[test]
fn missing_or_empty_or_unreadable_wait_is_silent_zero() {
    let short: Vec<String> = vec!["0pattern0".into(), "1".into()];
    for scale in [WaitScale::Millis, WaitScale::TenMillis] {
        assert_eq!(read(&short, scale), (0, vec![]));
        assert_eq!(read(&row(""), scale), (0, vec![]));
        assert_eq!(read(&row("abc"), scale), (0, vec![]));
    }
}
