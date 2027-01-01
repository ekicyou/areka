use areka_nar::SkippedCompanion;

use super::*;
use crate::install::judge::{FailureWord, InstalledItem};
use crate::install::startup::end_word;

pub(in crate::install) fn item(kind: &'static str, name: &str) -> InstalledItem {
    InstalledItem {
        kind,
        name: name.to_string(),
        place: format!("C:/root/{name}"),
    }
}

pub(in crate::install) fn installed(folder: &str, items: Vec<InstalledItem>) -> ContentReport {
    ContentReport {
        folder: folder.to_string(),
        end: ContentEnd::Installed(InstalledContent {
            name: folder.to_string(),
            items,
            skipped: Vec::<SkippedCompanion>::new(),
        }),
    }
}

pub(in crate::install) fn missed_for(folder: &str, miss: Miss) -> ContentReport {
    ContentReport {
        folder: folder.to_string(),
        end: ContentEnd::Missed { name: None, miss },
    }
}

pub(in crate::install) fn failed(word: FailureWord) -> Miss {
    Miss::Failed {
        word,
        rolled_back: true,
    }
}

pub(in crate::install) fn refused(accept: &str) -> Miss {
    Miss::Refused {
        accept: accept.to_string(),
        refs: vec![accept.to_string(), "shell".to_string(), "s".to_string()],
    }
}

fn missed(folder: &str) -> ContentReport {
    missed_for(folder, failed(FailureWord::FileIo))
}

pub(in crate::install) fn package(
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

#[test]
fn event_items_put_the_package_before_the_installed_items() {
    let archive = Path::new("C:/dl/pack.nar");
    let end = package(
        vec![
            missed("x"),
            installed("a", vec![item("ghost", "g"), item("balloon", "b")]),
        ],
        &[],
        &[],
    );
    let expected = vec![
        InstalledItem {
            kind: "package",
            name: "pack".to_string(),
            place: "C:/dl/pack.nar".to_string(),
        },
        item("ghost", "g"),
        item("balloon", "b"),
    ];
    assert_eq!(end.event_items(archive), expected);
    assert_eq!(ArchiveEnd::Package(end).event_items(archive), expected);

    let single = ArchiveEnd::Installed(vec![item("ghost", "g")]);
    assert_eq!(single.event_items(archive), vec![item("ghost", "g")]);
}

/// 入らなかった訳を扱った順に並べたときの、送る 1 件。
fn summary_of(misses: &[Miss]) -> Option<Miss> {
    let contents = misses.iter().map(|m| missed_for("a", m.clone())).collect();
    let end = package(contents, &[], &[]);
    let before = end.clone();
    let summary = end.summary_miss();
    assert_eq!(end, before);
    summary
}

#[test]
fn the_last_refusal_is_chosen_even_before_a_later_failure() {
    let summary = summary_of(&[
        refused("first"),
        refused("last"),
        Miss::Declined,
        failed(FailureWord::FileIo),
    ]);
    let refs = ["last", "package", "pack"].map(str::to_string).to_vec();
    assert_eq!(
        summary,
        Some(Miss::Refused {
            accept: "last".to_string(),
            refs,
        })
    );
}

#[test]
fn without_a_refusal_the_last_failure_is_chosen() {
    use FailureWord::{Extraction, FileIo, InvalidType, Unsupported};
    for (words, expected) in [
        ([FileIo, Unsupported], Unsupported),
        ([Unsupported, FileIo], FileIo),
        ([Unsupported, Extraction], Extraction),
        ([FileIo, InvalidType], Unsupported),
        ([InvalidType, FileIo], FileIo),
    ] {
        let [first, last] = words.map(failed);
        assert_eq!(
            summary_of(&[first, last, Miss::Declined]),
            Some(failed(expected)),
            "{words:?}"
        );
    }
}

#[test]
fn there_is_no_summary_when_all_were_declined_or_something_was_installed() {
    assert_eq!(summary_of(&[Miss::Declined, Miss::Declined]), None);
    let contents = vec![
        installed("a", vec![item("ghost", "g")]),
        missed_for("b", refused("x")),
        missed("c"),
    ];
    assert_eq!(package(contents, &[], &[]).summary_miss(), None);
}
