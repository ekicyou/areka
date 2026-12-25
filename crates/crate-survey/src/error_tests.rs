use super::{SourceFault, SourceReason, SurveyError};

#[test]
fn every_source_fault_is_listed_one_per_line() {
    let error = SurveyError::Sources(vec![
        SourceFault {
            path: "crates/a/src/lib.rs".to_string(),
            line: Some(3),
            reason: SourceReason::Unbalanced,
        },
        SourceFault {
            path: "crates/b/src/x.rs".to_string(),
            line: None,
            reason: SourceReason::NotUtf8,
        },
    ]);
    assert_eq!(
        error.to_string(),
        "crates/a/src/lib.rs:3: unbalanced brackets\ncrates/b/src/x.rs: not valid UTF-8"
    );
}

#[test]
fn every_limits_fault_is_on_its_own_line() {
    let error = SurveyError::Limits {
        path: "limits.toml".to_string(),
        faults: vec!["line 3: a".to_string(), "line 9: b".to_string()],
    };
    assert_eq!(
        error.to_string(),
        "invalid limits table limits.toml:\nline 3: a\nline 9: b"
    );
}
