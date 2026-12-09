use super::*;

fn line(heading: &str, text: &str) -> SourceLine {
    SourceLine {
        heading: heading.into(),
        text: text.into(),
    }
}

#[test]
fn format_issues_are_warnings_naming_heading_and_text() {
    let cases = [
        (
            ShellIssue::LegacyLine {
                heading: "surface0".into(),
                text: "0foo,1".into(),
            },
            vec!["surface0", "0foo,1"],
        ),
        (
            ShellIssue::OptionIgnored {
                heading: "surface0".into(),
                text: "0option,exclusive".into(),
            },
            vec!["surface0", "0option,exclusive"],
        ),
        (
            ShellIssue::WaitClamped {
                heading: "surface0".into(),
                text: "0pattern0,1,999999999,overlay,0,0".into(),
            },
            vec!["surface0", "0pattern0,1,999999999,overlay,0,0"],
        ),
        (
            ShellIssue::MixedFormats {
                declared: DeclaredVersion::Modern,
                legacy: line("surface0", "0interval,sometimes"),
                modern: line("surface1", "animation0.interval,always"),
            },
            vec![
                "surface0",
                "0interval,sometimes",
                "surface1",
                "animation0.interval,always",
                "version,1",
            ],
        ),
        (
            ShellIssue::VersionMismatch {
                declared: DeclaredVersion::Modern,
                line: line("surface0", "0interval,sometimes"),
            },
            vec!["surface0", "0interval,sometimes", "version,1"],
        ),
        (
            ShellIssue::VersionUnreadable {
                text: "version,2".into(),
            },
            vec!["version,2"],
        ),
    ];
    for (issue, needles) in cases {
        assert_eq!(issue.severity(), tracing::Level::WARN, "{issue:?}");
        let message = issue.message_in("surfaces.txt");
        for needle in needles {
            assert!(message.contains(needle), "{message} に {needle} が無い");
        }
    }
}

#[test]
fn declared_version_names_each_value() {
    let message = |declared| {
        ShellIssue::VersionMismatch {
            declared,
            line: line("surface0", "animation0.interval,always"),
        }
        .message()
    };
    assert!(message(DeclaredVersion::Absent).contains("宣言なし"));
    assert!(message(DeclaredVersion::Legacy).contains("version,0"));
    assert!(message(DeclaredVersion::Modern).contains("version,1"));
}
