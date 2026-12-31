//! 記録の欄 `content`（パッケージのどの中身か）の兄弟テスト。

use super::tests::hold;
use super::*;
use log_capture_kit::{CapturedEvent, capture};
use sample_ghost_kit::{NarBuilder, WorkDir, install_txt};
use std::fs;

/// 読み飛ばすキー・取り出し元の無い同梱・本体から除く `balloon/kaku/` を 1 つずつ持つゴースト。
fn ghost() -> NarBuilder {
    NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&[
                "type,ghost",
                "name,Tester",
                "directory,tester",
                "headline.directory,news",
                "balloon.directory,kaku",
                "balloon.source.directory,bal1",
                "balloon2.directory,absent",
            ]),
        )
        .done()
        .file("bal1/balloon.txt", b"kaku\r\n")
        .done()
        .file("balloon/kaku/old.txt", b"old")
        .done()
}

fn of_type(kind: &str) -> NarBuilder {
    NarBuilder::new()
        .file(
            "install.txt",
            &install_txt(&[
                &format!("type,{kind}"),
                "name,Tester",
                "directory,tester",
                "accept,nobody",
            ]),
        )
        .done()
}

/// `content` を持つ書庫として開いて入れ、出た記録を返す。
fn records_of(nar: &NarBuilder, content: Option<&str>, root: &Path) -> Vec<CapturedEvent> {
    let shelf = WorkDir::new().expect("置き場を借りられる");
    let path = shelf.path().join("content.nar");
    nar.write_to(&path).expect("固定入力を置ける");
    let (names, contents) = read_entries(&path).expect("無傷の書庫は読める");
    let archive = NarArchive::from_entries(&path, content.map(str::to_owned), names, contents)
        .expect("install.txt を読める");
    let request = InstallRequest {
        roots: &SingleRoot(root),
        target_ghost: None,
    };
    capture(|| archive.install(&request)).1
}

fn count(records: &[CapturedEvent], level: tracing::Level) -> usize {
    records.iter().filter(|event| event.level == level).count()
}

fn assert_content(records: &[CapturedEvent], expected: Option<&str>) {
    for event in records {
        assert_eq!(event.field_str("content"), expected, "{event:?}");
        assert_eq!(
            event.field_names_sorted().contains(&"content"),
            expected.is_some(),
            "{event:?}"
        );
    }
}

#[test]
fn warnings_and_success_name_the_content_only_when_there_is_one() {
    for content in [Some("ghost_a"), None] {
        let root = WorkDir::new().expect("根を借りられる");
        // 掴まれていて消せない、前の走行の作業フォルダ。
        let stray = root.path().join(".nar-work").join("999999-0");
        fs::create_dir_all(&stray).expect("残骸を掘れる");
        fs::write(stray.join("held.bin"), b"held").expect("残骸を置ける");
        let _held = hold(&stray.join("held.bin"));

        let records = records_of(&ghost(), content, root.path());
        assert_eq!(count(&records, tracing::Level::WARN), 4, "{records:?}");
        assert_eq!(count(&records, tracing::Level::INFO), 1, "{records:?}");
        assert_content(&records, content);
    }
}

#[test]
fn a_failed_install_names_the_content_only_when_there_is_one() {
    for content in [Some("ghost_a"), None] {
        let root = WorkDir::new().expect("根を借りられる");
        let records = records_of(&of_type("shell"), content, root.path());
        assert_eq!(records.len(), 1, "{records:?}");
        assert_eq!(records[0].level, tracing::Level::ERROR);
        assert_content(&records, content);
    }
}

#[test]
fn a_package_is_still_refused_as_an_unsupported_type() {
    let shelf = WorkDir::new().expect("置き場を借りられる");
    let path = shelf.path().join("package.nar");
    of_type("package")
        .write_to(&path)
        .expect("固定入力を置ける");
    let (opened, records) = capture(|| NarArchive::open(&path).map(|_| ()));
    let Err(NarError::Refused { reason, .. }) = opened else {
        panic!("パッケージは断る: {opened:?}");
    };
    assert_eq!(reason.kind(), "UnsupportedType");
    assert_eq!(records.len(), 1, "{records:?}");
    assert_content(&records, None);
}
