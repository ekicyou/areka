use areka_ghost::catalog_roots::{BasewareRoots, find_ghost};
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::*;
use crate::install::ends::PackageEnd;
use crate::install::ends::tests::{failed, installed, item, missed_for, package};
use crate::install::judge::FailureWord;

/// 中身が 1 つ入った、`bootghost` を持つパッケージ。
fn boot(value: &str) -> ArchiveEnd {
    ArchiveEnd::Package(PackageEnd {
        bootghost: Some(value.to_owned()),
        ..package(vec![installed("a", vec![item("ghost", "a")])], &[], &[])
    })
}

/// 中身が 1 つも入らなかった、`bootghost` を持つパッケージ。
fn nothing_installed(value: &str) -> ArchiveEnd {
    ArchiveEnd::Package(PackageEnd {
        bootghost: Some(value.to_owned()),
        ..package(vec![missed_for("a", failed(FailureWord::FileIo))], &[], &[])
    })
}

/// 置き場にゴースト 1 体（フォルダ名と `name`）を置いて判断し、`startup_bootghost_*` の記録を返す。
fn decide(
    boot_target: Option<BootTarget>,
    ends: &[&ArchiveEnd],
) -> (BootGhost, Vec<CapturedEvent>) {
    let root = TempPath::under_target("install-bootghost");
    let master = root.path().join("ghost/Tama/ghost/master");
    std::fs::create_dir_all(&master).expect("ゴーストのフォルダ");
    std::fs::write(
        master.join("descript.txt"),
        "charset,UTF-8\r\nname,Neko\r\n",
    )
    .expect("descript");
    let roots = BasewareRoots::single(root.path().to_path_buf());
    let (answer, events) = capture(|| {
        decide_boot_ghost(boot_target, ends, |value| {
            find_ghost(&roots, value).map(|e| e.identity.folder)
        })
    });
    let events = events
        .into_iter()
        .filter(|e| {
            e.field_str("event")
                .is_some_and(|name| name.starts_with("startup_bootghost"))
        })
        .collect();
    (answer, events)
}

fn assert_skipped(
    (answer, events): (BootGhost, Vec<CapturedEvent>),
    skip: BootGhostSkip,
    value: &str,
    reason: &str,
    target: Option<&str>,
    level: tracing::Level,
) {
    assert_eq!(answer, BootGhost::Skip(skip));
    assert_eq!(events.len(), 1, "記録は 1 件: {events:?}");
    let e = &events[0];
    assert_eq!(e.field_str("event"), Some("startup_bootghost_skipped"));
    assert_eq!(e.field_str("value"), Some(value));
    assert_eq!(e.field_str("reason"), Some(reason));
    assert_eq!(e.field_str("target"), target);
    assert_eq!(e.level, level);
}

fn assert_chosen((answer, events): (BootGhost, Vec<CapturedEvent>), value: &str) {
    assert_eq!(
        answer,
        BootGhost::Choose {
            folder: "Tama".to_owned()
        }
    );
    assert_eq!(events.len(), 1, "記録は 1 件: {events:?}");
    let e = &events[0];
    assert_eq!(e.field_str("event"), Some("startup_bootghost_chosen"));
    assert_eq!(e.field("folder"), Some("Tama"));
    assert_eq!(e.field_str("value"), Some(value));
    assert_eq!(e.level, tracing::Level::INFO);
}

#[test]
fn chooses_the_folder_spelled_as_in_the_store() {
    assert_chosen(decide(None, &[&boot("tAMA")]), "tAMA");
}

#[test]
fn each_boot_target_skips_even_when_the_value_is_unusable() {
    for (target, word) in [
        (BootTarget::Positional, "positional"),
        (BootTarget::GhostOption, "ghost_option"),
        (BootTarget::Random, "random"),
    ] {
        for value in ["Tama", "..", "nobody"] {
            assert_skipped(
                decide(Some(target), &[&boot(value)]),
                BootGhostSkip::BootTargetGiven(target),
                value,
                "boot_target_given",
                Some(word),
                tracing::Level::INFO,
            );
        }
    }
}

#[test]
fn parent_and_absolute_paths_are_invalid_names() {
    for value in ["..", "../Tama", r"C:\ghost\Tama", r"ghost\Tama", ""] {
        assert_skipped(
            decide(None, &[&boot(value)]),
            BootGhostSkip::InvalidName,
            value,
            "invalid_name",
            None,
            tracing::Level::WARN,
        );
    }
}

#[test]
fn missing_folder_is_not_found_and_descript_name_is_not_looked_at() {
    for value in ["nobody", "Neko"] {
        assert_skipped(
            decide(None, &[&boot(value)]),
            BootGhostSkip::NotFound,
            value,
            "not_found",
            None,
            tracing::Level::WARN,
        );
    }
}

#[test]
fn the_last_installed_package_with_bootghost_wins() {
    let (first, last) = (boot("nobody"), boot("Tama"));
    let empty = nothing_installed("other");
    let plain = ArchiveEnd::Installed(vec![item("ghost", "z")]);
    let without = ArchiveEnd::Package(package(
        vec![installed("a", vec![item("ghost", "a")])],
        &[],
        &[],
    ));
    assert_chosen(
        decide(None, &[&first, &last, &empty, &plain, &without]),
        "Tama",
    );
}

#[test]
fn a_missing_last_value_does_not_fall_back_to_an_earlier_one() {
    assert_skipped(
        decide(None, &[&boot("Tama"), &boot("nobody")]),
        BootGhostSkip::NotFound,
        "nobody",
        "not_found",
        None,
        tracing::Level::WARN,
    );
}

#[test]
fn no_installed_bootghost_is_not_given_and_records_nothing() {
    let empty = nothing_installed("Tama");
    let without = ArchiveEnd::Package(package(
        vec![installed("a", vec![item("ghost", "a")])],
        &[],
        &[],
    ));
    for ends in [
        &[][..],
        &[&empty][..],
        &[&without][..],
        &[&ArchiveEnd::Refused][..],
    ] {
        let (answer, events) = decide(Some(BootTarget::Random), ends);
        assert_eq!(answer, BootGhost::NotGiven, "{ends:?}");
        assert!(events.is_empty(), "{events:?}");
    }
}
