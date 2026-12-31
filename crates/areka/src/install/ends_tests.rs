use areka_nar::SkippedCompanion;

use super::*;
use crate::install::judge::{FailureWord, InstalledItem};
use crate::install::startup::end_word;

fn item(kind: &'static str, name: &str) -> InstalledItem {
    InstalledItem {
        kind,
        name: name.to_string(),
        place: format!("C:/root/{name}"),
    }
}

fn installed(folder: &str, items: Vec<InstalledItem>) -> ContentReport {
    ContentReport {
        folder: folder.to_string(),
        end: ContentEnd::Installed(InstalledContent {
            name: folder.to_string(),
            items,
            skipped: Vec::<SkippedCompanion>::new(),
        }),
    }
}

fn missed(folder: &str) -> ContentReport {
    ContentReport {
        folder: folder.to_string(),
        end: ContentEnd::Missed {
            name: None,
            miss: Miss::Failed {
                word: FailureWord::FileIo,
                rolled_back: true,
            },
        },
    }
}

fn package(
    contents: Vec<ContentReport>,
    unhandled: &[&str],
    skipped_folders: &[&str],
) -> PackageEnd {
    PackageEnd {
        name: "pack".to_string(),
        bootghost: None,
        contents,
        unhandled: unhandled.iter().map(|s| s.to_string()).collect(),
        skipped_folders: skipped_folders.iter().map(|s| s.to_string()).collect(),
    }
}

/// 値の答えと、`ArchiveEnd` 越しの答え・記録の語がそろうことも確かめる。
fn check(end: PackageEnd, completion: Completion, word: &str, names: &[&str]) {
    let found: Vec<String> = end.items().into_iter().map(|i| i.name).collect();
    assert_eq!(end.completion(), completion, "{end:?}");
    assert_eq!(found, names, "{end:?}");
    let archive = ArchiveEnd::Package(end.clone());
    assert_eq!(archive.completion(), completion);
    assert_eq!(archive.items(), end.items());
    assert_eq!(end_word(Some(&archive)), word);
}

#[test]
fn every_content_installed_is_all_and_items_keep_the_install_order() {
    let contents = vec![
        installed("a", vec![item("ghost", "g"), item("balloon", "b")]),
        installed("c", vec![item("shell", "s")]),
    ];
    check(
        package(contents, &[], &[]),
        Completion::All,
        "installed",
        &["g", "b", "s"],
    );
}

#[test]
fn a_missed_content_makes_it_partial() {
    let contents = vec![missed("a"), installed("b", vec![item("ghost", "g")])];
    check(
        package(contents, &[], &[]),
        Completion::Partial,
        "partial",
        &["g"],
    );
}

#[test]
fn no_installed_content_is_none() {
    for contents in [vec![], vec![missed("a"), missed("b")]] {
        check(
            package(contents, &["c"], &["d"]),
            Completion::None,
            "none_installed",
            &[],
        );
    }
}

#[test]
fn an_unhandled_content_makes_it_partial() {
    let contents = vec![installed("a", vec![item("ghost", "g")])];
    check(
        package(contents, &["b"], &[]),
        Completion::Partial,
        "partial",
        &["g"],
    );
}

#[test]
fn skipped_folders_are_not_counted() {
    let contents = vec![installed("a", vec![item("ghost", "g")])];
    check(
        package(contents, &[], &["docs"]),
        Completion::All,
        "installed",
        &["g"],
    );
}

#[test]
fn a_single_archive_is_all_only_when_installed() {
    let end = ArchiveEnd::Installed(vec![item("ghost", "g")]);
    assert_eq!(end.completion(), Completion::All);
    assert_eq!(end.items(), vec![item("ghost", "g")]);
    for end in [
        ArchiveEnd::Refused,
        ArchiveEnd::Declined,
        ArchiveEnd::Failed(FailureWord::Extraction),
        ArchiveEnd::Abandoned,
    ] {
        assert_eq!(end.completion(), Completion::None, "{end:?}");
        assert!(end.items().is_empty(), "{end:?}");
    }
}
