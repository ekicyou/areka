//! 束ねた書庫を見分けて、中身の列に分けるテスト。

use super::*;
use crate::tests::tree;
use crate::{InstallOutcome, InstallRequest, SingleRoot};
use log_capture_kit::{CapturedEvent, capture};
use sample_ghost_kit::{Corrupt, NarBuilder, WorkDir, install_txt};
use std::collections::BTreeMap;
use std::fs;

fn package(lines: &[&str]) -> NarBuilder {
    let mut all = vec!["charset,UTF-8", "type,package", "name,詰め合わせ"];
    all.extend(lines);
    NarBuilder::new()
        .file("install.txt", &install_txt(&all))
        .done()
}

/// `folder` の下に、`directory` へ入る種別 `kind` の中身を足す。
fn with_content(nar: NarBuilder, folder: &str, kind: &str, directory: &str) -> NarBuilder {
    nar.file(
        format!("{folder}/install.txt"),
        &install_txt(&[
            &format!("type,{kind}"),
            &format!("name,{directory}"),
            &format!("directory,{directory}"),
        ]),
    )
    .done()
}

/// 書庫を置いて開き、出た記録と一緒に返す。
fn open(nar: &NarBuilder) -> (Result<OpenedNar, NarError>, Vec<CapturedEvent>) {
    let shelf = WorkDir::new().expect("置き場を借りられる");
    let path = shelf.path().join("bundle.nar");
    nar.write_to(&path).expect("固定入力を置ける");
    capture(|| OpenedNar::open(&path))
}

fn open_package(nar: &NarBuilder) -> (NarPackage, Vec<CapturedEvent>) {
    match open(nar) {
        (Ok(OpenedNar::Package(package)), records) => (package, records),
        (Ok(OpenedNar::Single(_)), _) => panic!("単体と見分けた"),
        (Err(error), _) => panic!("開けない: {error}"),
    }
}

fn refusal(nar: &NarBuilder) -> (RefuseReason, Vec<CapturedEvent>) {
    match open(nar) {
        (Err(NarError::Refused { reason, .. }), records) => (reason, records),
        (Err(error), _) => panic!("断りではない: {error}"),
        (Ok(_), _) => panic!("断られるはずの書庫が開けた"),
    }
}

fn folders(package: &NarPackage) -> Vec<&str> {
    package
        .contents
        .iter()
        .map(|content| content.folder.as_str())
        .collect()
}

#[test]
fn two_ghosts_come_back_in_folder_order_with_their_own_files() {
    let nar = with_content(
        package(&["bootghost,ghost_b"]).dir("B/"),
        "B",
        "ghost",
        "ghost_b",
    );
    let nar = with_content(nar, "a", "ghost", "ghost_a")
        .file("b/ghost/master/dic.txt", b"of b")
        .done()
        .file("a/ghost/master/dic.txt", b"of a")
        .done();

    let (package, records) = open_package(&nar);
    assert_eq!(package.manifest.name, "詰め合わせ");
    assert_eq!(package.manifest.bootghost.as_deref(), Some("ghost_b"));
    assert_eq!(folders(&package), ["a", "B"]);
    assert_eq!(package.skipped_folders, Vec::<String>::new());
    assert!(records.is_empty(), "{records:?}");

    let root = WorkDir::new().expect("根を借りられる");
    for (content, directory, dic) in [
        (&package.contents[0], "ghost_a", b"of a"),
        (&package.contents[1], "ghost_b", b"of b"),
    ] {
        let archive = content.archive.as_ref().expect("中身を読める");
        assert_eq!(archive.manifest().directory, directory);
        assert_eq!(
            archive.entry_bytes("ghost/master/dic.txt"),
            Some(dic.as_slice())
        );
        archive
            .install(&InstallRequest {
                roots: &SingleRoot(root.path()),
                target_ghost: None,
            })
            .expect("中身が入る");
        let placed = root.path().join("ghost").join(directory);
        assert_eq!(
            fs::read(placed.join("ghost/master/dic.txt")).expect("置かれている"),
            dic
        );
    }
}

#[test]
fn a_single_archive_keeps_a_nested_install_txt_as_a_plain_file() {
    let nar = NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&["type,ghost", "name,Tester", "directory,tester"]),
        )
        .done();
    let nar = with_content(nar, "extra", "ghost", "other");
    let (Ok(OpenedNar::Single(archive)), records) = open(&nar) else {
        panic!("単体の書庫として開ける");
    };
    assert_eq!(archive.manifest().directory, "tester");
    assert!(archive.entry_bytes("extra/install.txt").is_some());
    assert!(records.is_empty(), "{records:?}");
}

#[test]
fn folders_without_an_install_txt_are_skipped_and_top_files_are_found_by_name() {
    let nar = with_content(package(&[]), "ghost_a", "ghost", "ghost_a")
        .file("Terms.txt", b"terms")
        .done()
        .file("extra/deep/install.txt", b"type,ghost\r\n")
        .done()
        .dir("Docs/");
    let (package, _) = open_package(&nar);
    assert_eq!(folders(&package), ["ghost_a"]);
    assert_eq!(package.skipped_folders, ["Docs", "extra"]);
    assert_eq!(package.top_file("terms.TXT"), Some(b"terms".as_slice()));
    assert_eq!(package.top_file("extra/deep/install.txt"), None);
    assert_eq!(package.top_file("absent.txt"), None);
}

#[test]
fn a_content_that_cannot_be_read_is_recorded_once_and_the_rest_go_on() {
    let nar = with_content(package(&[]), "a_nested", "package", "inner");
    let nar = with_content(nar, "b_plugin", "plugin", "tool");
    let nar = with_content(nar, "c_ghost", "ghost", "ghost_c");
    let (package, records) = open_package(&nar);

    assert_eq!(folders(&package), ["a_nested", "b_plugin", "c_ghost"]);
    for (content, found) in package.contents.iter().zip(["package", "plugin"]) {
        let Err(NarError::Refused { reason, .. }) = &content.archive else {
            panic!("{} は断る", content.folder);
        };
        assert_eq!(
            reason,
            &RefuseReason::UnsupportedType {
                found: Some(found.to_owned())
            }
        );
    }
    assert!(package.contents[2].archive.is_ok());

    let named: Vec<_> = records
        .iter()
        .map(|event| (event.level, event.field_str("content")))
        .collect();
    assert_eq!(
        named,
        [
            (tracing::Level::ERROR, Some("a_nested")),
            (tracing::Level::ERROR, Some("b_plugin")),
        ]
    );
}

#[test]
fn keys_a_package_does_not_read_are_warned_one_by_one() {
    let nar = with_content(
        package(&["directory,x", "refresh,1"]),
        "ghost_a",
        "ghost",
        "ghost_a",
    );
    let (package, records) = open_package(&nar);
    assert_eq!(package.manifest.warnings.len(), 2);
    assert_eq!(records.len(), 2, "{records:?}");
    for event in &records {
        assert_eq!(event.level, tracing::Level::WARN);
        assert_eq!(event.field_str("content"), None);
    }
}

#[test]
fn a_package_without_contents_is_refused_with_its_folder_names() {
    let nar = package(&[])
        .file("readme.txt", b"x")
        .done()
        .file("B/x.txt", b"x")
        .done()
        .file("a/x.txt", b"x")
        .done();
    let (reason, records) = refusal(&nar);
    assert_eq!(
        reason,
        RefuseReason::EmptyPackage {
            folders: vec!["a".to_owned(), "B".to_owned()]
        }
    );
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].field_str("content"), None);

    assert_eq!(
        refusal(&package(&[])).0,
        RefuseReason::EmptyPackage { folders: vec![] }
    );
}

#[test]
fn only_the_first_eight_folder_names_are_listed_with_the_total() {
    let nar = (1..=9).fold(package(&[]), |nar, n| {
        nar.file(format!("f{n}/x.txt"), b"x").done()
    });
    let RefuseReason::EmptyPackage { folders } = refusal(&nar).0 else {
        panic!("中身が 0 の断りになる");
    };
    assert_eq!(
        folders,
        [
            "f1",
            "f2",
            "f3",
            "f4",
            "f5",
            "f6",
            "f7",
            "f8",
            "…（全 9 件）"
        ]
    );
}

#[test]
fn a_package_without_a_name_is_refused_as_a_whole() {
    let nar = NarBuilder::new()
        .file("install.txt", &install_txt(&["type,package"]))
        .done();
    let (reason, records) = refusal(&with_content(nar, "ghost_a", "ghost", "ghost_a"));
    assert_eq!(reason, RefuseReason::MissingRequiredKey { key: "name" });
    assert_eq!(records.len(), 1, "{records:?}");
}

/// 目次の並び・大小の混ざり・桁の違う数字に頼らず、フォルダのエントリが 1 つも無くても分けられる。
#[test]
fn contents_are_ordered_by_folded_folder_name_whatever_the_central_directory_says() {
    let nar = ["c", "B", "a", "2", "10"]
        .iter()
        .fold(package(&[]), |nar, folder| {
            with_content(nar, folder, "ghost", folder)
                .file(format!("{folder}/ghost/master/dic.txt"), folder.as_bytes())
                .done()
        });
    let (package, _) = open_package(&nar);
    assert_eq!(folders(&package), ["10", "2", "a", "B", "c"]);
    for content in &package.contents {
        let archive = content.archive.as_ref().expect("中身を読める");
        assert_eq!(
            archive.entry_bytes("ghost/master/dic.txt"),
            Some(content.folder.as_bytes())
        );
    }
}

#[test]
fn a_broken_or_oversized_install_txt_refuses_only_its_content() {
    let oversized = install_txt(&[
        "type,ghost",
        "name,Big",
        "directory,big",
        &format!("padding,{}", "x".repeat(crate::MAX_INSTALL_TXT_LEN)),
    ]);
    let nar = package(&[])
        .file(
            "a_broken/install.txt",
            &install_txt(&["type,ghost", "name,x"]),
        )
        .done()
        .file("b_big/install.txt", &oversized)
        .done();
    let nar = with_content(nar, "c_ghost", "ghost", "ghost_c");
    let (package, records) = open_package(&nar);

    let reasons: Vec<_> = package
        .contents
        .iter()
        .map(|content| match &content.archive {
            Err(NarError::Refused { reason, .. }) => Some(reason.clone()),
            Err(error) => panic!("断りではない: {error}"),
            Ok(_) => None,
        })
        .collect();
    assert!(
        matches!(
            reasons.as_slice(),
            [
                Some(RefuseReason::MissingRequiredKey { key: "directory" }),
                Some(RefuseReason::UnsupportedEntry {
                    what: crate::Unsupported::TooLarge,
                    ..
                }),
                None,
            ]
        ),
        "{reasons:?}"
    );
    let named: Vec<_> = records
        .iter()
        .map(|event| (event.level, event.field_str("content")))
        .collect();
    assert_eq!(
        named,
        [
            (tracing::Level::ERROR, Some("a_broken")),
            (tracing::Level::ERROR, Some("b_big")),
        ]
    );
}

#[test]
fn one_entry_with_a_wrong_crc_refuses_the_whole_package() {
    let nar = with_content(package(&[]), "ghost_a", "ghost", "ghost_a");
    let nar = with_content(nar, "ghost_b", "ghost", "ghost_b")
        .file("ghost_b/ghost/master/dic.txt", b"x")
        .corrupt(Corrupt::Crc)
        .done();
    let (reason, records) = refusal(&nar);
    assert_eq!(reason.kind(), "IntegrityMismatch", "{reason:?}");
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].level, tracing::Level::ERROR);
    assert_eq!(records[0].field_str("content"), None);
}

/// 中身 1 つ分のファイル（書庫の中のパスと中身）。
type Files = Vec<(&'static str, Vec<u8>)>;

fn add(nar: NarBuilder, prefix: &str, files: &Files) -> NarBuilder {
    files.iter().fold(nar, |nar, (name, data)| {
        nar.file(format!("{prefix}{name}"), data).done()
    })
}

/// 入れた結果（置き場は根からの相対にする）と、できた木と、その間の記録。
fn installed(
    archive: &NarArchive,
) -> (
    InstallOutcome,
    BTreeMap<String, Vec<u8>>,
    Vec<CapturedEvent>,
) {
    let root = WorkDir::new().expect("根を借りられる");
    let request = InstallRequest {
        roots: &SingleRoot(root.path()),
        target_ghost: None,
    };
    let (outcome, records) = capture(|| archive.install(&request));
    let mut outcome = outcome.expect("入る");
    for element in &mut outcome.installed {
        element.path = element
            .path
            .strip_prefix(root.path())
            .expect("根の下に置く")
            .to_path_buf();
    }
    (outcome, tree(root.path()), records)
}

#[test]
fn a_content_installs_the_same_tree_and_outcome_as_the_single_archive() {
    let plain: Files = vec![
        (
            "install.txt",
            install_txt(&["type,ghost", "name,Plain", "directory,plain"]),
        ),
        ("ghost/master/dic.txt", b"plain".to_vec()),
        ("docs/install.txt", b"a plain file".to_vec()),
    ];
    let companions: Files = vec![
        (
            "install.txt",
            install_txt(&[
                "type,ghost",
                "name,With",
                "directory,with",
                "balloon.directory,kaku",
                "balloon.source.directory,src",
                "balloon2.directory,absent",
            ]),
        ),
        ("ghost/master/dic.txt", b"with".to_vec()),
        ("src/balloon.txt", b"kaku".to_vec()),
        ("balloon/kaku/old.txt", b"old".to_vec()),
    ];
    let free_shell: Files = vec![
        (
            "install.txt",
            install_txt(&["type,shell", "name,Dress", "directory,dress"]),
        ),
        ("descript.txt", b"type,shell\r\n".to_vec()),
        ("surface0.png", b"png".to_vec()),
    ];
    let cases = [
        ("a_plain", &plain),
        ("b_companions", &companions),
        ("c_free_shell", &free_shell),
    ];
    let nar = cases.iter().fold(package(&[]), |nar, (folder, files)| {
        add(nar, &format!("{folder}/"), files)
    });
    let (package, _) = open_package(&nar);
    assert_eq!(package.contents.len(), cases.len());

    for (content, (folder, files)) in package.contents.iter().zip(cases) {
        let (Ok(OpenedNar::Single(single)), _) = open(&add(NarBuilder::new(), "", files)) else {
            panic!("{folder} は単体の書庫として開ける");
        };
        let from_package = installed(content.archive.as_ref().expect("中身を読める"));
        let from_single = installed(&single);
        assert_eq!(content.folder, folder);
        assert_eq!(from_package.0, from_single.0, "{folder}");
        assert_eq!(from_package.1, from_single.1, "{folder}");
        for (records, expected) in [(from_package.2, Some(folder)), (from_single.2, None)] {
            assert!(!records.is_empty(), "{folder}");
            for event in records {
                assert_eq!(event.field_str("content"), expected, "{event:?}");
            }
        }
    }
}
