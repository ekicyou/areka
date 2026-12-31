use super::*;
use crate::install::ends::ContentReport;
use crate::install::ends::tests::{failed, installed, item, missed_for, package, refused};
use crate::install::judge::FailureWord;
use crate::install::procedure::procedure_test_support::{FakePorts, joined};

const ARCHIVE: &str = "C:/dl/pack.nar";

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

/// 全部の中身を扱い終えた時点を通し、口が開いたままかを返す。
fn finish(ports: &mut FakePorts, contents: Vec<ContentReport>) -> bool {
    after_package(ports, Path::new(ARCHIVE), &package(contents, &[], &[])).is_ok()
}

#[test]
fn only_a_declined_content_is_told_at_once() {
    for (report, expected) in [
        (
            missed_for("a", Miss::Declined),
            vec![("OnGhostTermsDecline", Vec::new())],
        ),
        (missed_for("a", refused("x")), Vec::new()),
        (missed_for("a", failed(FailureWord::FileIo)), Vec::new()),
        (installed("a", vec![item("ghost", "g")]), Vec::new()),
    ] {
        let mut ports = FakePorts::new();
        assert!(after_content(&mut ports, &report.end).is_ok());
        assert_eq!(ports.raised(), expected, "{report:?}");
    }
}

#[test]
fn a_package_with_an_installed_content_tells_only_the_completion() {
    let contents = || {
        vec![
            missed_for("x", refused("other")),
            installed("a", vec![item("ghost", "g"), item("balloon", "b")]),
            installed("c", vec![item("shell", "s")]),
            missed_for("y", failed(FailureWord::FileIo)),
        ]
    };
    let ex = (
        "OnInstallCompleteEx",
        vec![
            joined(&["package", "ghost", "balloon", "shell"]),
            joined(&["pack", "g", "b", "s"]),
            joined(&[ARCHIVE, "C:/root/g", "C:/root/b", "C:/root/s"]),
        ],
    );
    let legacy = ("OnInstallComplete", strings(&["package", "pack", "g"]));

    let mut silent = FakePorts::new();
    assert!(finish(&mut silent, contents()));
    assert_eq!(silent.raised(), vec![ex.clone(), legacy]);

    for (reply, open) in [(Raised::Script, true), (Raised::Closed, false)] {
        let mut ports = FakePorts::new();
        ports.replies.insert("OnInstallCompleteEx", reply);
        assert_eq!(finish(&mut ports, contents()), open);
        assert_eq!(ports.raised(), vec![ex.clone()], "{reply:?}");
    }
}

#[test]
fn a_package_with_nothing_installed_tells_one_miss() {
    use FailureWord::{FileIo, InvalidType, Unsupported};
    for (misses, expected) in [
        (
            vec![refused("x"), refused("y"), failed(FileIo)],
            Some(("OnInstallRefuse", strings(&["y", "package", "pack"]))),
        ),
        (
            vec![failed(FileIo), failed(InvalidType)],
            Some(("OnInstallFailure", strings(&["unsupported"]))),
        ),
        (
            vec![failed(Unsupported), failed(FileIo), Miss::Declined],
            Some(("OnInstallFailure", strings(&["fileio"]))),
        ),
        (vec![Miss::Declined, Miss::Declined], None),
    ] {
        let contents = misses
            .iter()
            .map(|miss| missed_for("a", miss.clone()))
            .collect();
        let mut ports = FakePorts::new();
        assert!(finish(&mut ports, contents));
        assert_eq!(
            ports.raised(),
            expected.into_iter().collect::<Vec<_>>(),
            "{misses:?}"
        );
    }
}
