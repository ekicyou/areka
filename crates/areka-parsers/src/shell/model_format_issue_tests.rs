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

#[test]
fn animation_option_message_names_file_heading_text_and_each_reason() {
    use crate::shell::AnimationOptionFault as F;
    let message = |text: &str, faults: Vec<F>| {
        let issue = ShellIssue::AnimationOption {
            heading: "surface0".into(),
            text: text.into(),
            faults: faults.into(),
        };
        assert_eq!(issue.severity(), tracing::Level::WARN);
        issue.message_in("surfaces.txt")
    };
    let cases = [
        (
            "animation0.option,exclusiv",
            vec![F::UnknownWord("exclusiv".into())],
            "知らない語 `exclusiv` があるのでその語を使わない",
        ),
        (
            "animation0.option,exclusive,,background",
            vec![F::EmptyWord],
            "空の語があるのでその語を使わない",
        ),
        (
            "animation0.option,exclusive",
            vec![F::ExclusiveOnBind],
            "着せ替えの animation の `exclusive` は ukadoc で定めが無いので`exclusive` を働かせない",
        ),
        (
            "animation0.option,exclusive,(1,3",
            vec![F::UnclosedList],
            "ID の並びの括弧が閉じていないので`exclusive` を働かせない",
        ),
        (
            "animation0.option,exclusive,()",
            vec![F::EmptyList],
            "ID の並びの中身が無いので`exclusive` を働かせない",
        ),
        (
            "animation0.option,background,(1,3)",
            vec![F::ListWithoutExclusive],
            "`exclusive` の無い行に ID の並びがあるので並びを使わない",
        ),
        (
            "animation0.option,exclusive,(1,x,3)",
            vec![F::UnreadableTarget("x".into())],
            "並びの `x` が ID として読めないのでその要素を飛ばす",
        ),
        (
            "animation0.option,exclusive,(1),9",
            vec![F::ExtraFields],
            "並びの後ろに余分な欄があるので余分な欄を使わない",
        ),
        (
            "animation0.option,exclusiv,,(1),9",
            vec![
                F::UnknownWord("exclusiv".into()),
                F::EmptyWord,
                F::ExtraFields,
            ],
            "知らない語 `exclusiv` がある・空の語がある・並びの後ろに余分な欄があるのでその語を使わない・余分な欄を使わない",
        ),
    ];
    for (text, faults, tail) in cases {
        let message = message(text, faults);
        for needle in ["surfaces.txt", "surface0", text] {
            assert!(message.contains(needle), "{message} に {needle} が無い");
        }
        assert!(message.ends_with(tail), "{message} が {tail} で終わらない");
    }
}
