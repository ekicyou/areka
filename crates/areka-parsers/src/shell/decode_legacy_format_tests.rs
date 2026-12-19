use super::super::animation_options::AnimationOptionFault;
use super::super::model::{Animation, DeclaredVersion, Interval, ShellIssue};
use super::super::parse::parse_all;

const LEGACY: &str = "surface0\n{\n0interval,sometimes\n0pattern0,100,5,overlay,0,0\n}\n";
const MODERN: &str =
    "surface1\n{\nanimation1.interval,always\nanimation1.pattern0,overlay,101,50,0,0\n}\n";

fn shell_text(version: Option<&str>, legacy: bool, modern: bool, descript_last: bool) -> String {
    let descript = version.map_or(String::new(), |v| format!("descript\n{{\n{v}\n}}\n"));
    let body = [(legacy, LEGACY), (modern, MODERN)]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, t)| *t)
        .collect::<String>();
    if descript_last {
        body + &descript
    } else {
        descript + &body
    }
}

fn kinds(issues: &[ShellIssue]) -> Vec<&'static str> {
    issues
        .iter()
        .map(|i| match i {
            ShellIssue::MixedFormats { .. } => "mixed",
            ShellIssue::VersionMismatch { .. } => "mismatch",
            ShellIssue::VersionUnreadable { .. } => "unreadable",
            ShellIssue::AnimationOption { .. } => "option",
            ShellIssue::LegacyLine { .. } => "legacy",
            _ => "other",
        })
        .collect()
}

#[test]
fn version_by_format_table() {
    let table: [(Option<&str>, bool, bool, &[&str]); 9] = [
        (None, true, false, &[]),
        (None, false, true, &["mismatch"]),
        (None, true, true, &["mixed"]),
        (Some("version,0"), true, false, &[]),
        (Some("version,0"), false, true, &["mismatch"]),
        (Some("version,0"), true, true, &["mixed"]),
        (Some("version,1"), true, false, &["mismatch"]),
        (Some("version,1"), false, true, &[]),
        (Some("version,1"), true, true, &["mixed"]),
    ];
    for (version, legacy, modern, expected) in table {
        for descript_last in [false, true] {
            let text = shell_text(version, legacy, modern, descript_last);
            assert_eq!(kinds(&parse_all(&text).issues), expected, "{text}");
        }
    }
}

#[test]
fn mixed_names_declared_value() {
    let issues = parse_all(&shell_text(Some("version,1"), true, true, false)).issues;
    let [ShellIssue::MixedFormats { declared, .. }] = issues.as_slice() else {
        panic!("{issues:?}");
    };
    assert_eq!(*declared, DeclaredVersion::Modern);
}

#[test]
fn legacy_lines_alone_read_like_the_modern_lines() {
    let legacy = parse_all(
        "surface0\n{\n0interval,always\n0pattern0,100,5,overlay,10,20\n0pattern1,-1,3,overlay,0,0\n}\n",
    );
    let modern = parse_all(
        "surface0\n{\nanimation0.interval,always\nanimation0.pattern0,overlay,100,50,10,20\nanimation0.pattern1,overlay,-1,30,0,0\n}\n",
    );
    assert_eq!(legacy.shell, modern.shell);
    assert!(legacy.issues.is_empty(), "{:?}", legacy.issues);
}

#[test]
fn same_number_across_formats_is_one_animation_even_with_interval_last() {
    let text = "surface0\n{\nanimation0.pattern0,overlay,100,50,0,0\n0pattern1,101,5,overlay,0,0\n0interval,always\n}\n";
    let shell = parse_all(text).shell;
    let animations = &shell.surfaces[0].animations;
    assert_eq!(animations.len(), 1);
    assert_eq!(animations[0].patterns.len(), 2);
    assert_eq!(animations[0].interval, Interval::Other("always".into()));
}

fn first_animation(text: &str) -> (Animation, Vec<ShellIssue>) {
    let result = parse_all(text);
    (
        result.shell.surfaces[0].animations[0].clone(),
        result.issues,
    )
}

#[test]
fn legacy_option_line_reads_like_the_modern_line() {
    let (legacy, legacy_issues) = first_animation(
        "surface0\n{\n0interval,always\n0option,exclusive+background,(1,3)\n0pattern0,100,5,overlay,0,0\n}\n",
    );
    let (modern, modern_issues) = first_animation(
        "descript\n{\nversion,1\n}\nsurface0\n{\nanimation0.interval,always\nanimation0.option,exclusive+background,(1,3)\nanimation0.pattern0,overlay,100,50,0,0\n}\n",
    );
    assert_eq!(legacy, modern);
    let exclusive = legacy.options.exclusive.as_ref().expect("exclusive");
    assert_eq!(exclusive.targets.as_deref(), Some(&[1, 3][..]));
    assert!(legacy.options.background);
    assert!(legacy_issues.is_empty(), "{legacy_issues:?}");
    assert!(modern_issues.is_empty(), "{modern_issues:?}");
}

#[test]
fn broken_option_is_one_issue_per_line_in_either_format() {
    let issues = parse_all(
        "surface0\n{\n0interval,always\n0option,exclusiv\n0option,background,(1,3)\n0option,exclusive+shared-index\n0pattern0,100,5,overlay,0,0\n}\n",
    )
    .issues;
    assert_eq!(kinds(&issues), ["option", "option"]);
    let issues = parse_all(
        "descript\n{\nversion,1\n}\nsurface0\n{\nanimation0.interval,always\nanimation0.option,exclusiv\nanimation0.option,background,(1,3)\nanimation0.option,exclusive+shared-index\nanimation0.pattern0,overlay,100,50,0,0\n}\n",
    )
    .issues;
    assert_eq!(kinds(&issues), ["option", "option"]);
    let [
        ShellIssue::AnimationOption {
            heading,
            text,
            faults,
        },
        _,
    ] = issues.as_slice()
    else {
        panic!("{issues:?}");
    };
    assert_eq!(
        (heading.as_str(), text.as_str()),
        ("surface0", "animation0.option,exclusiv")
    );
    assert_eq!(
        faults.as_ref(),
        [AnimationOptionFault::UnknownWord("exclusiv".into())]
    );
}

#[test]
fn later_option_line_wins_and_earlier_faults_stay() {
    let (animation, issues) = first_animation(
        "surface0\n{\n0interval,always\n0option,exclusive+backgrund\n0option,shared-index\n}\n",
    );
    assert_eq!(animation.options.exclusive, None);
    assert!(!animation.options.background);
    assert!(animation.options.shared_index);
    let [ShellIssue::AnimationOption { text, .. }] = issues.as_slice() else {
        panic!("{issues:?}");
    };
    assert_eq!(text, "0option,exclusive+backgrund");
}

#[test]
fn exclusive_on_bind_animation_is_dropped_with_one_issue() {
    for interval in ["bind", "bind+always", "bind+random,3"] {
        for interval_last in [false, true] {
            let interval_line = format!("animation0.interval,{interval}\n");
            let option_line = "animation0.option,exclusive+background,(1)\n";
            let lines = if interval_last {
                format!("{option_line}{interval_line}")
            } else {
                format!("{interval_line}{option_line}")
            };
            let text = format!("descript\n{{\nversion,1\n}}\nsurface0\n{{\n{lines}}}\n");
            let (animation, issues) = first_animation(&text);
            assert_eq!(animation.options.exclusive, None, "{text}");
            assert!(animation.options.background, "{text}");
            let [
                ShellIssue::AnimationOption {
                    text: line, faults, ..
                },
            ] = issues.as_slice()
            else {
                panic!("{text}: {issues:?}");
            };
            assert_eq!(line, "animation0.option,exclusive+background,(1)");
            assert_eq!(faults.as_ref(), [AnimationOptionFault::ExclusiveOnBind]);
        }
    }
}

#[test]
fn unreadable_digit_key_is_one_issue_per_line() {
    let issues = parse_all("surface0\n{\n0foo,1\n0pattern,1\n}\n").issues;
    assert_eq!(kinds(&issues), ["legacy", "legacy"]);
}

#[test]
fn digit_keys_outside_surface_and_append_are_not_legacy() {
    let text = "descript\n{\n0interval,always\n}\nsakura.surface.alias\n{\n0pattern0,[1]\n}\nsurface.append0\n{\n0interval,always\n}\n";
    let result = parse_all(text);
    assert!(
        !kinds(&result.issues)
            .iter()
            .any(|k| *k == "mixed" || *k == "legacy"),
        "{:?}",
        result.issues
    );
    assert_eq!(result.shell.appends[0].animations.len(), 1);
}

#[test]
fn every_new_issue_message_names_heading_and_text() {
    let text = "descript\n{\nversion,9\n}\nsurface7\n{\n0foo,1\n0option,exclusiv\n0pattern0,1,429496730,overlay,0,0\nanimation1.interval,always\n}\n";
    let issues = parse_all(text).issues;
    let expected = [
        ("legacy", vec!["surface7", "0foo,1"]),
        (
            "other",
            vec!["surface7", "0pattern0,1,429496730,overlay,0,0"],
        ),
        ("option", vec!["surface7", "0option,exclusiv"]),
        ("unreadable", vec!["version,9"]),
        (
            "mixed",
            vec!["surface7", "0option,exclusiv", "animation1.interval,always"],
        ),
    ];
    assert_eq!(issues.len(), expected.len(), "{issues:?}");
    for (issue, (kind, needles)) in issues.iter().zip(expected) {
        assert_eq!(kinds(std::slice::from_ref(issue)), [kind]);
        let message = issue.message();
        for needle in needles {
            assert!(message.contains(needle), "{message} に {needle} が無い");
        }
    }
}
