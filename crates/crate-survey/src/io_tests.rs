use std::fs;
use std::path::Path;

use temp_path_kit::TempPath;

use super::{read_utf8, relative_path, write_replacing};
use crate::error::{SourceReason, SurveyError};

fn entry_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn read_drops_the_bom() {
    let dir = TempPath::new("crate-survey-io");
    let file = dir.child("a.rs");
    fs::write(&file, b"\xef\xbb\xbfmod a;\n").unwrap();
    assert_eq!(read_utf8(&file).unwrap(), "mod a;\n");
}

#[test]
fn read_tells_not_utf8_from_unreadable() {
    let dir = TempPath::new("crate-survey-io");
    let file = dir.child("a.rs");
    fs::write(&file, b"\xff\xfe").unwrap();
    assert!(matches!(read_utf8(&file), Err(SourceReason::NotUtf8)));
    let missing = read_utf8(&dir.child("none.rs"));
    assert!(
        matches!(&missing, Err(SourceReason::Unreadable(why)) if why.starts_with("NotFound")),
        "{missing:?}"
    );
}

#[test]
fn write_creates_parents_and_replaces_without_leftovers() {
    let dir = TempPath::new("crate-survey-io");
    let file = dir.child("out").join("deep").join("survey.json");
    write_replacing(&file, b"old").unwrap();
    write_replacing(&file, b"new").unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"new");
    assert_eq!(entry_names(file.parent().unwrap()), ["survey.json"]);
}

#[test]
fn failed_replace_removes_the_temp_file_and_keeps_the_target() {
    let dir = TempPath::new("crate-survey-io");
    let target = dir.child("survey.json");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("kept.txt"), b"old").unwrap();

    let result = write_replacing(&target, b"new");

    assert!(
        matches!(&result, Err(SurveyError::Write { path, .. }) if path.ends_with("survey.json")),
        "{result:?}"
    );
    assert_eq!(entry_names(dir.path()), ["survey.json"]);
    assert_eq!(entry_names(&target), ["kept.txt"]);
    assert_eq!(fs::read(target.join("kept.txt")).unwrap(), b"old");
}

#[test]
fn failure_before_the_rename_leaves_the_old_file_unchanged() {
    let dir = TempPath::new("crate-survey-io");
    let target = dir.child("survey.json");
    fs::write(&target, b"old").unwrap();
    // 一時ファイルの場所をフォルダで塞ぎ、置き換えの前に失敗させる。
    fs::create_dir(dir.child(&format!("survey.json.{}.tmp", std::process::id()))).unwrap();

    let result = write_replacing(&target, b"new");

    assert!(
        matches!(result, Err(SurveyError::Write { .. })),
        "{result:?}"
    );
    assert_eq!(fs::read(&target).unwrap(), b"old");
}

#[test]
fn unusable_parent_fails_and_keeps_the_file_in_the_way() {
    let dir = TempPath::new("crate-survey-io");
    let parent = dir.child("out");
    fs::write(&parent, b"old").unwrap();

    let result = write_replacing(&parent.join("survey.json"), b"new");

    assert!(
        matches!(result, Err(SurveyError::Write { .. })),
        "{result:?}"
    );
    assert_eq!(entry_names(dir.path()), ["out"]);
    assert_eq!(fs::read(&parent).unwrap(), b"old");
}

#[test]
fn relative_path_uses_forward_slashes() {
    let root = Path::new("work");
    let path = root.join("crates").join("a").join("src").join("lib.rs");
    assert_eq!(
        relative_path(root, &path).as_deref(),
        Some("crates/a/src/lib.rs")
    );
}

#[test]
fn relative_path_is_none_outside_the_root() {
    assert_eq!(relative_path(Path::new("work"), Path::new("other")), None);
}
