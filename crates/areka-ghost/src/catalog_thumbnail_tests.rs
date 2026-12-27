//! サムネイルのファイルの探し方（`thumbnail_files`・`ghost_thumbnail_dirs`）のテスト。

use super::test_support::{catalog_warns, junction, put};
use super::*;
use crate::test_log_capture::capture;
use std::fs;
use temp_path_kit::TempPath;

/// `dirs` を順に探した結果のファイル名と、`catalog` の警告の `event`。
fn search(dirs: &[PathBuf]) -> (Vec<String>, Vec<String>) {
    let mut found = Vec::new();
    let events = capture(|| found = thumbnail_files(dirs));
    let names = found
        .iter()
        .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    let warns = catalog_warns(&events)
        .into_iter()
        .map(str::to_owned)
        .collect();
    (names, warns)
}

/// `names` のファイルだけを置いた 1 つのフォルダを探した結果のファイル名。
fn found_among(names: &[&str]) -> Vec<String> {
    let tmp = TempPath::under_target("catalog-thumbnail");
    for name in names {
        put(&tmp.child(name), b"p");
    }
    let (found, warns) = search(&[tmp.path().to_path_buf()]);
    assert_eq!(warns, Vec::<String>::new());
    found
}

#[test]
fn the_first_extension_in_the_order_wins() {
    let order = ["png", "pnr", "jpg", "jpeg", "webp", "apng", "bmp", "gif"];
    let names = order.map(|extension| format!("thumbnail.{extension}"));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    for first in 0..names.len() {
        assert_eq!(found_among(&names[first..]), [names[first]]);
    }
}

#[test]
fn every_numbered_name_of_the_winning_extension_is_returned_in_name_order() {
    assert_eq!(
        found_among(&[
            "thumbnail2.pnr",
            "thumbnail.pnr",
            "thumbnail007.pnr",
            "thumbnail1.jpg",
        ]),
        ["thumbnail.pnr", "thumbnail007.pnr", "thumbnail2.pnr"]
    );
}

#[test]
fn names_match_without_regard_to_case() {
    assert_eq!(
        found_among(&["THUMBNAIL.PNG", "Thumbnail1.Png", "thumbnail.jpg"]),
        ["THUMBNAIL.PNG", "Thumbnail1.Png"]
    );
}

#[test]
fn other_names_are_not_candidates() {
    assert_eq!(
        found_among(&[
            "thumbnail_a.png",
            "thumbnail１.png",
            "thumbnail.1.png",
            "mythumbnail.png",
            "thumbnail.pna",
            "thumbnail",
        ]),
        Vec::<String>::new()
    );
}

#[test]
fn a_folder_with_a_thumbnail_name_is_not_a_candidate() {
    let tmp = TempPath::under_target("catalog-thumbnail-folder");
    fs::create_dir_all(tmp.child("thumbnail.png")).unwrap();
    put(&tmp.child("thumbnail.jpg"), b"p");
    assert_eq!(
        search(&[tmp.path().to_path_buf()]),
        (vec!["thumbnail.jpg".to_owned()], vec![])
    );
}

#[test]
fn ghost_top_is_searched_before_ghost_master() {
    let tmp = TempPath::under_target("catalog-thumbnail-ghost");
    let top = tmp.path();
    let master = top.join("ghost").join("master");
    let dirs = ghost_thumbnail_dirs(top);
    assert_eq!(dirs, [top.to_path_buf(), master.clone()]);

    put(&master.join("thumbnail.png"), b"p");
    assert_eq!(thumbnail_files(&dirs), [master.join("thumbnail.png")]);

    put(&top.join("thumbnail.gif"), b"p");
    assert_eq!(thumbnail_files(&dirs), [top.join("thumbnail.gif")]);
}

#[test]
fn a_missing_folder_is_silent() {
    let tmp = TempPath::under_target("catalog-thumbnail-missing");
    assert_eq!(
        search(&ghost_thumbnail_dirs(&tmp.child("none"))),
        (vec![], vec![])
    );
}

#[test]
fn an_unreadable_folder_warns_and_the_next_one_is_searched() {
    let tmp = TempPath::under_target("catalog-thumbnail-unreadable");
    let not_a_folder = tmp.child("file");
    put(&not_a_folder, b"x");
    let next = tmp.child("next");
    put(&next.join("thumbnail.png"), b"p");
    assert_eq!(
        search(&[not_a_folder, next]),
        (
            vec!["thumbnail.png".to_owned()],
            vec!["catalog_store_unreadable".to_owned()]
        )
    );
}

#[test]
fn an_unreadable_candidate_warns_and_is_excluded() {
    let tmp = TempPath::under_target("catalog-thumbnail-dangling");
    let dir = tmp.child("dir");
    let target = tmp.child("target");
    fs::create_dir_all(&target).unwrap();
    junction(&dir.join("thumbnail.png"), &target);
    fs::remove_dir(&target).unwrap();
    put(&dir.join("thumbnail.jpg"), b"p");
    assert_eq!(
        search(&[dir]),
        (
            vec!["thumbnail.jpg".to_owned()],
            vec!["catalog_thumbnail_unreadable".to_owned()]
        )
    );
}
